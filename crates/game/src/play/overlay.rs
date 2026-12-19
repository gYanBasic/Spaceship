//! The ship's systems drawn over the rooms (src/overlay.js), for the screen only (the simulation never sees this).
//!   Flow overlay (on when asked, key O): every link of the systems graph lit up along its real conduit (the pipes,
//!   cable trays and belt the rooms show, laid by sim::conduits), with pulses that move in the flow's direction. More
//!   flow: more and faster pulses. A dead link is a dim dashed track. Links without a body (shields, door holds) run
//!   along the floor.
//!   Machine markers (always): a health bar over any machine in trouble (over every machine while the overlay is on),
//!   sparks from broken ones and from hits, a striped clamp on a patched one, a lock over the sealed reactor, and a
//!   hex lattice around every machine a shield covers, as strong as the shield's charge, flickering when hit.
//! Colour AND pattern tell the flows apart, so it reads without colour too. Colours keep clear of the game's owned
//! ones: red with white is heat, cyan the player's shield, violet the giant, rust the robots.
//! Reads sim.systems, sim.machines and sim.map. Draws nothing without them (the arena).
//!
//! In Bevy: the flows and the lattices are materials with their own fragment shaders (overlay/flow.wesl,
//! overlay/dome.wesl, ports of the JS shaders); the status markers, which the JS painted on small canvases, are
//! painted with egui straight onto the screen over each machine.
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, CompareFunction, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use sim::conduits::{Conduit, conduits_for};
use sim::systems::Node;

use super::ship::paint::{self, hex, hexn};
use super::{Game, Play};
use crate::net::{Live, Shared};

/// One look per kind of flow. pattern: the pulse shape in the shader. gap: metres between pulses. speed: metres a
/// second at full.
pub struct Flow {
    pub key: &'static str,
    pub name: &'static str,
    pub color: &'static str,
    pub pattern: f32,
    pub width: f64,
    pub gap: f32,
    pub speed: f64,
    pub look: &'static str,
}

pub const FLOWS: [Flow; 6] = [
    Flow {
        key: "power",
        name: "Power",
        color: "#f2c12e",
        pattern: 0.0,
        width: 0.4,
        gap: 1.3,
        speed: 3.2,
        look: "arrows on a thin line",
    },
    Flow {
        key: "coolant",
        name: "Coolant",
        color: "#3f6fd8",
        pattern: 1.0,
        width: 0.38,
        gap: 0.9,
        speed: 1.6,
        look: "round beads with a trail",
    },
    Flow {
        key: "matter",
        name: "Scrap",
        color: "#8ea83c",
        pattern: 2.0,
        width: 0.38,
        gap: 1.3,
        speed: 1.0,
        look: "square chunks",
    },
    Flow {
        key: "gravity",
        name: "Gravity",
        color: "#aeb9c6",
        pattern: 3.0,
        width: 0.38,
        gap: 0.6,
        speed: 1.2,
        look: "chevrons",
    },
    Flow {
        key: "shield",
        name: "Shield",
        color: "#f1d9a4",
        pattern: 4.0,
        width: 0.26,
        gap: 0.6,
        speed: 0.5,
        look: "double rail, diamonds",
    },
    Flow {
        key: "hold",
        name: "Lock hold",
        color: "#d9d6cc",
        pattern: 5.0,
        width: 0.16,
        gap: 0.5,
        speed: 0.0,
        look: "thin dotted line",
    },
];
pub fn flow(key: &str) -> Option<&'static Flow> {
    FLOWS.iter().find(|f| f.key == key)
}
/// a machine's shield: pale amber, never the player's cyan
pub const SHIELD_COLOR: &str = "#f1d9a4";
const IVORY: &str = "#ece4cc";
const SPARK: [&str; 3] = ["#f4ecd2", "#f2d36a", "#e9dcae"];
const STRIPE: [u32; 2] = [0xd9b13b, 0x2b2e2d];
/// the highlight sits this far above the conduit it follows
const LIFT: f64 = 0.05;
const MAX_SPARKS: usize = 256;

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}
fn toward(v: f64, to: f64, step: f64) -> f64 {
    if v < to { to.min(v + step) } else { to.max(v - step) }
}

/// Is the flow overlay wanted (O)? Machine markers show either way.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Flows {
    pub on: bool,
}

// ---------------------------------------------------------------- the two shaders

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct FlowU {
    pub color: Vec4,
    /// amount shown, live, phase, gap
    pub a: Vec4,
    /// half width, seed, fade, pattern
    pub b: Vec4,
    /// density of pulses
    pub c: Vec4,
}

/// One flow's strip (overlay/flow.wesl): drawn over everything, as the JS drew it without a depth test.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct FlowMaterial {
    #[uniform(0)]
    pub u: FlowU,
}

