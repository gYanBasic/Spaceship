//! Turning voxel grids into meshes, and the skins (src/skins.js, the drawing side of src/voxels.js and src/view.js).
//! Owned by the voxels agent.
//!
//! Each part is drawn as up to three meshes. The solid mesh carries the cubes' colours (with the JS view's corner
//! shading and its small per-cube jitter) under real lighting: PBR, satin rather than toon. The glow mesh holds what
//! lights itself, unlit and brighter than white so it blooms: the light materials (seams, the giant's violet optics
//! and vents, lamps, screens, eyes) and the faces of freshly cut cubes, which cool from white to red to dark as in
//! the JS shader. The flicker mesh holds a small robot's failing seams, whose material blinks. The heat is baked into
//! the meshes on the CPU: a part is rebuilt only when one of its cubes changes heat stage (see `glow_stamp`), so a
//! cold part is never rebuilt.
pub mod skins;

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::material::OpaqueRendererMethod;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use sim::voxels::{COLOR, Grid, MAT, SHOULDER};

pub use skins::{Design, Look, Skins, dress, fine_grid, shape, skin_of, skins};

/// The six faces: normal, then the two in-face axes (the JS order, which also sets the winding).
const FACES: [[[i64; 3]; 3]; 6] = [
    [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
    [[-1, 0, 0], [0, 0, 1], [0, 1, 0]],
    [[0, 1, 0], [0, 0, 1], [1, 0, 0]],
    [[0, -1, 0], [1, 0, 0], [0, 0, 1]],
    [[0, 0, 1], [1, 0, 0], [0, 1, 0]],
    [[0, 0, -1], [0, 1, 0], [1, 0, 0]],
];

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
/// A 0xRRGGBB colour in linear light, as three.js reads a hex colour.
pub fn linear(hex: u32) -> [f32; 3] {
    let ch = |s: u32| srgb_to_linear(((hex >> s) & 255) as f32 / 255.0);
    [ch(16), ch(8), ch(0)]
}

/// How a material lights itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    /// lit by the world only
    None,
    /// a thin line of warm white light whatever its own colour (the fighter's seams; the JS GLOW)
    Glow,
    /// its own colour, glowing (the giant's violet optics and vents; the JS LIT)
    Lit,
    /// its own colour, failing: it flickers (a small robot's last working seam; the JS FLICK)
    Flick,
    /// a lamp, screen or eye: its own colour, glowing (eyes in the eye's colour)
    Lamp,
}

/// Which materials light themselves.
pub fn light_of(m: u8) -> Light {
    match m {
        MAT::SEAM => Light::Glow,
        MAT::G_GLOW | MAT::ION => Light::Lit,
        MAT::R_LIGHT => Light::Flick,
        MAT::LAMP | MAT::SCREEN | MAT::EYE | MAT::EYE_M => Light::Lamp,
        _ => Light::None,
    }
}

/// How bright the glowing faces are (linear, above 1 blooms). Seams and fresh cuts are the brightest things a body
/// carries.
pub const GLOW_GAIN: f32 = 4.0;
/// Red-hot cuts: bright enough to bloom, not so bright the tone mapping turns them orange.
pub const RED_GAIN: f32 = 1.7;
/// The giant's violet lights: their own colour, as the JS draws them (1.4 times), raised to bloom.
pub const LIT_GAIN: f32 = 1.4 * 3.0;
/// Lamps and screens: their own colour, raised a little less.
pub const LAMP_GAIN: f32 = 2.2;
/// A fighter's eye light (the JS view draws a box of this colour over the eye).
pub const EYE_COLOR: u32 = 0xfffdf0;
/// The warm white of a seam.
pub const SEAM_LIGHT: [f32; 3] = [1.0, 0.95, 0.84];

/// The heat stage of a cube cut at `heat`, at `now`: 0 cold, 1 white hot, 2 red, 3 dark red, 4 cooling. The JS
/// shader's steps: white for 0.16 s, red until 0.75 s, dark red until 1.7 s, fading until 3.2 s.
pub fn heat_stage(heat: f32, now: f64) -> u8 {
    let age = now - heat as f64;
    if age < 0.16 {
        1
    } else if age < 0.75 {
        2
    } else if age < 1.7 {
        3
    } else if age < 3.2 {
        4
    } else {
        0
    }
}

/// A number that changes exactly when the drawn heat of the grid's cubes changes: rebuild the part's meshes when it
/// does. 0 when nothing is hot.
pub fn glow_stamp(g: &Grid, now: f64) -> u64 {
    let mut h: u64 = 0;
    for (i, &t) in g.heat.iter().enumerate() {
        if g.mat[i] == 0 || light_of(g.mat[i]) != Light::None {
            continue;
        }
        let st = heat_stage(t, now);
        if st != 0 {
            h = (h ^ ((i as u64) << 3 | st as u64))
                .wrapping_mul(0x100000001b3)
                .wrapping_add(1);
        }
    }
    h
}

