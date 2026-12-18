//! Drawing the ship's rooms (src/shipview.js): floors, walls, doors, machines and props, each room in the style of its
//! kind of area (styles in data/rooms.json: floor colours and pattern, wall fittings, trim, wear, light tint). Same
//! rules as the rest of the game: few flat colours, hard shadows; never red with white (heat), cyan (shield) or violet
//! (the giant).
//! Cutaway: the camera looks in from one corner, high up. Every wall on the camera's side of the player's fighter, and
//! the walls of the player's own room that face the camera, sink to a low stub, so walls never hide the fight. Locked
//! doors are striped slabs that sink into the floor when they open.
//! Power (light, fed the ship's systems each frame): a room that has lost its power goes dark and cool, its wall lamps
//! flicker out, and a machine's own lamps go out when it has no power or is broken (a broken one is darker all over).
//! While the shaft's gravity device works, dust drifts toward its wall; when it fails the dust falls straight down.
//! Conduits: the systems' links as pipes, cable trays and the scrap belt in the rooms (sim::conduits lays them,
//! conduits.rs draws them), showing their flow quietly.
//!
//! In Bevy: each room's floor, walls and fittings are merged into one mesh per room with a colour per corner, drawn
//! with that room's own material, whose colour is the room's light (so dimming a room is one material change). A
//! wall's boxes are rebuilt when its panel sinks or rises.
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use sim::map::{Room, ShipMap};

use super::{Game, Play};
use crate::net::{Live, Shared};

pub mod paint;
use paint::{Bx, Dice, MeshBuf, Rgb, hex, hexn, js_round, lerp, mul, scale};

/// height of a cut-down wall
pub const LOW: f64 = 0.45;
/// glass walls: solid up to here
const SILL: f64 = 1.0;
/// a shut door's height
const DOOR_H: f64 = 3.6;
/// outside the hull
const VOID: u32 = 0x1b2022;
/// the small lamps on the walls: pale and warm, never heat white
const WALL_LAMP: &str = "#f3ead0";
const LAMP_OFF: &str = "#33393a";
/// a room without power: darker, and cooler (more blue left than red)
const DARK: [f32; 3] = [0.34, 0.38, 0.5];
/// the steps of a light going out or coming on
const FLICKER: [u8; 10] = [1, 0, 1, 1, 0, 0, 1, 0, 0, 1];
/// the background behind the ship
pub const SHIP_SKY: u32 = 0x15191b;

/// A room's look: its area style (data/rooms.json styles) over the plain one.
#[derive(Clone, Debug)]
pub struct Style {
    pub id: String,
    pub floor: [String; 2],
    pub seam: String,
    pub pattern: String,
    pub plate: f64,
    pub wall: [String; 2],
    pub low: String,
    pub trim: String,
    pub accent: String,
    pub mark: String,
    pub walls: String,
    pub wear: f64,
    pub light: Rgb,
}

impl Style {
    fn plain() -> Style {
        let s = |v: &str| v.to_string();
        Style {
            id: s("plain"),
            floor: [s("#555c5a"), s("#505755")],
            seam: s("#3b4140"),
            pattern: s("plates"),
            plate: 2.0,
            wall: [s("#5c6461"), s("#565e5b")],
            low: s("#3f4644"),
            trim: s("#ad8c48"),
            accent: s("#67716d"),
            mark: s("#ad8c48"),
            walls: s("ribs"),
            wear: 0.2,
            light: [1.0; 3],
        }
    }
    /// The look of a room (or the plain look for none).
    pub fn of(r: Option<&Room>) -> Style {
        let mut s = Style::plain();
        let Some(r) = r else { return s };
        if let Some(id) = &r.style_id {
            s.id = id.clone();
        }
        let Some(v) = &r.style else { return s };
        let text = |k: &str, to: &mut String| {
            if let Some(t) = v.get(k).and_then(|x| x.as_str()) {
                *to = t.to_string();
            }
        };
        let pair = |k: &str, to: &mut [String; 2]| {
            if let Some(a) = v.get(k).and_then(|x| x.as_array()) {
                for (i, c) in a.iter().take(2).enumerate() {
                    if let Some(t) = c.as_str() {
                        to[i] = t.to_string();
                    }
                }
            }
        };
        pair("floor", &mut s.floor);
        pair("wall", &mut s.wall);
        text("seam", &mut s.seam);
        text("pattern", &mut s.pattern);
        text("low", &mut s.low);
        text("trim", &mut s.trim);
        text("accent", &mut s.accent);
        text("mark", &mut s.mark);
        text("walls", &mut s.walls);
        if let Some(p) = v.get("plate").and_then(|x| x.as_f64()) {
            s.plate = p;
        }
        if let Some(w) = v.get("wear").and_then(|x| x.as_f64()) {
            s.wear = w;
        }
        if let Some(l) = v.get("light").and_then(|x| x.as_str()) {
            s.light = hex(l);
        }
        s
    }
    /// A colour under this room's light.
    pub fn tint(&self, c: &str) -> Rgb {
        mul(hex(c), self.light)
    }
    pub fn tint_n(&self, c: u32) -> Rgb {
        mul(hexn(c), self.light)
    }
}

/// One room's light: what is shown (0 dark .. 1 lit), what it is heading for, and the flicker on the way.
#[derive(Clone, Copy, Debug)]
pub struct Lv {
    pub shown: f64,
    pub goal: u8,
    pub flick: f64,
}