impl Material for FlowMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://game/play/overlay/flow.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(d) = descriptor.depth_stencil.as_mut() {
            d.depth_compare = Some(CompareFunction::Always);
            d.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct DomeU {
    pub color: Vec4,
    /// middle, charge
    pub centre: Vec4,
    /// hit, gone, time, fade
    pub d: Vec4,
    /// the camera's position
    pub cam: Vec4,
}

/// The hex lattice round a shielded machine (overlay/dome.wesl): both sides drawn, no depth written.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct DomeMaterial {
    #[uniform(0)]
    pub u: DomeU,
}

impl Material for DomeMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://game/play/overlay/dome.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(d) = descriptor.depth_stencil.as_mut() {
            d.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- state

/// Where a node stands: its machine's box, or its doorway.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub x0: f64,
    pub z0: f64,
    pub x1: f64,
    pub z1: f64,
    pub h: f64,
    pub x: f64,
    pub z: f64,
}

/// What a marker shows (overlay.js paint's `st`).
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    /// the overlay is on: the whole card even for a sealed machine
    pub full: bool,
    pub sealed: bool,
    pub health: f64,
    pub broken: bool,
    pub power: Option<f64>,
    pub patch: f64,
    pub charge: Option<f64>,
    pub heat: f64,
}

struct LinkSt {
    link: Option<usize>,
    from: String,
    to: String,
    flow: &'static Flow,
    mat: Handle<FlowMaterial>,
    shown: f64,
    phase: f64,
    live: f64,
}

struct DomeSt {
    entity: Entity,
    mat: Handle<DomeMaterial>,
    size: Vec3,
    centre: Vec3,
    ring: Entity,
}

/// One node's markers.
pub struct Mark {
    pub id: String,
    pub s: Spot,
    health: f64,
    charge: f64,
    hit: f64,
    gone: f64,
    was_up: bool,
    next: f64,
    /// the card over it, when shown
    pub status: Option<Status>,
    band: Option<Entity>,
    dome: Option<DomeSt>,
}

struct Spark {
    p: Vec3,
    v: Vec3,
    life: f32,
    max: f32,
    color: usize,
}

/// The overlay's state: built once per ship (and again after a reset).
#[derive(Resource, Default)]
pub struct OverlayScene {
    name: Option<String>,
    seen: f64,
    root: Option<Entity>,
    flow_root: Option<Entity>,
    pub fade: f64,
    time: f64,
    links: Vec<LinkSt>,
    pub marks: Vec<Mark>,
    sparks: Vec<Spark>,
    pool: Vec<Entity>,
    spark_mats: Vec<Handle<StandardMaterial>>,
    stripe_mats: Vec<Handle<StandardMaterial>>,
    ring_mat: Option<Handle<StandardMaterial>>,
    cube: Option<Handle<Mesh>>,
    sphere: Option<Handle<Mesh>>,
    dice: u32,
}

impl OverlayScene {
    /// Math.random for the look only (sparks): the simulation's dice are never touched.
    fn random(&mut self) -> f32 {
        let mut x = if self.dice == 0 { 0x9e3779b9 } else { self.dice };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.dice = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

pub struct OverlayPlugin;

impl Plugin for OverlayPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "overlay/flow.wesl");
        embedded_asset!(app, "overlay/dome.wesl");
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin::default());
        }
        app.add_plugins((
            MaterialPlugin::<FlowMaterial>::default(),
            MaterialPlugin::<DomeMaterial>::default(),
        ))
        .init_resource::<Flows>()
        .init_resource::<OverlayScene>()
        .add_systems(Update, draw.after(super::ship::Built).in_set(Play::Draw))
        .add_systems(EguiPrimaryContextPass, cards);
    }
}

/// Where a node stands: its machine's box, or its doorway. None if it has no place in the rooms.
fn spot(live: Live, id: &str) -> Option<Spot> {
    let map = live.map()?;
    let m = live
        .machines()
        .iter()
        .find(|m| m.id == id)
        .or_else(|| map.machines.iter().find(|m| m.id == id));
    if let Some(m) = m {
        return Some(Spot {
            x0: m.bx.x0,
            z0: m.bx.z0,
            x1: m.bx.x1,
            z1: m.bx.z1,
            h: m.size[1],
            x: m.p.x,
            z: m.p.z,
        });
    }
    let d = map.doors.iter().find(|d| d.id == id)?;
    let [x0, z0, x1, z1] = d.rect;
    Some(Spot {
        x0,
        z0,
        x1,
        z1,
        h: 3.9,
        x: d.at.x,
        z: d.at.z,
    })
}