#[derive(Default)]
struct Builder {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Builder {
    fn mesh(self) -> Option<Mesh> {
        if self.idx.is_empty() {
            return None;
        }
        Some(
            Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx)),
        )
    }
}

/// The meshes of one part. Any may be missing when it would be empty.
#[derive(Default)]
pub struct PartMeshes {
    /// lit by the world: give it `VoxelMaterials::solid`
    pub solid: Option<Mesh>,
    /// lights itself: give it `VoxelMaterials::glow`
    pub glow: Option<Mesh>,
    /// failing lights: give it one of `VoxelMaterials::flick`
    pub flick: Option<Mesh>,
}

/// The meshes of a grid as it looks at `now`: only faces between a cube that shows and one that does not (a cube a
/// blade has pushed aside shows as empty), in metres in the grid's frame, with the JS view's corner shading.
pub fn part_meshes(g: &Grid, now: f64) -> PartMeshes {
    let s = g.cube() as f32;
    let lin: Vec<[f32; 3]> = COLOR.iter().map(|&c| linear(c)).collect();
    let eye = linear(EYE_COLOR);
    let (mut solid, mut glow, mut flick) = (Builder::default(), Builder::default(), Builder::default());
    g.each(|x, y, z, m, i| {
        if g.parted[i] != 0 {
            return;
        }
        let (x, y, z) = (x as i64, y as i64, z as i64);
        let c = lin[m as usize];
        let jit = 1.0 + ((((x * 73) ^ (y * 19) ^ (z * 37)) % 7) as f32 / 7.0 - 0.5) * 0.05;
        let light = light_of(m);
        let stage = if light == Light::None {
            heat_stage(g.heat[i], now)
        } else {
            0
        };
        for [n, u, w] in FACES {
            if g.seen(x + n[0], y + n[1], z + n[2]) != 0 {
                continue;
            }
            // the colour of each corner, and how many cubes crowd it (for the corner shading)
            let mut ao = [0u8; 4];
            let mut corners = [[0f32; 3]; 4];
            let mut cols = [[0f32; 4]; 4];
            for (k, (a, b)) in [(-1i64, -1i64), (1, -1), (1, 1), (-1, 1)].into_iter().enumerate() {
                let at = |d: usize| {
                    (([x, y, z][d] as f64 + 0.5 + n[d] as f64 * 0.5 + (u[d] * a + w[d] * b) as f64 * 0.5)
                        - [g.ox, g.oy, g.oz][d]) as f32
                        * s
                };
                corners[k] = [at(0), at(1), at(2)];
                let q = |uu: i64, ww: i64| {
                    let p = |d: usize| [x, y, z][d] + n[d] + u[d] * uu + w[d] * ww;
                    (g.seen(p(0), p(1), p(2)) != 0) as u8
                };
                let (s1, s2) = (q(a, 0), q(0, b));
                let kk = if s1 != 0 && s2 != 0 { 3 } else { s1 + s2 + q(a, b) };
                ao[k] = kk;
                let sh = jit * (1.0 - kk as f32 * 0.13);
                cols[k] = match (light, stage) {
                    (Light::Glow, _) => [
                        SEAM_LIGHT[0] * GLOW_GAIN,
                        SEAM_LIGHT[1] * GLOW_GAIN,
                        SEAM_LIGHT[2] * GLOW_GAIN,
                        1.0,
                    ],
                    (Light::Lit, _) => [c[0] * LIT_GAIN, c[1] * LIT_GAIN, c[2] * LIT_GAIN, 1.0],
                    (Light::Lamp, _) => {
                        let c = if m == MAT::EYE { eye } else { c };
                        [c[0] * LAMP_GAIN, c[1] * LAMP_GAIN, c[2] * LAMP_GAIN, 1.0]
                    }
                    (Light::Flick, _) => [c[0], c[1], c[2], 1.0],
                    // fresh cuts: white hot, red, dark red, then the cube's own colour coming back through a dull red
                    (_, 1) => [1.0 * GLOW_GAIN, 0.98 * GLOW_GAIN, 0.96 * GLOW_GAIN, 1.0],
                    (_, 2) => [1.0 * RED_GAIN, 0.13 * RED_GAIN, 0.05 * RED_GAIN, 1.0],
                    (_, 3) => [0.6, 0.03, 0.02, 1.0],
                    (_, 4) => {
                        let mixc = |v: f32, r: f32| v * sh * 0.3 * 0.25 + r * 0.75;
                        [mixc(c[0], 0.2), mixc(c[1], 0.01), mixc(c[2], 0.01), 1.0]
                    }
                    _ => [c[0] * sh, c[1] * sh, c[2] * sh, 1.0],
                };
            }
            let b = match (light, stage) {
                (Light::None, 0) => &mut solid,
                (Light::Flick, _) => &mut flick,
                _ => &mut glow,
            };
            let base = b.pos.len() as u32;
            for k in 0..4 {
                b.pos.push(corners[k]);
                b.nor.push([n[0] as f32, n[1] as f32, n[2] as f32]);
                b.col.push(cols[k]);
            }
            // split each quad along the diagonal that keeps the corner shading smooth
            if ao[0] + ao[2] > ao[1] + ao[3] {
                b.idx.extend([base + 1, base + 2, base + 3, base + 1, base + 3, base]);
            } else {
                b.idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
    });
    PartMeshes {
        solid: solid.mesh(),
        glow: glow.mesh(),
        flick: flick.mesh(),
    }
}

// ---------------------------------------------------------------- materials and the plugin

/// The shared materials every voxel part is drawn with.
#[derive(Resource, Clone)]
pub struct VoxelMaterials {
    /// PBR with vertex colours: satin, a little metal, so the light slides over the plates
    pub solid: Handle<StandardMaterial>,
    /// unlit, the vertex colours brighter than white: blooms
    pub glow: Handle<StandardMaterial>,
    /// four failing lights, each blinking on its own pattern
    pub flick: [Handle<StandardMaterial>; 4],
}

/// The time the heat is measured against: the simulation's clock (the JS `sim.time`). The view sets it every frame;
/// left alone it follows the app's clock.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct HeatClock {
    pub now: f64,
    /// set true once the view drives `now` itself
    pub driven: bool,
}

/// One drawn part: the cubes it is drawn from (already shaped for the look; see `shape`), drawn on child entities.
/// Replace `grid` (through `set`) when the cubes change; the meshes follow, and follow the heat on their own.
#[derive(Component)]
pub struct VoxelPart {
    grid: Grid,
    stamp: Option<u64>,
    kids: Vec<Entity>,
    /// cast shadows (on by default)
    pub shadows: bool,
}

impl VoxelPart {
    pub fn new(grid: Grid) -> Self {
        VoxelPart {
            grid,
            stamp: None,
            kids: Vec::new(),
            shadows: true,
        }
    }
    pub fn grid(&self) -> &Grid {
        &self.grid
    }
    /// New cubes for this part: its meshes are rebuilt next frame.
    pub fn set(&mut self, grid: Grid) {
        self.grid = grid;
        self.stamp = None;
    }
}

/// Draws `VoxelPart`s: their meshes, rebuilt when their cubes or heat change, and the failing lights' blinking.
pub struct VoxelsPlugin;

impl Plugin for VoxelsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HeatClock>()
            .add_systems(Startup, make_materials)
            .add_systems(
                PostUpdate,
                (tick_clock, build_parts, flicker)
                    .chain()
                    .before(TransformSystems::Propagate),
            );
    }
}