/// One wall panel, door post or door slab: every box on it is capped by its current height.
#[derive(Clone, Debug)]
struct PanelSt {
    x0: f64,
    x1: f64,
    z0: f64,
    z1: f64,
    h: f64,
    cur: f64,
    first: bool,
    /// (room index, way out of that room x, z)
    sides: Vec<(usize, f64, f64)>,
    /// a locked door's slab: the door's index
    door: Option<usize>,
    /// the mesh groups its boxes are in
    groups: Vec<usize>,
}

/// One box on a wall: its panel, where it is (y1 may be infinite: up to the panel's top), its colour, its group.
#[derive(Clone, Debug)]
struct WallBox {
    panel: usize,
    b: Bx,
    color: Rgb,
    group: usize,
}

/// One merged mesh of wall boxes.
struct Group {
    mesh: Handle<Mesh>,
    boxes: Vec<usize>,
    dirty: bool,
    /// glass: see-through, so the colours carry the alpha
    glass: bool,
}

/// A machine or prop: its node (if it has one), its room, its own materials so power can dim and light it.
struct MachineSt {
    id: Option<String>,
    room: i64,
    solid: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    key: String,
}

/// The dust of a room with a gravity device.
struct Motes {
    room: usize,
    sys: String,
    list: Vec<(Entity, Vec3)>,
    dice: Dice,
    mat: Handle<StandardMaterial>,
}

/// The drawn ship: built once per map name (a reset only hands over the new game's doors, which are read live).
#[derive(Resource, Default)]
pub struct ShipScene {
    /// the map it was built for
    pub name: Option<String>,
    /// everything drawn hangs under this entity
    pub root: Option<Entity>,
    /// each room's light
    pub lv: Vec<Lv>,
    /// each room's material (its light), and one for things in no room (last)
    pub room_mats: Vec<Handle<StandardMaterial>>,
    /// each room's wall lamps
    lamp_mats: Vec<Handle<StandardMaterial>>,
    panels: Vec<PanelSt>,
    boxes: Vec<WallBox>,
    groups: Vec<Group>,
    machines: Vec<MachineSt>,
    motes: Option<Vec<Motes>>,
    /// a room's light changed this frame (the conduits follow)
    pub dim: bool,
}

impl ShipScene {
    /// The light of room i (-1: none) as a multiplier: dark and cool when shed.
    pub fn tint(&self, i: i64) -> Rgb {
        let k = if i < 0 {
            1.0
        } else {
            self.lv.get(i as usize).map_or(1.0, |l| l.shown) as f32
        };
        [
            DARK[0] + (1.0 - DARK[0]) * k,
            DARK[1] + (1.0 - DARK[1]) * k,
            DARK[2] + (1.0 - DARK[2]) * k,
        ]
    }
    /// The material that carries room i's light (-1: none), for anything drawn with a colour per corner in it.
    pub fn room_mat(&self, i: i64) -> Handle<StandardMaterial> {
        let n = self.room_mats.len() - 1;
        if i < 0 || i as usize >= n {
            self.room_mats[n].clone()
        } else {
            self.room_mats[i as usize].clone()
        }
    }
}

/// The ship's own drawing each frame; the conduits and the overlay come after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Built;

pub struct ShipPlugin;

impl Plugin for ShipPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShipScene>().add_systems(
            Update,
            (build, light, dust, cutaway).chain().in_set(Built).in_set(Play::Draw),
        );
    }
}

/// The turn of the game camera about the vertical (view.js `turn`): where it looks in from. The camera belongs to the
/// view; this reads it back from the active 3D camera.
pub fn camera_turn(cams: &Query<(&Camera, &GlobalTransform), With<Camera3d>>) -> Option<f64> {
    let (_, t) = cams.iter().filter(|(c, _)| c.is_active).max_by_key(|(c, _)| c.order)?;
    let b = t.back();
    Some((b.x as f64).atan2(b.z as f64))
}

// ---------------------------------------------------------------- building

fn build(
    mut commands: Commands,
    game: Res<Game>,
    shared: Option<Res<Shared>>,
    mut scene: ResMut<ShipScene>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let live = Live::of(&game, shared.as_deref());
    let name = live.map().map(|m| m.name.clone());
    if name == scene.name {
        return;
    }
    if let Some(root) = scene.root.take() {
        commands.entity(root).despawn();
    }
    *scene = ShipScene::default();
    scene.name = name;
    let Some(map) = live.map() else { return };
    let root = commands
        .spawn((Transform::IDENTITY, Visibility::Visible, Name::new("ship")))
        .id();
    scene.root = Some(root);
    let n = map.rooms.len();
    scene.lv = vec![
        Lv {
            shown: 1.0,
            goal: 1,
            flick: 0.0,
        };
        n
    ];
    // a material per room (its light) and one for none; the same satin for floors, walls, machines and conduits
    let room_mat = |materials: &mut Assets<StandardMaterial>| {
        materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.82,
            metallic: 0.0,
            reflectance: 0.3,
            ..default()
        })
    };
    scene.room_mats = (0..=n).map(|_| room_mat(&mut materials)).collect();
    scene.lamp_mats = (0..n)
        .map(|_| {
            materials.add(StandardMaterial {
                base_color: paint::color(scale(hex(WALL_LAMP), 1.6)),
                unlit: true,
                ..default()
            })
        })
        .collect();
    make_floor(&mut commands, root, map, &scene, &mut meshes);
    make_walls(&mut commands, root, map, &mut scene, &mut meshes, &mut materials);
    make_machines(&mut commands, root, map, &mut scene, &mut meshes, &mut materials);
}