/// A strip along a conduit's middle line, lifted to the top of the thing it follows: along (metres) and across (-1
/// left .. 1 right) in uv for the shader. Square joints at the bends; a rise or drop keeps the width of the run beside
/// it.
fn ribbon(c: &Conduit, hw: f64) -> Mesh {
    let pts: Vec<[f64; 3]> = c
        .pts
        .iter()
        .map(|p| [p.x, (if p.y > 0.005 { p.y + c.top } else { 0.0 }) + LIFT, p.z])
        .collect();
    let n = pts.len();
    // each piece's sideways vector: square to it on the floor; an upright piece takes its neighbour's
    let mut side: Vec<Option<[f64; 2]>> = (0..n - 1)
        .map(|i| {
            let (dx, dz) = (pts[i + 1][0] - pts[i][0], pts[i + 1][2] - pts[i][2]);
            let l = dx.hypot(dz);
            (l > 1e-4).then(|| [-dz / l, dx / l])
        })
        .collect();
    for i in 0..side.len() {
        if side[i].is_none() {
            side[i] = side[..i]
                .iter()
                .rev()
                .find_map(|s| *s)
                .or_else(|| side[i..].iter().find_map(|s| *s))
                .or(Some([1.0, 0.0]));
        }
    }
    let (mut pos, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    let mut u = 0.0;
    for i in 0..n {
        let p = pts[i];
        let n0 = if i > 0 { side[i - 1] } else { None };
        let n1 = side.get(i).copied().flatten();
        let mut m = match (n0, n1) {
            (Some(a), Some(b)) => [a[0] + b[0], a[1] + b[1]],
            (Some(a), None) | (None, Some(a)) => a,
            _ => [1.0, 0.0],
        };
        let ml = m[0].hypot(m[1]);
        let ml = if ml == 0.0 { 1.0 } else { ml };
        m = [m[0] / ml, m[1] / ml];
        let k = match (n0, n1) {
            (Some(a), Some(_)) => 1.0 / (m[0] * a[0] + m[1] * a[1]).max(0.3),
            _ => 1.0,
        };
        if i > 0 {
            let q = pts[i - 1];
            u += ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
        }
        pos.push([
            (p[0] + m[0] * hw * k) as f32,
            p[1] as f32,
            (p[2] + m[1] * hw * k) as f32,
        ]);
        pos.push([
            (p[0] - m[0] * hw * k) as f32,
            p[1] as f32,
            (p[2] - m[1] * hw * k) as f32,
        ]);
        uv.push([u as f32, 1.0]);
        uv.push([u as f32, -1.0]);
        if i + 1 < n {
            let v = (i * 2) as u32;
            idx.extend([v, v + 1, v + 2, v + 1, v + 3, v + 2]);
        }
    }
    let nor = vec![[0.0f32, 1.0, 0.0]; pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

/// A dashed ring on the floor round a spot.
fn ring_mesh(r: f64) -> Mesh {
    let (mut pos, mut idx) = (Vec::new(), Vec::new());
    let k = 28;
    for i in (0..k).step_by(2) {
        let a0 = i as f64 / k as f64 * std::f64::consts::TAU;
        let a1 = (i + 1) as f64 / k as f64 * std::f64::consts::TAU;
        let v = pos.len() as u32;
        for a in [a0, a1] {
            pos.push([(a.cos() * (r - 0.06)) as f32, 0.0, (a.sin() * (r - 0.06)) as f32]);
            pos.push([(a.cos() * (r + 0.06)) as f32, 0.0, (a.sin() * (r + 0.06)) as f32]);
        }
        idx.extend([v, v + 1, v + 2, v + 1, v + 3, v + 2]);
    }
    let nor = vec![[0.0f32, 1.0, 0.0]; pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_indices(Indices::U32(idx))
}

#[allow(clippy::too_many_arguments)]
fn build(
    commands: &mut Commands,
    live: Live,
    o: &mut OverlayScene,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    flow_mats: &mut Assets<FlowMaterial>,
) {
    let (Some(map), Some(sys)) = (live.map(), live.systems()) else {
        return;
    };
    let root = commands
        .spawn((Transform::IDENTITY, Visibility::Visible, Name::new("overlay")))
        .id();
    let flow_root = commands
        .spawn((Transform::IDENTITY, Visibility::Hidden, Name::new("flows")))
        .id();
    commands.entity(root).add_child(flow_root);
    o.root = Some(root);
    o.flow_root = Some(flow_root);
    // every link and each lock's hold on its door, along its conduit (the same one the rooms draw)
    let c = conduits_for(map, &sys.links());
    for (i, cd) in c.list.iter().enumerate() {
        let Some(f) = flow(&cd.flow) else { continue };
        if cd.pts.len() < 2 {
            continue;
        }
        let col = hex(f.color);
        let mat = flow_mats.add(FlowMaterial {
            u: FlowU {
                color: Vec4::new(col[0], col[1], col[2], 1.0),
                a: Vec4::new(0.0, 0.0, 0.0, f.gap),
                b: Vec4::new((f.width / 2.0) as f32, i as f32 * 1.37, 0.0, f.pattern),
                c: Vec4::ZERO,
            },
        });
        let e = commands
            .spawn((
                Mesh3d(meshes.add(ribbon(cd, f.width / 2.0))),
                MeshMaterial3d(mat.clone()),
                Transform::IDENTITY,
                NotShadowCaster,
            ))
            .id();
        commands.entity(flow_root).add_child(e);
        o.links.push(LinkSt {
            link: cd.link,
            from: cd.from.clone(),
            to: cd.to.clone(),
            flow: f,
            mat,
            shown: 0.0,
            phase: 0.0,
            live: 0.0,
        });
    }
    // markers for every node that stands somewhere
    for n in sys.nodes() {
        let Some(s) = spot(live, &n.id) else { continue };
        if n.kind == "scrap" {
            continue;
        }
        let next = o.random() as f64;
        o.marks.push(Mark {
            id: n.id.clone(),
            s,
            health: n.health,
            charge: n.shield_charge,
            hit: 0.0,
            gone: 0.0,
            was_up: n.shield_charge > 0.0,
            next,
            status: None,
            band: None,
            dome: None,
        });
    }
    // sparks: a pool of small boxes
    let cube = o.cube.get_or_insert_with(|| meshes.add(paint::unit_cube())).clone();
    if o.spark_mats.is_empty() {
        o.spark_mats = SPARK
            .iter()
            .chain([SHIELD_COLOR].iter())
            .map(|h| {
                materials.add(StandardMaterial {
                    base_color: paint::color(paint::scale(hex(h), 1.6)),
                    unlit: true,
                    ..default()
                })
            })
            .collect();
        o.stripe_mats = STRIPE
            .iter()
            .map(|&c| {
                materials.add(StandardMaterial {
                    base_color: paint::color(hexn(c)),
                    unlit: true,
                    ..default()
                })
            })
            .collect();
        o.ring_mat = Some(materials.add(StandardMaterial {
            base_color: paint::color(hex(SHIELD_COLOR)).with_alpha(0.45),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }));
    }
    o.pool = (0..MAX_SPARKS)
        .map(|_| {
            let e = commands
                .spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(o.spark_mats[0].clone()),
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    NotShadowCaster,
                ))
                .id();
            commands.entity(root).add_child(e);
            e
        })
        .collect();
}

/// Each frame: the flows' strips and every node's markers. on: the flow overlay wanted.
#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    shared: Option<Res<Shared>>,
    flows: Res<Flows>,
    mut o: ResMut<OverlayScene>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut flow_mats: ResMut<Assets<FlowMaterial>>,
    mut dome_mats: ResMut<Assets<DomeMaterial>>,
    mut items: Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
    mut vis: Query<&mut Visibility, Without<MeshMaterial3d<StandardMaterial>>>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
) {
    let dt = time.delta_secs_f64();
    let live = Live::of(&game, shared.as_deref());
    let name = live.map().map(|m| m.name.clone());
    let have = name.is_some() && live.systems().is_some();
    // a new ship, a reset (the clock went back) or the arena: build again
    if !have || name != o.name || live.time() < o.seen {
        if let Some(root) = o.root.take() {
            commands.entity(root).despawn();
        }
        let keep = (
            o.spark_mats.clone(),
            o.stripe_mats.clone(),
            o.ring_mat.clone(),
            o.cube.clone(),
            o.sphere.clone(),
            o.dice,
        );
        *o = OverlayScene::default();
        (o.spark_mats, o.stripe_mats, o.ring_mat, o.cube, o.sphere, o.dice) = keep;
        o.name = name.clone();
        if have {
            build(&mut commands, live, &mut o, &mut meshes, &mut materials, &mut flow_mats);
        }
    }
    o.seen = live.time();
    let (Some(map), Some(sys)) = (live.map(), live.systems()) else {
        return;
    };
    let o = &mut *o;
    o.time += dt;
    o.fade = toward(o.fade, if flows.on { 1.0 } else { 0.0 }, dt * 5.0);
    if let Some(fr) = o.flow_root
        && let Ok(mut v) = vis.get_mut(fr)
    {
        let want = if o.fade > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
    }
    let now = sys.links();
    let nodes = sys.nodes();
    let node = |id: &str| nodes.iter().find(|n| n.id == id);
    if o.fade > 0.0 {
        for l in &mut o.links {
            let amt = if l.flow.key == "hold" {
                let n = node(l.from.as_str());
                let d = map.doors.iter().find(|d| d.id == l.to);
                match (n, d) {
                    (Some(n), Some(d)) if d.locked => clamp01(n.working),
                    _ => 0.0,
                }
            } else {
                l.link.and_then(|i| now.get(i)).map_or(0.0, |k| k.amount)
            };
            l.shown += (amt - l.shown) * (dt * 4.0).min(1.0);
            let live = if l.shown > 0.02 { 1.0 } else { 0.0 };
            l.phase += l.flow.speed * (0.25 + 0.75 * l.shown) * live * dt;
            l.live += (live - l.live) * (dt * 6.0).min(1.0);
            if let Some(mut m) = flow_mats.get_mut(&l.mat) {
                m.u.a.x = l.shown as f32;
                m.u.a.y = l.live as f32;
                m.u.a.z = (l.phase % 1000.0) as f32;
                m.u.b.z = o.fade as f32;
                m.u.c.x = if l.flow.key == "shield" {
                    1.0
                } else {
                    (0.22 + 0.78 * l.shown) as f32
                };
            }
        }
    }
    let cam = cams
        .iter()
        .filter(|(c, _)| c.is_active)
        .max_by_key(|(c, _)| c.order)
        .map_or(Vec3::new(0.0, 30.0, 30.0), |(_, t)| t.translation());
    let patch_time = if sys.data.patch_time > 0.0 {
        sys.data.patch_time
    } else {
        30.0
    };
    for k in 0..o.marks.len() {
        let Some(n) = node(o.marks[k].id.as_str()) else {
            continue;
        };
        mark(
            &mut commands,
            o,
            k,
            n,
            dt,
            flows.on,
            patch_time,
            &mut meshes,
            &mut dome_mats,
            cam,
        );
    }
    for k in 0..o.marks.len() {
        let Some(n) = node(o.marks[k].id.as_str()) else {
            continue;
        };
        if let Some(b) = o.marks[k].band
            && let Ok(mut v) = vis.get_mut(b)
        {
            *v = if n.patch > 0.0 {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        if let Some(d) = &o.marks[k].dome {
            let (c, gone) = (n.shield_charge, o.marks[k].gone);
            if let Ok((_, mut v, _)) = items.get_mut(d.ring) {
                // down: a dim dashed ring on the floor, where the lattice was
                *v = if c <= 0.001 && (gone == 0.0 || gone >= 1.0) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
    step_sparks(o, dt as f32, &mut items);
}

/// One node's markers (overlay.js mark).
#[allow(clippy::too_many_arguments)]
fn mark(
    commands: &mut Commands,
    o: &mut OverlayScene,
    k: usize,
    n: &Node,
    dt: f64,
    on: bool,
    patch_time: f64,
    meshes: &mut Assets<Mesh>,
    dome_mats: &mut Assets<DomeMaterial>,
    cam: Vec3,
) {
    let s = o.marks[k].s;
    // hits: sparks when its health drops
    if n.health < o.marks[k].health - 1e-4 {
        burst(o, &s, 10, None, None);
    }
    o.marks[k].health = n.health;
    // broken: a few sparks every so often
    if n.broken {
        o.marks[k].next -= dt;
        if o.marks[k].next <= 0.0 {
            o.marks[k].next = 0.25 + o.random() as f64 * 0.8;
            let count = 4 + (o.random() * 5.0) as usize;
            burst(o, &s, count, None, None);
        }
    }
    // the status card
    let trouble = n.health < 0.999 || n.broken || n.patch > 0.0 || n.power.is_some_and(|p| p < 0.5) || n.on == 0.0;
    let st = Status {
        full: on,
        sealed: n.sealed,
        health: n.health,
        broken: n.broken,
        power: n.power,
        patch: if n.patch > 0.0 { n.patch / patch_time } else { 0.0 },
        charge: (n.kind == "shield").then_some(n.charge),
        heat: n.heat,
    };
    o.marks[k].status = (st.sealed || on || trouble).then_some(st);
    // a patch: a striped clamp round the machine's middle
    if n.patch > 0.0 && o.marks[k].band.is_none() {
        let band = clamp_band(commands, o, &s);
        o.marks[k].band = Some(band);
    }
    // the shield over a covered machine
    if n.shield.is_some() {
        dome(commands, o, k, n, dt, meshes, dome_mats, cam);
    }
}

/// The lattice: built on first use, its strength the charge, a flicker on a hit, a collapse when it goes down.
#[allow(clippy::too_many_arguments)]
fn dome(
    commands: &mut Commands,
    o: &mut OverlayScene,
    k: usize,
    n: &Node,
    dt: f64,
    meshes: &mut Assets<Mesh>,
    dome_mats: &mut Assets<DomeMaterial>,
    cam: Vec3,
) {
    let s = o.marks[k].s;
    let c = n.shield_charge;
    if o.marks[k].dome.is_none() {
        let centre = Vec3::new(
            ((s.x0 + s.x1) / 2.0) as f32,
            (s.h * 0.4) as f32,
            ((s.z0 + s.z1) / 2.0) as f32,
        );
        let col = hex(SHIELD_COLOR);
        let mat = dome_mats.add(DomeMaterial {
            u: DomeU {
                color: Vec4::new(col[0], col[1], col[2], 1.0),
                centre: centre.extend(c as f32),
                d: Vec4::new(0.0, 0.0, 0.0, 1.0),
                cam: cam.extend(1.0),
            },
        });
        let size = Vec3::new(
            ((s.x1 - s.x0) / 2.0 + 0.55) as f32,
            (s.h * 0.75 + 0.35) as f32,
            ((s.z1 - s.z0) / 2.0 + 0.55) as f32,
        );
        let sphere = o
            .sphere
            .get_or_insert_with(|| meshes.add(Sphere::new(1.0).mesh().uv(40, 24)))
            .clone();
        let entity = commands
            .spawn((
                Mesh3d(sphere),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(centre).with_scale(size),
                NotShadowCaster,
            ))
            .id();
        let ring = commands
            .spawn((
                Mesh3d(meshes.add(ring_mesh(size.x.max(size.z) as f64))),
                MeshMaterial3d(o.ring_mat.clone().unwrap_or_default()),
                Transform::from_xyz(centre.x, 0.035, centre.z),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .id();
        if let Some(root) = o.root {
            commands.entity(root).add_children(&[entity, ring]);
        }
        o.marks[k].dome = Some(DomeSt {
            entity,
            mat,
            size,
            centre,
            ring,
        });
    }
    let size = o.marks[k].dome.as_ref().unwrap().size;
    if c < o.marks[k].charge - 0.003 {
        o.marks[k].hit = 1.0;
        if o.random() < 0.7 {
            burst(o, &s, 3, Some(3), Some(size));
        }
    }
    // it went down: the lattice breaks away and shrinks
    if o.marks[k].was_up && c <= 0.001 {
        o.marks[k].gone = 0.001;
        o.marks[k].hit = 1.0;
        burst(o, &s, 14, Some(3), Some(size));
    }
    let m = &mut o.marks[k];
    if c > 0.02 {
        m.gone = 0.0;
    }
    m.was_up = c > 0.001;
    m.charge = c;
    m.hit *= (-dt * 5.0).exp();
    if m.gone > 0.0 {
        m.gone = (m.gone + dt * 2.2).min(1.0);
    }
    let shrink = if m.gone > 0.0 { 1.0 - 0.12 * m.gone } else { 1.0 };
    let d = m.dome.as_ref().unwrap();
    let shown = c > 0.001 || (m.gone > 0.0 && m.gone < 1.0);
    if let Some(mut mat) = dome_mats.get_mut(&d.mat) {
        mat.u.centre.w = if m.gone > 0.0 {
            c.max(0.3 * (1.0 - m.gone)) as f32
        } else {
            c as f32
        };
        mat.u.d = Vec4::new(m.hit as f32, m.gone as f32, o.time as f32, 1.0);
        mat.u.cam = cam.extend(1.0);
    }
    commands.entity(d.entity).insert((
        Transform::from_translation(d.centre).with_scale(d.size * shrink as f32),
        if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
    ));
}

/// The stopgap: hazard-striped blocks clamped round the machine at waist height.
fn clamp_band(commands: &mut Commands, o: &mut OverlayScene, s: &Spot) -> Entity {
    let g = commands
        .spawn((Transform::IDENTITY, Visibility::Inherited, Name::new("clamp")))
        .id();
    let (ov, y, hh, t, seg) = (0.07, (s.h * 0.5).min(1.3), 0.28, 0.08, 0.3);
    let cube = o.cube.clone().unwrap_or_default();
    let mut side = |x0: f64, z0: f64, x1: f64, z1: f64| {
        let l = (x1 - x0).hypot(z1 - z0);
        let n = ((l / seg).round() as usize).max(1);
        let along_x = (x1 - x0).abs() > (z1 - z0).abs();
        for k in 0..n {
            let tt = (k as f64 + 0.5) / n as f64;
            let e = commands
                .spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(o.stripe_mats[k % 2].clone()),
                    Transform::from_xyz((x0 + (x1 - x0) * tt) as f32, y as f32, (z0 + (z1 - z0) * tt) as f32)
                        .with_scale(Vec3::new(
                            if along_x { l / n as f64 } else { t } as f32,
                            hh as f32,
                            if along_x { t } else { l / n as f64 } as f32,
                        )),
                ))
                .id();
            commands.entity(g).add_child(e);
        }
    };
    side(s.x0 - ov, s.z0 - ov, s.x1 + ov, s.z0 - ov);
    side(s.x0 - ov, s.z1 + ov, s.x1 + ov, s.z1 + ov);
    side(s.x0 - ov, s.z0 - ov, s.x0 - ov, s.z1 + ov);
    side(s.x1 + ov, s.z0 - ov, s.x1 + ov, s.z1 + ov);
    if let Some(root) = o.root {
        commands.entity(root).add_child(g);
    }
    g
}

/// Sparks from a spot: from its top (or from a lattice's surface when size is given). Ivory and pale yellow, never
/// heat. color: the material (3 is the shield's), None for a random spark colour.
fn burst(o: &mut OverlayScene, s: &Spot, count: usize, color: Option<usize>, size: Option<Vec3>) {
    let (cx, cz) = (((s.x0 + s.x1) / 2.0) as f32, ((s.z0 + s.z1) / 2.0) as f32);
    let h = s.h as f32;
    for _ in 0..count {
        if o.sparks.len() >= MAX_SPARKS {
            break;
        }
        let a = o.random() * std::f32::consts::TAU;
        let p = match size {
            Some(sz) => Vec3::new(
                cx + a.cos() * sz.x * 0.9,
                h * 0.4 + o.random() * sz.y * 0.6,
                cz + a.sin() * sz.z * 0.9,
            ),
            None => Vec3::new(
                s.x0 as f32 + o.random() * (s.x1 - s.x0) as f32,
                h * (0.55 + o.random() * 0.45),
                s.z0 as f32 + o.random() * (s.z1 - s.z0) as f32,
            ),
        };
        let v = Vec3::new(a.cos() * 2.2, 2.5 + o.random() * 3.0, a.sin() * 2.2) * (0.4 + o.random() * 0.8);
        let life = 0.35 + o.random() * 0.45;
        let color = color.unwrap_or_else(|| ((o.random() * 3.0) as usize).min(2));
        o.sparks.push(Spark {
            p,
            v,
            life,
            max: life,
            color,
        });
    }
}

fn step_sparks(
    o: &mut OverlayScene,
    dt: f32,
    items: &mut Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    o.sparks.retain_mut(|k| {
        k.life -= dt;
        k.life > 0.0
    });
    for (i, k) in o.sparks.iter_mut().enumerate() {
        k.v.y -= 9.8 * dt;
        k.p += k.v * dt;
        if k.p.y < 0.02 {
            k.p.y = 0.02;
            k.v.y *= -0.3;
            k.v.x *= 0.6;
            k.v.z *= 0.6;
        }
        let sp = k.v.length();
        let f = k.life / k.max;
        let dir = if sp > 0.0 { k.v / sp } else { Vec3::Z };
        let q = Quat::from_rotation_arc(Vec3::Z, dir);
        let sc = Vec3::new(0.06 * f + 0.015, 0.06 * f + 0.015, 0.07 + sp * 0.045);
        if let Some(&e) = o.pool.get(i)
            && let Ok((mut t, mut v, mut m)) = items.get_mut(e)
        {
            *t = Transform::from_translation(k.p).with_rotation(q).with_scale(sc);
            *v = Visibility::Inherited;
            if m.0 != o.spark_mats[k.color] {
                m.0 = o.spark_mats[k.color].clone();
            }
        }
    }
    for &e in o.pool.iter().skip(o.sparks.len()) {
        if let Ok((_, mut v, _)) = items.get_mut(e)
            && *v != Visibility::Hidden
        {
            *v = Visibility::Hidden;
        }
    }
}

// ---------------------------------------------------------------- the cards over machines

/// An sRGB colour with alpha, as the JS canvas wrote it.
fn rgba(r: u8, g: u8, b: u8, a: f32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(r, g, b, (a * 255.0).round() as u8)
}
fn web(h: &str) -> egui::Color32 {
    let n = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap_or(0);
    egui::Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

/// Paints one card (overlay.js paint) in the JS canvas's own units (256 by 64), placed by `at`.
pub fn paint_card(p: &egui::Painter, at: impl Fn(f32, f32) -> egui::Pos2, k: f32, st: &Status) {
    let rr = |x: f32, y: f32, w: f32, h: f32, r: f32, c: egui::Color32| {
        let rect = egui::Rect::from_min_max(at(x, y), at(x + w, y + h));
        p.rect_filled(rect, egui::CornerRadius::same((r * k).round().min(255.0) as u8), c);
    };
    let dark = rgba(18, 22, 24, 0.78);
    if st.sealed && !st.full {
        // only the lock, on a dark disc
        p.circle_filled(at(128.0, 32.0), 28.0 * k, dark);
        lock(p, &at, k, 128.0, 34.0, 1.0);
        return;
    }
    rr(2.0, 2.0, 252.0, 60.0, 10.0, dark);
    // left: the lock for a sealed machine, else the power pip (lit, or hollow and struck through)
    if st.sealed {
        lock(p, &at, k, 28.0, 33.0, 0.75);
    } else if let Some(pw) = st.power {
        if pw >= 0.5 {
            p.circle_filled(at(28.0, 24.0), 11.0 * k, web(FLOWS[0].color));
        } else {
            let s = egui::Stroke::new(3.0 * k, web("#7d8584"));
            p.circle_stroke(at(28.0, 24.0), 11.0 * k, s);
            p.line_segment([at(20.0, 32.0), at(36.0, 16.0)], s);
        }
    }
    let (x0, x1, gap, n) = (52.0, 244.0, 5.0, 5);
    let sw = (x1 - x0 - gap * (n as f32 - 1.0)) / n as f32;
    if st.sealed {
        // a sealed reactor has no health to lose; its bar is its heat (real heat: red with a white core)
        rr(x0, 14.0, x1 - x0, 20.0, 4.0, rgba(236, 228, 204, 0.12));
        let w = (x1 - x0) * clamp01(st.heat) as f32;
        if w > 1.0 {
            rr(x0, 14.0, w, 20.0, 4.0, web("#ff2a1a"));
            rr(x0 + 2.0, 22.0, (w - 4.0).max(0.0), 4.0, 0.0, web("#fffaf2"));
        }
    } else {
        for i in 0..n {
            let x = x0 + i as f32 * (sw + gap);
            let f = clamp01(st.health * n as f64 - i as f64) as f32;
            rr(x, 12.0, sw, 22.0, 3.0, rgba(236, 228, 204, 0.13));
            if f > 0.0 && !st.broken {
                rr(x, 12.0, sw * f, 22.0, 3.0, web(IVORY));
            }
        }
    }
    if st.broken {
        // broken: an amber cross over the empty bar
        let s = egui::Stroke::new(4.0 * k, web("#e0a33a"));
        p.line_segment([at(x0 + 60.0, 8.0), at(x1 - 60.0, 38.0)], s);
        p.line_segment([at(x0 + 60.0, 38.0), at(x1 - 60.0, 8.0)], s);
    }
    // second row: a patch's time left (hazard stripes), or a shield's charge
    if st.patch > 0.0 {
        let w = (x1 - x0) * clamp01(st.patch) as f32;
        let clip = p.with_clip_rect(egui::Rect::from_min_max(at(x0, 42.0), at(x0 + w, 52.0)));
        let mut x = x0 - 12.0;
        while x < x0 + w + 12.0 {
            let c = if ((x - x0) as i64).rem_euclid(24) == 0 {
                web("#d9b13b")
            } else {
                web("#2b2e2d")
            };
            clip.add(egui::Shape::convex_polygon(
                vec![at(x, 52.0), at(x + 12.0, 42.0), at(x + 24.0, 42.0), at(x + 12.0, 52.0)],
                c,
                egui::Stroke::NONE,
            ));
            x += 12.0;
        }
    } else if let Some(ch) = st.charge {
        rr(x0, 43.0, x1 - x0, 8.0, 3.0, rgba(241, 217, 164, 0.15));
        if ch > 0.01 {
            rr(x0, 43.0, (x1 - x0) * ch as f32, 8.0, 3.0, web(SHIELD_COLOR));
        }
    }
}

/// A padlock: ivory body and shackle.
fn lock(p: &egui::Painter, at: &impl Fn(f32, f32) -> egui::Pos2, k: f32, x: f32, y: f32, s: f32) {
    let ivory = web(IVORY);
    let l = |u: f32, v: f32| at(x + u * s, y + v * s);
    let stroke = egui::Stroke::new(5.0 * s * k, ivory);
    // the shackle: the upper half of a circle, and its two legs down into the body
    let mut pts = vec![l(-9.0, 2.0)];
    for i in 0..=12 {
        let a = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
        pts.push(l(a.cos() * 9.0, -6.0 + a.sin() * 9.0));
    }
    pts.push(l(9.0, 2.0));
    p.add(egui::Shape::line(pts, stroke));
    p.rect_filled(egui::Rect::from_min_max(l(-14.0, 0.0), l(14.0, 20.0)), 0, ivory);
    p.rect_filled(egui::Rect::from_min_max(l(-2.0, 6.0), l(2.0, 14.0)), 0, web("#20262a"));
}

/// The cards, painted over the world where each machine's sprite stood (2 m wide, 0.7 m over its top).
fn cards(
    mut contexts: EguiContexts,
    o: Res<OverlayScene>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
) -> Result {
    if o.marks.iter().all(|m| m.status.is_none()) {
        return Ok(());
    }
    let Some((cam, ct)) = cams.iter().filter(|(c, _)| c.is_active).max_by_key(|(c, _)| c.order) else {
        return Ok(());
    };
    let ctx = contexts.ctx_mut()?;
    // the camera gives pixels, egui paints in points: at a zoomed interface (4K) the two differ
    let ppp = ctx.pixels_per_point();
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("cards")));
    let right = ct.right().as_vec3();
    for m in &o.marks {
        let Some(st) = &m.status else { continue };
        let w = Vec3::new(m.s.x as f32, (m.s.h + 0.7) as f32, m.s.z as f32);
        let (Ok(c), Ok(r)) = (cam.world_to_viewport(ct, w), cam.world_to_viewport(ct, w + right)) else {
            continue;
        };
        let (c, r) = (c / ppp, r / ppp);
        let ppm = (r - c).length();
        // a lone lock is drawn small and square
        let k = if st.sealed && !st.full {
            ppm * 0.75 / 64.0
        } else {
            ppm * 2.0 / 256.0
        };
        let at = |x: f32, y: f32| egui::pos2(c.x + (x - 128.0) * k, c.y + (y - 32.0) * k);
        paint_card(&painter, at, k, st);
    }
    Ok(())
}