fn make_materials(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let solid = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.52,
        metallic: 0.12,
        reflectance: 0.45,
        ..default()
    });
    // the lights are always drawn forward: a deferred colour buffer (the places') stops at white, and they must stay
    // brighter than white to glow
    let glow = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        opaque_render_method: OpaqueRendererMethod::Forward,
        ..default()
    });
    let flick = std::array::from_fn(|_| {
        materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            opaque_render_method: OpaqueRendererMethod::Forward,
            ..default()
        })
    });
    commands.insert_resource(VoxelMaterials { solid, glow, flick });
}

fn tick_clock(mut clock: ResMut<HeatClock>, time: Res<Time>) {
    if !clock.driven {
        clock.now = time.elapsed_secs_f64();
    }
}

fn build_parts(
    mut commands: Commands,
    clock: Res<HeatClock>,
    mats: Option<Res<VoxelMaterials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut parts: Query<(Entity, &mut VoxelPart)>,
) {
    let Some(mats) = mats else { return };
    for (e, mut p) in &mut parts {
        let st = glow_stamp(&p.grid, clock.now);
        if p.stamp == Some(st) {
            continue;
        }
        let p = &mut *p;
        p.stamp = Some(st);
        for k in p.kids.drain(..) {
            if let Ok(mut c) = commands.get_entity(k) {
                c.despawn();
            }
        }
        let pm = part_meshes(&p.grid, clock.now);
        let mut kid = |mesh: Option<Mesh>, mat: Handle<StandardMaterial>, shadow: bool| {
            if let Some(mesh) = mesh {
                let mut c = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat), Transform::IDENTITY));
                if !shadow {
                    c.insert(NotShadowCaster);
                }
                let id = c.id();
                commands.entity(e).add_child(id);
                p.kids.push(id);
            }
        };
        kid(pm.solid, mats.solid.clone(), p.shadows);
        kid(pm.glow, mats.glow.clone(), p.shadows);
        kid(pm.flick, mats.flick[e.index_u32() as usize % 4].clone(), false);
    }
}