/// The floors, room by room (shipview.js makeFloor): one mesh per room, so a room can be dimmed on its own.
fn make_floor(commands: &mut Commands, root: Entity, m: &ShipMap, scene: &ShipScene, meshes: &mut Assets<Mesh>) {
    let n = m.rooms.len();
    // one buffer per owner: each room, and the outside (last)
    let mut bufs: Vec<MeshBuf> = (0..=n).map(|_| MeshBuf::default()).collect();
    let v = hexn(VOID);
    bufs[n].quad(
        m.gx - 40.0,
        m.gz - 40.0,
        m.gx + m.nx as f64 * m.cell + 40.0,
        m.gz + m.nz as f64 * m.cell + 40.0,
        0.0,
        v,
    );
    // layers: base, seams, wear, markings
    const Y: [f64; 4] = [0.004, 0.007, 0.01, 0.013];
    for r in &m.rooms {
        let q = &mut bufs[r.i];
        let s = Style::of(Some(r));
        let mut rnd = Dice::ship(r.i as f64 + 3.0);
        let a = s.tint(&s.floor[0]);
        let b = s.tint(&s.floor[1]);
        let seam = s.tint(&s.seam);
        let mark = s.tint(&s.mark);
        let trim = s.tint(&s.trim);
        let p = s.plate;
        let (w, d) = (r.x1 - r.x0, r.z1 - r.z0);
        if s.pattern == "grates" {
            // dark gaps, light bars across, a solid frame every plate
            q.quad(r.x0, r.z0, r.x1, r.z1, Y[0], b);
            let mut z = r.z0 + 0.06;
            while z < r.z1 {
                q.quad(r.x0, z, r.x1, r.z1.min(z + 0.13), Y[1], a);
                z += 0.25;
            }
            let mut x = r.x0;
            while x <= r.x1 + 0.01 {
                q.quad(r.x0.max(x - 0.1), r.z0, r.x1.min(x + 0.1), r.z1, Y[2], scale(a, 0.9));
                x += p;
            }
            let mut z = r.z0;
            while z <= r.z1 + 0.01 {
                q.quad(r.x0, r.z0.max(z - 0.1), r.x1, r.z1.min(z + 0.1), Y[2], scale(a, 0.9));
                z += p;
            }
        } else {
            // plates or tiles: two tones (rough floors mix them at random), thin seams between
            let (mut x, mut i) = (r.x0, 0);
            while x < r.x1 - 0.01 {
                let (mut z, mut j) = (r.z0, 0);
                while z < r.z1 - 0.01 {
                    let c = if s.pattern == "rough" {
                        let t = rnd.next() as f32;
                        scale(lerp(a, b, t), 0.92 + rnd.next() as f32 * 0.12)
                    } else {
                        scale(if (i + j) % 2 != 0 { a } else { b }, 0.98 + rnd.next() as f32 * 0.04)
                    };
                    q.quad(x, z, r.x1.min(x + p), r.z1.min(z + p), Y[0], c);
                    z += p;
                    j += 1;
                }
                x += p;
                i += 1;
            }
            let sw = if s.pattern == "tiles" { 0.03 } else { 0.06 };
            let mut x = r.x0 + p;
            while x < r.x1 - 0.01 {
                q.quad(x - sw, r.z0, x + sw, r.z1, Y[1], seam);
                x += p;
            }
            let mut z = r.z0 + p;
            while z < r.z1 - 0.01 {
                q.quad(r.x0, z - sw, r.x1, z + sw, Y[1], seam);
                z += p;
            }
            if s.pattern == "plates" {
                let mut x = r.x0 + p;
                while x < r.x1 - 0.01 {
                    let mut z = r.z0 + p;
                    while z < r.z1 - 0.01 {
                        q.quad(x - 0.14, z - 0.14, x + 0.14, z + 0.14, Y[2], seam);
                        z += p;
                    }
                    x += p;
                }
            }
        }
        // wear: stains and scuffs, more the dirtier the area
        let stains = js_round(s.wear * w * d / 5.0) as i64;
        for _ in 0..stains {
            let x = r.x0 + rnd.next() * w;
            let z = r.z0 + rnd.next() * d;
            let sw = 0.4 + rnd.next() * 1.6;
            let sd = 0.4 + rnd.next() * 1.4;
            let dark = scale(a, 0.8 + rnd.next() as f32 * 0.08);
            q.quad(
                r.x0.max(x - sw / 2.0),
                r.z0.max(z - sd / 2.0),
                r.x1.min(x + sw / 2.0),
                r.z1.min(z + sd / 2.0),
                Y[2],
                dark,
            );
            if rnd.next() < 0.5 {
                q.quad(
                    r.x0.max(x - sw / 5.0),
                    r.z0.max(z - sd / 5.0),
                    r.x1.min(x + sw / 5.0),
                    r.z1.min(z + sd / 5.0),
                    Y[3],
                    scale(dark, 0.88),
                );
            }
            if rnd.next() < s.wear {
                let l = 1.0 + rnd.next() * 2.5;
                let along = rnd.next() < 0.5;
                q.quad(
                    r.x0.max(x),
                    r.z0.max(z),
                    r.x1.min(x + if along { l } else { 0.07 }),
                    r.z1.min(z + if along { 0.07 } else { l }),
                    Y[3],
                    scale(a, 0.84),
                );
            }
        }
        // markings: a lane round the room a metre in, and a box round each machine (the orderly spaces only)
        if s.pattern == "tiles" {
            let (e, t) = (1.0, 0.12);
            q.quad(r.x0 + e, r.z0 + e, r.x1 - e, r.z0 + e + t, Y[3], mark);
            q.quad(r.x0 + e, r.z1 - e - t, r.x1 - e, r.z1 - e, Y[3], mark);
            q.quad(r.x0 + e, r.z0 + e, r.x0 + e + t, r.z1 - e, Y[3], mark);
            q.quad(r.x1 - e - t, r.z0 + e, r.x1 - e, r.z1 - e, Y[3], mark);
            for mc in m.machines.iter().filter(|mc| mc.room == r.id) {
                let b = &mc.bx;
                let (o, u) = (0.45, 0.1);
                q.quad(b.x0 - o, b.z0 - o, b.x1 + o, b.z0 - o + u, Y[3], trim);
                q.quad(b.x0 - o, b.z1 + o - u, b.x1 + o, b.z1 + o, Y[3], trim);
                q.quad(b.x0 - o, b.z0 - o, b.x0 - o + u, b.z1 + o, Y[3], trim);
                q.quad(b.x1 + o - u, b.z0 - o, b.x1 + o, b.z1 + o, Y[3], trim);
            }
        }
    }
    // doorways: the floor of the room on one side, striped across in warning trim
    for d in &m.doors {
        let q = &mut bufs[d.rooms[0]];
        let s = Style::of(Some(&m.rooms[d.rooms[0]]));
        let [x0, z0, x1, z1] = d.rect;
        let across = d.n.x != 0.0; // the stripes run along the opening
        q.quad(x0, z0, x1, z1, Y[0], s.tint(&s.floor[0]));
        let l = if across { z1 - z0 } else { x1 - x0 };
        let (mut k, mut a) = (0, 0.0);
        while a < l - 0.01 {
            if k % 2 == 0 {
                if across {
                    q.quad(x0, z0 + a, x1, z1.min(z0 + a + 0.4), Y[1], s.tint(&s.trim));
                } else {
                    q.quad(x0 + a, z0, x1.min(x0 + a + 0.4), z1, Y[1], s.tint(&s.trim));
                }
            }
            a += 0.4;
            k += 1;
        }
    }
    for (i, b) in bufs.into_iter().enumerate() {
        let mat = scene.room_mat(if i == n { -1 } else { i as i64 });
        let e = commands
            .spawn((
                Mesh3d(meshes.add(b.mesh())),
                MeshMaterial3d(mat),
                Transform::IDENTITY,
                NotShadowCaster,
                Name::new("floor"),
            ))
            .id();
        commands.entity(root).add_child(e);
    }
}

/// Walls, fittings, glass, doors (shipview.js makeWalls). Everything on a wall is a box tied to a panel; a panel's
/// height (cut down or not) caps every box on it.
fn make_walls(
    commands: &mut Commands,
    root: Entity,
    m: &ShipMap,
    scene: &mut ShipScene,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let n = m.rooms.len();
    // groups: solid per room (0..n), none (n), lamps per room (n+1..2n+1), glass (2n+1)
    let solid = |room: i64| if room < 0 { n } else { room as usize };
    let lamp = |room: usize| n + 1 + room;
    let glass = 2 * n + 1;
    let mut panels: Vec<PanelSt> = Vec::new();
    let mut boxes: Vec<WallBox> = Vec::new();
    let mut add = |panels: &mut Vec<PanelSt>, panel: usize, b: Bx, color: Rgb, group: usize| {
        if !panels[panel].groups.contains(&group) {
            panels[panel].groups.push(group);
        }
        boxes.push(WallBox { panel, b, color, group });
    };
    let inf = f64::INFINITY;
    for w in &m.panels {
        let is_glass = w.sides.iter().any(|s| m.rooms[s.room].glass);
        let pi = panels.len();
        panels.push(PanelSt {
            x0: w.x0,
            x1: w.x1,
            z0: w.z0,
            z1: w.z1,
            h: w.h,
            cur: w.h,
            first: true,
            sides: w.sides.iter().map(|s| (s.room, s.nx, s.nz)).collect(),
            door: None,
            groups: Vec::new(),
        });
        let main = w.sides.iter().find(|s| !m.rooms[s.room].glass).or(w.sides.first());
        let s = Style::of(main.map(|s| &m.rooms[s.room]));
        let k = if (js_round(w.x0 * 2.0 + w.z0 * 3.0) as i64) % 2 != 0 {
            0
        } else {
            1
        };
        let own = main.map_or(-1, |s| s.room as i64);
        let bx = |x0: f64, x1: f64, z0: f64, z1: f64, y0: f64, y1: f64| Bx { x0, x1, y0, y1, z0, z1 };
        add(
            &mut panels,
            pi,
            bx(w.x0, w.x1, w.z0, w.z1, 0.0, if is_glass { SILL } else { inf }),
            s.tint(&s.wall[k]),
            solid(own),
        );
        if is_glass {
            // see-through above the sill, with dark posts at each panel end
            let thin = w.x1 - w.x0 < w.z1 - w.z0;
            add(
                &mut panels,
                pi,
                if thin {
                    bx(w.x0 + 0.42, w.x1 - 0.42, w.z0, w.z1, SILL, inf)
                } else {
                    bx(w.x0, w.x1, w.z0 + 0.42, w.z1 - 0.42, SILL, inf)
                },
                [1.0; 3],
                glass,
            );
            add(
                &mut panels,
                pi,
                if thin {
                    bx(w.x0, w.x1, w.z0, w.z0 + 0.12, SILL, inf)
                } else {
                    bx(w.x0, w.x0 + 0.12, w.z0, w.z1, SILL, inf)
                },
                s.tint(&s.low),
                solid(own),
            );
            continue;
        }
        for side in &w.sides {
            if side.nx.abs() < 0.9 && side.nz.abs() < 0.9 {
                continue; // corners get no fittings
            }
            let st = Style::of(Some(&m.rooms[side.room]));
            let pc = panels[pi].clone();
            fit(&pc, (side.nx, side.nz), &st, &mut |b, c, is_lamp| {
                let g = if is_lamp {
                    lamp(side.room)
                } else {
                    solid(side.room as i64)
                };
                add(&mut panels, pi, b, c, g);
            });
        }
    }
    // doors: frame posts in the trim colour, and for a locked door a striped slab
    for (di, d) in m.doors.iter().enumerate() {
        let [x0, z0, x1, z1] = d.rect;
        let along_x = d.n.z != 0.0;
        let sides = vec![(d.rooms[0], d.n.x, d.n.z), (d.rooms[1], -d.n.x, -d.n.z)];
        let s = Style::of(Some(&m.rooms[d.rooms[0]]));
        let own = d.rooms[0] as i64;
        for end in [false, true] {
            let e = if along_x {
                if end { x1 } else { x0 }
            } else if end {
                z1
            } else {
                z0
            };
            let b = if along_x {
                Bx {
                    x0: if end { e } else { e - 0.3 },
                    x1: if end { e + 0.3 } else { e },
                    z0: z0 - 0.12,
                    z1: z1 + 0.12,
                    y0: 0.0,
                    y1: inf,
                }
            } else {
                Bx {
                    z0: if end { e } else { e - 0.3 },
                    z1: if end { e + 0.3 } else { e },
                    x0: x0 - 0.12,
                    x1: x1 + 0.12,
                    y0: 0.0,
                    y1: inf,
                }
            };
            let pi = panels.len();
            panels.push(PanelSt {
                x0: b.x0,
                x1: b.x1,
                z0: b.z0,
                z1: b.z1,
                h: 4.2f64.min(d.bx.y1),
                cur: 4.2,
                first: true,
                sides: sides.clone(),
                door: None,
                groups: Vec::new(),
            });
            add(&mut panels, pi, b, s.tint(&s.low), solid(own));
            // a warning kick plate at the foot
            add(
                &mut panels,
                pi,
                Bx { y0: 0.0, y1: 0.5, ..b },
                s.tint(&s.trim),
                solid(own),
            );
            add(
                &mut panels,
                pi,
                Bx { y0: 3.9, y1: inf, ..b },
                s.tint(&s.trim),
                solid(own),
            );
        }
        if d.lock.is_none() {
            continue;
        }
        let pi = panels.len();
        panels.push(PanelSt {
            x0,
            x1,
            z0,
            z1,
            h: DOOR_H,
            cur: DOOR_H,
            first: true,
            sides: sides.clone(),
            door: Some(di),
            groups: Vec::new(),
        });
        let mut slab = Bx {
            x0,
            x1,
            z0,
            z1,
            y0: 0.0,
            y1: inf,
        };
        if along_x {
            slab.z0 = z0 + 0.3;
            slab.z1 = z1 - 0.3;
        } else {
            slab.x0 = x0 + 0.3;
            slab.x1 = x1 - 0.3;
        }
        add(&mut panels, pi, slab, hexn(0x30363a), solid(-1));
        // bars across the opening, ivory on dark: shut, but not hot and not a shield
        let l = if along_x { x1 - x0 } else { z1 - z0 };
        let mut a = 0.1;
        while a < l - 0.1 {
            let bar = if along_x {
                Bx {
                    x0: x0 + a,
                    x1: x0 + a + 0.16,
                    z0: z0 + 0.22,
                    z1: z1 - 0.22,
                    y0: 0.15,
                    y1: inf,
                }
            } else {
                Bx {
                    z0: z0 + a,
                    z1: z0 + a + 0.16,
                    x0: x0 + 0.22,
                    x1: x1 - 0.22,
                    y0: 0.15,
                    y1: inf,
                }
            };
            add(&mut panels, pi, bar, hexn(0xe3d9bc), solid(-1));
            a += 0.34;
        }
        let lamp_box = if along_x {
            Bx {
                x0: x0 + l / 2.0 - 0.2,
                x1: x0 + l / 2.0 + 0.2,
                z0: z0 + 0.12,
                z1: z1 - 0.12,
                y0: 2.2,
                y1: 2.6,
            }
        } else {
            Bx {
                z0: z0 + l / 2.0 - 0.2,
                z1: z0 + l / 2.0 + 0.2,
                x0: x0 + 0.12,
                x1: x1 - 0.12,
                y0: 2.2,
                y1: 2.6,
            }
        };
        add(&mut panels, pi, lamp_box, hexn(0xd8b45e), solid(-1));
    }
    // one mesh per group
    let glass_mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(1.0, 1.0, 1.0, 1.0),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let mut groups: Vec<Group> = Vec::new();
    for g in 0..=glass {
        let list: Vec<usize> = (0..boxes.len()).filter(|&i| boxes[i].group == g).collect();
        let mesh = meshes.add(MeshBuf::default().mesh());
        let (mat, is_lamp, is_glass) = if g == glass {
            (glass_mat.clone(), false, true)
        } else if g > n {
            (scene.lamp_mats[g - n - 1].clone(), true, false)
        } else {
            (scene.room_mat(if g == n { -1 } else { g as i64 }), false, false)
        };
        let mut e = commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat),
            Transform::IDENTITY,
            Name::new("walls"),
        ));
        if is_glass || is_lamp {
            e.insert(NotShadowCaster);
        }
        let e = e.id();
        commands.entity(root).add_child(e);
        groups.push(Group {
            mesh,
            boxes: list,
            dirty: true,
            glass: is_glass,
        });
    }
    scene.panels = panels;
    scene.boxes = boxes;
    scene.groups = groups;
}