/// The JS shader's flicker: a failing light is mostly dim, and in bursts it stutters bright.
pub fn flicker_level(now: f64, cell: f64) -> f32 {
    let fract = |v: f64| v - v.floor();
    let f = fract(((now * 8.0 + cell * 17.0).floor() * 91.7 + cell * 47.0).sin() * 43758.5453);
    let burst = fract(((now * 0.9 + cell * 5.0).floor() * 12.3).sin() * 4375.85) >= 0.55;
    if f > 0.45 && burst { 1.5 * GLOW_GAIN / 2.0 } else { 0.22 }
}

fn flicker(clock: Res<HeatClock>, mats: Option<Res<VoxelMaterials>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(mats) = mats else { return };
    for (k, h) in mats.flick.iter().enumerate() {
        let v = flicker_level(clock.now, 0.13 + k as f64 * 0.21);
        if let Some(mut m) = materials.get_mut(h) {
            let want = Color::linear_rgb(v, v, v);
            if m.base_color != want {
                m.base_color = want;
            }
        }
    }
}

// ---------------------------------------------------------------- the mature look's shoulders

/// The upper arm's and forearm's lengths, and where the simulation puts each shoulder out from the middle.
const UPPER: f32 = 0.47;
const LOWER: f32 = 0.6;
const WIDE: f32 = 0.47;

/// The mature look draws each shoulder closer in than the simulation's joint, as on an adult, and bends the arm again
/// from there to the same hand. The shoulder slides back out only as far as a stretched arm needs to reach. Drawing
/// only. `t`, `u` and `a` are the torso's, upper arm's and forearm's transforms as the simulation places them; side
/// is 1 for the left arm, -1 for the right.
pub fn bend_arm(t: &Transform, u: &mut Transform, a: &mut Transform, side: f32) {
    // a body of another size class (sim::body) is drawn scaled: every length with it
    let k = t.scale.x;
    let (upper, lower, wide) = (UPPER * k, LOWER * k, WIDE * k);
    let reach = upper + lower - 0.002;
    let sh = SHOULDER as f32 * k;
    let near = t.rotation * Vec3::new(side * sh, 0.56 * k, 0.0) + t.translation;
    let out = t.rotation * Vec3::new(side * wide, 0.56 * k, 0.0) + t.translation - near;
    let hand0 = a.rotation * Vec3::new(0.0, -lower, 0.0) + a.translation;
    // the nearest shoulder on the line from near to the joint that still reaches the hand: solve
    // |near + t out - hand| = reach
    let s0 = near - hand0;
    let (qa, qb, qc) = (
        out.length_squared(),
        2.0 * out.dot(s0),
        s0.length_squared() - reach * reach,
    );
    let mut k = 0.0;
    if qc > 0.0 {
        let disc = qb * qb - 4.0 * qa * qc;
        k = if disc < 0.0 {
            1.0
        } else {
            ((-qb - disc.sqrt()) / (2.0 * qa)).clamp(0.0, 1.0)
        };
    }
    let s = near + out * k;
    // the elbow: same lengths, bent the same way as before
    let d = reach.min((lower - upper + 0.01).max(s.distance(hand0)));
    let x = (upper * upper - lower * lower + d * d) / (2.0 * d);
    let h = (upper * upper - x * x).max(0.0).sqrt();
    let hand = (hand0 - s).normalize();
    let mut v = a.translation - s;
    v -= hand * v.dot(hand);
    if v.length_squared() < 1e-8 {
        v = t.rotation * Vec3::Z;
    }
    let v = v.normalize();
    let e = s + hand * x + v * h;
    // turn each piece by the least turn that points it the new way
    let up = u.rotation * Vec3::Y;
    u.rotation = Quat::from_rotation_arc(up, (s - e).normalize()) * u.rotation;
    u.translation = s;
    let up = a.rotation * Vec3::Y;
    a.rotation = Quat::from_rotation_arc(up, (e - hand0).normalize()) * a.rotation;
    a.translation = e;
}

/// Is this arm still joined to this torso at the shoulder, and the forearm to it at the elbow (as the simulation places
/// them)?
pub fn joined(t: &Transform, u: &Transform, a: &Transform, side: f32) -> bool {
    let k = t.scale.x;
    let j = t.rotation * Vec3::new(side * WIDE * k, 0.56 * k, 0.0) + t.translation;
    if j.distance(u.translation) > 0.12 {
        return false;
    }
    let j = u.rotation * Vec3::new(0.0, -UPPER * k, 0.0) + u.translation;
    j.distance(a.translation) < 0.12
}