/// A wall's fittings on the side that faces one room, by that room's style (shipview.js fit). n: the way out of the
/// room. add(box, colour, lamp).
fn fit(p: &PanelSt, n: (f64, f64), s: &Style, add: &mut dyn FnMut(Bx, Rgb, bool)) {
    let along_x = n.1.abs() > 0.9; // the panel runs along x, its face looks along z
    let sg = if along_x { n.1.signum() } else { n.0.signum() };
    let face = if along_x {
        if sg > 0.0 { p.z0 } else { p.z1 }
    } else if sg > 0.0 {
        p.x0
    } else {
        p.x1
    };
    let (a0, a1) = if along_x { (p.x0, p.x1) } else { (p.z0, p.z1) };
    let bx = |t: f64, y0: f64, y1: f64, f0: f64, f1: f64| {
        let n0 = face - sg * t;
        let (lo, hi) = (n0.min(face), n0.max(face));
        if along_x {
            Bx {
                x0: f0,
                x1: f1,
                z0: lo,
                z1: hi,
                y0,
                y1,
            }
        } else {
            Bx {
                z0: f0,
                z1: f1,
                x0: lo,
                x1: hi,
                y0,
                y1,
            }
        }
    };
    let t = |c: &str| s.tint(c);
    let top = f64::INFINITY;
    match s.walls.as_str() {
        "pipes" => {
            // engineering: warning stripes along the foot, two thick pipe runs, a bracket at each panel
            let (mut a, mut k) = (a0, js_round(a0 / 0.4) as i64);
            while a < a1 - 0.01 {
                add(
                    bx(0.06, 0.0, 0.3, a, a1.min(a + 0.4)),
                    t(if k % 2 != 0 { &s.trim } else { &s.low }),
                    false,
                );
                a += 0.4;
                k += 1;
            }
            add(bx(0.26, 1.0, 1.26, a0, a1), t(&s.accent), false);
            add(bx(0.26, 1.55, 1.81, a0, a1), t(&s.accent), false);
            add(bx(0.32, 0.9, 1.95, a0, a0 + 0.14), t(&s.low), false);
            add(bx(0.08, 3.2, 3.5, a0, a1), t(&s.low), false);
        }
        "panels" => {
            // production: a clean skirting, one trim line, neat seams
            add(bx(0.05, 0.0, 0.22, a0, a1), t(&s.low), false);
            add(bx(0.03, 1.05, 1.13, a0, a1), t(&s.trim), false);
            add(bx(0.04, 0.0, top, a0, a0 + 0.05), t(&s.low), false);
        }
        "trays" => {
            // maintenance: bare struts, cable trays with the cables showing
            add(bx(0.22, 0.0, top, a0, a0 + 0.14), t(&s.low), false);
            add(bx(0.45, 2.4, 2.56, a0, a1), t(&s.accent), false);
            add(bx(0.36, 2.56, 2.64, a0, a1), t("#2a2e30"), false);
            add(bx(0.3, 1.4, 1.52, a0, a1), t(&s.accent), false);
            add(bx(0.24, 1.52, 1.58, a0, a1), t("#3a3226"), false);
        }
        _ => {
            // storage: heavy ribs and a grimy foot
            add(bx(0.24, 0.0, top, a0, a0 + 0.3), t(&s.low), false);
            add(bx(0.04, 0.0, 0.55, a0, a1), t(&s.low), false);
        }
    }
    // a small lamp high on every other panel; it goes out when the room loses power
    let mid = (a0 + a1) / 2.0;
    if a1 - a0 > 1.2 && (js_round(mid) as i64) % 2 == 0 {
        add(bx(0.1, 2.75, 2.95, mid - 0.3, mid + 0.3), hex(WALL_LAMP), true);
    }
}

/// Machines and props: their cubes (sim::machines), each with its own materials so power can dim and light it.
fn make_machines(
    commands: &mut Commands,
    root: Entity,
    map: &ShipMap,
    scene: &mut ShipScene,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let s = sim::machines::CUBE_SCALE as f32;
    for (k, m) in map.machines.iter().chain(map.props.iter()).enumerate() {
        let is_machine = k < map.machines.len();
        let grid = sim::machines::machine_grid(&m.kind, m.size);
        let pm = crate::voxels::part_meshes(&grid, 0.0);
        let solid = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.6,
            metallic: 0.1,
            reflectance: 0.4,
            ..default()
        });
        let glow = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            ..default()
        });
        let e = commands
            .spawn((
                Transform::from_xyz(m.p.x as f32, 0.0, m.p.z as f32)
                    .with_rotation(Quat::from_rotation_y(m.yaw as f32))
                    .with_scale(Vec3::splat(s)),
                Visibility::Visible,
                Name::new(format!("machine {}", m.kind)),
            ))
            .id();
        commands.entity(root).add_child(e);
        if let Some(mesh) = pm.solid {
            let c = commands
                .spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(solid.clone()),
                    Transform::IDENTITY,
                ))
                .id();
            commands.entity(e).add_child(c);
        }
        if let Some(mesh) = pm.glow {
            let c = commands
                .spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(glow.clone()),
                    Transform::IDENTITY,
                    NotShadowCaster,
                ))
                .id();
            commands.entity(e).add_child(c);
        }
        let room = map.by_id.get(&m.room).map_or(-1, |&i| i as i64);
        scene.machines.push(MachineSt {
            id: (is_machine && !m.id.is_empty()).then(|| m.id.clone()),
            room,
            solid,
            glow,
            key: String::new(),
        });
    }
}

// ---------------------------------------------------------------- each frame

/// Room lights, wall lamps and machine lamps from the ship's systems (shipview.js light). Nothing changes without
/// systems, so the rooms look as built.
fn light(
    time: Res<Time>,
    game: Res<Game>,
    shared: Option<Res<Shared>>,
    mut scene: ResMut<ShipScene>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    scene.dim = false;
    let live = Live::of(&game, shared.as_deref());
    let (Some(map), Some(sys)) = (live.map(), live.systems()) else {
        return;
    };
    if scene.lv.len() != map.rooms.len() {
        return;
    }
    let dt = time.delta_secs_f64();
    let power = sys.rooms();
    let mut dim = false;
    for (i, r) in map.rooms.iter().enumerate() {
        let key = r.part_of.as_deref().unwrap_or(&r.id);
        let s = power.iter().find(|p| p.id == key);
        let l = &mut scene.lv[i];
        // the same gap as the systems use, so a light does not flicker on the edge
        let goal = match s {
            None => 1,
            Some(s) => {
                if l.goal == 1 {
                    (s.power >= 0.5) as u8
                } else {
                    (s.power >= 0.95) as u8
                }
            }
        };
        if goal != l.goal {
            l.goal = goal;
            l.flick = FLICKER.len() as f64 * 0.06;
        }
        let mut want = goal as f64;
        if l.flick > 0.0 {
            l.flick = (l.flick - dt).max(0.0);
            let at = FLICKER.len() as i64 - 1 - (l.flick / 0.06).floor() as i64;
            let step = if at >= 0 && (at as usize) < FLICKER.len() {
                FLICKER[at as usize]
            } else {
                1
            };
            want = if step != 0 { 1.0 - goal as f64 } else { goal as f64 };
            if l.flick == 0.0 {
                want = goal as f64;
            }
        }
        let mut next = l.shown + (want - l.shown) * (dt * 20.0).min(1.0);
        if (next - want).abs() < 0.002 {
            next = want;
        }
        if next != l.shown {
            l.shown = next;
            dim = true;
        }
    }
    if dim {
        // floors, walls and conduits: each room's material carries its light
        for i in 0..map.rooms.len() {
            let t = scene.tint(i as i64);
            if let Some(mut m) = materials.get_mut(&scene.room_mats[i]) {
                m.base_color = paint::color(t);
            }
            // the wall lamps: on or out
            let on = scene.lv[i].shown > 0.5;
            if let Some(mut m) = materials.get_mut(&scene.lamp_mats[i]) {
                m.base_color = paint::color(if on { scale(hex(WALL_LAMP), 1.6) } else { hex(LAMP_OFF) });
            }
        }
        scene.dim = true;
    }
    // machines: lamps on while it has power and is whole; a broken one darker all over; all dimmed with their room
    let nodes = sys.nodes();
    let scene = &mut *scene;
    for k in 0..scene.machines.len() {
        let (id, room) = (scene.machines[k].id.clone(), scene.machines[k].room);
        let n = id.as_ref().and_then(|id| nodes.iter().find(|n| &n.id == id));
        let broken = n.is_some_and(|n| n.broken);
        let on = match n {
            None => true,
            Some(n) => {
                !broken
                    && match n.power {
                        Some(p) => p >= 0.5,
                        None if n.kind == "router" => n.through > 0.01,
                        None => n.working > 0.05,
                    }
            }
        };
        let shown = if room < 0 { 1.0 } else { scene.lv[room as usize].shown };
        let key = format!("{broken}|{on}|{shown:.3}");
        if key == scene.machines[k].key {
            continue;
        }
        scene.machines[k].key = key;
        let t = scene.tint(room);
        let kk = if broken { 0.45 } else { 1.0 };
        if let Some(mut m) = materials.get_mut(&scene.machines[k].solid) {
            m.base_color = paint::color(scale(t, kk));
        }
        if let Some(mut m) = materials.get_mut(&scene.machines[k].glow) {
            // out: the glass stays, nearly black
            m.base_color = if on {
                Color::WHITE
            } else {
                Color::linear_rgb(0.16 / 2.2, 0.17 / 2.2, 0.19 / 2.2)
            };
        }
    }
}

/// Dust in a room with a gravity device (shipview.js dust): it drifts along the room's gravity, sideways toward the
/// wall while the device works, straight down once it fails. Small pale streaks, pointing the way they move.
fn dust(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    shared: Option<Res<Shared>>,
    mut scene: ResMut<ShipScene>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut tf: Query<&mut Transform>,
    mut cube: Local<Option<Handle<Mesh>>>,
) {
    let live = Live::of(&game, shared.as_deref());
    let (Some(map), Some(sys), Some(root)) = (live.map(), live.systems(), scene.root) else {
        return;
    };
    let dt = time.delta_secs();
    if scene.motes.is_none() {
        let cube = cube.get_or_insert_with(|| meshes.add(paint::unit_cube())).clone();
        let mut all = Vec::new();
        for n in sys.nodes() {
            if n.kind != "gravity" {
                continue;
            }
            let Some(r) = map.rooms.iter().find(|q| q.part_of.is_none() && q.id == n.room) else {
                continue;
            };
            let mut rnd = Dice::ship(r.i as f64 + 11.0);
            let mat = materials.add(StandardMaterial {
                base_color: paint::color(hexn(0xb4bcbe)).with_alpha(0.75),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            });
            let mut list = Vec::new();
            for _ in 0..60 {
                let p = Vec3::new(
                    (r.x0 + rnd.next() * (r.x1 - r.x0)) as f32,
                    (0.2 + rnd.next() * 3.3) as f32,
                    (r.z0 + rnd.next() * (r.z1 - r.z0)) as f32,
                );
                let e = commands
                    .spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform::from_translation(p).with_scale(Vec3::splat(0.04)),
                        NotShadowCaster,
                    ))
                    .id();
                commands.entity(root).add_child(e);
                list.push((e, p));
            }
            all.push(Motes {
                room: r.i,
                sys: n.room.clone(),
                list,
                dice: rnd,
                mat,
            });
        }
        scene.motes = Some(all);
        return;
    }
    let shown: Vec<f64> = scene.lv.iter().map(|l| l.shown).collect();
    for d in scene.motes.as_mut().unwrap() {
        let g = sys.room(&d.sys).gravity;
        let r = &map.rooms[d.room];
        let v = Vec3::new(g[0] as f32, g[1] as f32, g[2] as f32) * 1.5;
        let sp = v.length();
        let dir = if sp > 0.05 { v / sp } else { Vec3::NEG_Y };
        let q = Quat::from_rotation_arc(Vec3::Z, dir);
        let s = Vec3::new(0.04, 0.04, 0.08 + sp * 0.09);
        let (x0, x1, z0, z1) = (r.x0 as f32, r.x1 as f32, r.z0 as f32, r.z1 as f32);
        for (i, (e, p)) in d.list.iter_mut().enumerate() {
            *p += v * dt * (0.7 + (i % 5) as f32 * 0.12);
            // out of the room: back in on the far side, anywhere along it
            if p.x > x1 - 0.1 {
                *p = Vec3::new(
                    x0 + 0.1,
                    (0.2 + d.dice.next() * 3.3) as f32,
                    z0 + d.dice.next() as f32 * (z1 - z0),
                );
            }
            if p.x < x0 + 0.05 {
                p.x = x1 - 0.15;
            }
            if p.z > z1 {
                p.z = z0;
            }
            if p.z < z0 {
                p.z = z1;
            }
            if p.y < 0.05 {
                *p = Vec3::new(
                    x0 + d.dice.next() as f32 * (x1 - x0),
                    (3.2 + d.dice.next() * 0.4) as f32,
                    z0 + d.dice.next() as f32 * (z1 - z0),
                );
            }
            if p.y > 3.6 {
                p.y = 0.2;
            }
            if let Ok(mut t) = tf.get_mut(*e) {
                *t = Transform::from_translation(*p).with_rotation(q).with_scale(s);
            }
        }
        // dust shows less in a dark room
        if let Some(mut m) = materials.get_mut(&d.mat) {
            let a = 0.3 + 0.45 * shown[d.room] as f32;
            if (m.base_color.alpha() - a).abs() > 0.004 {
                m.base_color.set_alpha(a);
            }
        }
    }
}

/// Each frame: which walls sink (the cutaway) and which doors are shut (shipview.js update). The fighter's position
/// and the camera's turn decide.
fn cutaway(
    time: Res<Time>,
    game: Res<Game>,
    shared: Option<Res<Shared>>,
    mut scene: ResMut<ShipScene>,
    mut meshes: ResMut<Assets<Mesh>>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
) {
    let live = Live::of(&game, shared.as_deref());
    let Some(map) = live.map() else { return };
    if scene.panels.is_empty() {
        return;
    }
    let Some(me) = live.my_pos() else {
        return;
    };
    let turn = camera_turn(&cams).unwrap_or(0.62);
    let (cx, cz) = (turn.sin(), turn.cos());
    let here = map.near_room(me.x, me.z);
    let k = (time.delta_secs_f64() * 7.0).min(1.0);
    let scene = &mut *scene;
    for p in &mut scene.panels {
        let (mx, mz) = ((p.x0 + p.x1) / 2.0, (p.z0 + p.z1) / 2.0);
        let near = (mx - me.x) * cx + (mz - me.z) * cz > 0.6;
        let own = p.sides.iter().any(|&(r, nx, nz)| r == here && nx * cx + nz * cz > 0.3);
        let mut goal = match p.door {
            Some(d) => {
                if map.doors.get(d).is_some_and(|d| d.locked) {
                    p.h
                } else {
                    0.0
                }
            }
            None => p.h,
        };
        if near || own {
            goal = goal.min(LOW);
        }
        let before = p.cur;
        if p.first {
            p.first = false;
            p.cur = goal;
        } else if (goal - p.cur).abs() > 0.003 {
            p.cur += (goal - p.cur) * k;
        } else {
            p.cur = goal;
        }
        if p.cur != before || p.groups.is_empty() {
            for &g in &p.groups {
                scene.groups[g].dirty = true;
            }
        }
    }
    // set every box from its panel's current height
    for g in &mut scene.groups {
        if !g.dirty {
            continue;
        }
        g.dirty = false;
        let mut buf = MeshBuf::default();
        for &bi in &g.boxes {
            let b = &scene.boxes[bi];
            let y1 = b.b.y1.min(scene.panels[b.panel].cur);
            if y1 - b.b.y0 <= 0.01 {
                continue;
            }
            let bx = Bx { y1, ..b.b };
            if g.glass {
                buf.cube_alpha(&bx, hexn(0xe8e5d8), 1.0, 0.2);
            } else {
                buf.cube(&bx, b.color, 0.62);
            }
        }
        if let Some(mut m) = meshes.get_mut(&g.mesh) {
            *m = buf.mesh();
        }
    }
}
