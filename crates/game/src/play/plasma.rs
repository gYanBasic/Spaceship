//! Plasma, shield light, sparks and flares (src/plasma.js). None of it is made of cubes: it is all shader and streaks
//! around solid things. The sword is a real blade, steel so hot it is near white; its flame is two painted sheets of
//! fire streaming against the motion, with a burning wake behind a fast swing, and it lights what is near it red. The
//! shield is a solid pane of laser light. Sparks are thin streaks, puffs flat painted flames, impacts throw a ring.
use bevy::asset::embedded_asset;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use std::collections::VecDeque;

use super::view::cam::GameCamera;
use super::view::forms::{self, Build};
use super::view::{Dice, Seen, ViewSet};
use crate::hall::look;
use crate::voxels::linear;

// ---------------------------------------------------------------- the materials

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct FireU {
    /// 0: the blade's flame, 1: its wake, 2: a puff, 3: a fireball, 4: the arc of a killing cut, 5: a jet's flame,
    /// 6: smoke
    pub kind: u32,
    pub k: f32,
    pub t: f32,
    pub heat: f32,
    pub pow: f32,
    pub seed: f32,
    pub gain: f32,
    pub _p: f32,
    /// a fireball's middle and size
    pub c: Vec4,
}

/// Flat painted fire (fire.wesl).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct FireMaterial {
    #[uniform(0)]
    pub u: FireU,
}

impl Material for FireMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://game/play/plasma/fire.wesl".into()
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
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct ShieldU {
    pub t: f32,
    pub up: f32,
    pub hit: f32,
    pub on: f32,
    pub load: f32,
    pub gain: f32,
    pub _a: f32,
    pub _b: f32,
}

/// The shield's pane of laser light (shield.wesl).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct ShieldMaterial {
    #[uniform(0)]
    pub u: ShieldU,
}

impl Material for ShieldMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://game/play/plasma/shield.wesl".into()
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
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// How much brighter self-lit things are drawn: in the places the picture is exposed for the hall's lighting, and
/// what is drawn unlit takes the lift by hand (as the hall's own lights do).
#[derive(Resource, Clone, Copy)]
pub struct Gain(pub f32);

impl Default for Gain {
    fn default() -> Self {
        Gain(1.0)
    }
}

/// A colour for something that lights itself: linear, times the gain.
pub fn lit(hex: u32, k: f32) -> Color {
    let c = linear(hex);
    Color::linear_rgb(c[0] * k, c[1] * k, c[2] * k)
}

/// The blade's power this frame (0 still, 1 at full speed), for the hum.
#[derive(Resource, Default)]
pub struct Power(pub f32);

// ---------------------------------------------------------------- sparks, puffs and rings

struct Spark {
    p: Vec3,
    v: Vec3,
    t: f32,
    life: f32,
    tint: Option<[f32; 3]>,
}

struct Puff {
    e: Entity,
    mat: Handle<FireMaterial>,
    t: f32,
    life: f32,
}

struct Ring {
    e: Entity,
    mat: Handle<StandardMaterial>,
    t: f32,
    size: f32,
    colour: [f32; 3],
}

/// The flares (the JS `Flares`): ask for them anywhere with `spark`, `puff` and `ring`; they are drawn in
/// `ViewSet::Draw`.
#[derive(Resource, Default)]
pub struct Fx {
    sparks: Vec<Spark>,
    want_puffs: Vec<(Vec3, f32, f32, f32)>,
    want_rings: Vec<(Vec3, Vec3, f32, u32)>,
    puffs: Vec<Puff>,
    rings: Vec<Ring>,
    spark_mesh: Option<Handle<Mesh>>,
    quad: Option<Handle<Mesh>>,
    ring_mesh: Option<Handle<Mesh>>,
}

const MAX_SPARKS: usize = 420;

impl Fx {
    /// A thin streak flying from p at v; hot colours unless tinted.
    pub fn spark(&mut self, p: Vec3, v: Vec3, tint: Option<u32>, dice: &mut Dice) {
        if self.sparks.len() < MAX_SPARKS {
            self.sparks.push(Spark {
                p,
                v,
                t: 0.0,
                life: 0.16 + dice.next() * 0.28,
                tint: tint.map(linear),
            });
        }
    }
    /// A flat painted flame at p, `size` across, gone after `life` seconds.
    pub fn puff(&mut self, p: Vec3, size: f32, life: f32, dice: &mut Dice) {
        if self.puffs.len() + self.want_puffs.len() > 26 {
            return;
        }
        self.want_puffs.push((p, size, life, dice.next() * 50.0));
    }
    /// A ring thrown out at p, facing n.
    pub fn ring(&mut self, p: Vec3, n: Vec3, size: f32, colour: u32) {
        self.want_rings.push((p, n, size, colour));
    }
}

// ---------------------------------------------------------------- each fighter's blade and shield

/// One fighter's sword and shield (the JS `Weapon` and `Shield`), by crew index.
struct Kit {
    sword: Entity,
    fire: Entity,
    fire_mat: Handle<FireMaterial>,
    wake: Entity,
    wake_mesh: Handle<Mesh>,
    wake_mat: Handle<FireMaterial>,
    lights: [Entity; 2],
    trail: VecDeque<(Vec3, Vec3, f64, f32)>,
    last: Option<Vec3>,
    /// where the fighter stood last frame: the blade's power is its speed against the body, so a run is no swing
    body: Option<Vec3>,
    /// seconds left of a weapon going onto or coming off the back mount (a climb): it moves fast, but is no swing
    docking: f32,
    flow: Vec3,
    power: f32,
    shield: Entity,
    shield_mat: Handle<ShieldMaterial>,
    hit: f32,
    on: f32,
    up: f32,
}

#[derive(Resource, Default)]
struct Kits(Vec<Kit>);

/// The meshes and materials every kit shares.
#[derive(Resource)]
struct Parts {
    blade: Handle<Mesh>,
    blade_mat: Handle<StandardMaterial>,
    grip: Handle<Mesh>,
    grip_mat: Handle<StandardMaterial>,
    guard: Handle<Mesh>,
    pommel: Handle<Mesh>,
    metal: Handle<StandardMaterial>,
    quad: Handle<Mesh>,
    pane: Handle<Mesh>,
    hub: Handle<Mesh>,
}

/// The blade's red light in the deep room and the great hall: how strong, against the arena's, and how far it reaches.
const PLACE_LAMP: f32 = 0.2;
const PLACE_REACH: f32 = 3.0;

pub struct PlasmaPlugin;

impl Plugin for PlasmaPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "plasma/fire.wesl");
        embedded_asset!(app, "plasma/shield.wesl");
        let place = app
            .world()
            .get_resource::<super::Start>()
            .is_some_and(|s| super::view::place_of(&s.0.map).is_some());
        app.insert_resource(Gain(if place { look::LIFT } else { 1.0 }));
        app.add_plugins((
            MaterialPlugin::<FireMaterial>::default(),
            MaterialPlugin::<ShieldMaterial>::default(),
        ))
        .init_resource::<Fx>()
        .init_resource::<Kits>()
        .init_resource::<Power>()
        .add_systems(Startup, setup)
        .add_systems(Update, react.in_set(ViewSet::React))
        .add_systems(Update, (weapons, flares).in_set(ViewSet::Draw));
    }
}

fn setup(
    mut commands: Commands,
    mut fx: ResMut<Fx>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    // sparks: thin streaks, flat colour, seen from both sides
    let spark_mesh = meshes.add(forms::empty(true));
    commands.spawn((
        Mesh3d(spark_mesh.clone()),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        })),
        Transform::IDENTITY,
        NotShadowCaster,
        NoFrustumCulling,
        Name::new("sparks"),
    ));
    fx.spark_mesh = Some(spark_mesh);
    let quad = meshes.add(forms::quad());
    fx.quad = Some(quad.clone());
    fx.ring_mesh = Some(meshes.add(forms::ring(0.9, 1.0, 40)));
    commands.insert_resource(Parts {
        blade: meshes.add(blade()),
        blade_mat: mats.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.3,
            metallic: 0.5,
            emissive: LinearRgba::new(0.04, 0.003, 0.002, 0.0) * 6.0,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        grip: meshes
            .add(forms::along_z(forms::cylinder(0.03, 0.036, 0.42, 6)).translated_by(Vec3::new(0.0, 0.0, -0.78))),
        grip_mat: mats.add(StandardMaterial {
            base_color: Color::srgb_u8(0x20, 0x22, 0x2e),
            perceptual_roughness: 0.6,
            ..default()
        }),
        guard: meshes.add(
            forms::cylinder(0.045, 0.03, 0.34, 4)
                .rotated_by(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
                .translated_by(Vec3::new(0.0, 0.0, -0.53)),
        ),
        pommel: meshes.add(forms::octahedron(0.065).translated_by(Vec3::new(0.0, 0.0, -1.0))),
        metal: mats.add(StandardMaterial {
            base_color: Color::srgb_u8(0x8d, 0x94, 0xa0),
            perceptual_roughness: 0.35,
            metallic: 0.7,
            ..default()
        }),
        quad,
        pane: meshes.add(pane()),
        hub: meshes
            .add(forms::along_z(forms::cylinder(0.085, 0.085, 0.07, 6)).translated_by(Vec3::new(0.0, 0.0, -0.05))),
    });
}

/// A real blade: diamond section, long taper, steel so hot it is near white, the edges white.
fn blade() -> Mesh {
    let st: [[f32; 3]; 5] = [
        [-0.5, 0.115, 0.045],
        [-0.36, 0.095, 0.042],
        [0.3, 0.088, 0.036],
        [0.74, 0.075, 0.028],
        [0.99, 0.0, 0.0],
    ];
    let steel = linear(0xf4e2dd);
    let dark = linear(0xc0847c);
    let edge = [1.0f32, 1.0, 1.0];
    let ring = |[z, w, t]: [f32; 3]| {
        [
            (Vec3::new(w, 0.0, z), true),
            (Vec3::new(0.0, t, z), false),
            (Vec3::new(-w, 0.0, z), true),
            (Vec3::new(0.0, -t, z), false),
        ]
    };
    let mut b = Build::default();
    for i in 0..st.len() - 1 {
        let (ra, rb) = (ring(st[i]), ring(st[i + 1]));
        for k in 0..4 {
            let l = (k + 1) % 4;
            let c = if k < 2 { steel } else { dark };
            let tri = [ra[k], ra[l], rb[l], ra[k], rb[l], rb[k]];
            for t in tri.chunks(3) {
                let n = (t[1].0 - t[0].0).cross(t[2].0 - t[0].0).normalize_or_zero();
                for &(v, e) in t {
                    let i = b.vert(v, n, [0.0, 0.0]);
                    b.idx.push(i);
                    let k = if e { edge } else { c };
                    b.col.push([k[0], k[1], k[2], 1.0]);
                }
            }
        }
    }
    b.mesh()
}

/// The shield's pane: gently curved, uv from -1 to 1 across it.
fn pane() -> Mesh {
    let (w, h, nx, ny) = (0.46f32, 0.68f32, 10u32, 14u32);
    let mut b = Build::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let u = i as f32 / nx as f32 * 2.0 - 1.0;
            let v = j as f32 / ny as f32 * 2.0 - 1.0;
            b.vert(Vec3::new(u * w, v * h, -0.17 * u * u - 0.03 * v * v), Vec3::Z, [u, v]);
        }
    }
    for j in 0..ny {
        for i in 0..nx {
            let k = j * (nx + 1) + i;
            b.idx.extend([k, k + 1, k + nx + 2, k, k + nx + 2, k + nx + 1]);
        }
    }
    b.mesh()
}

fn new_kit(
    commands: &mut Commands,
    parts: &Parts,
    meshes: &mut Assets<Mesh>,
    fires: &mut Assets<FireMaterial>,
    shields: &mut Assets<ShieldMaterial>,
    gain: f32,
) -> Kit {
    let sword = commands
        .spawn((Transform::IDENTITY, Visibility::Hidden, Name::new("sword")))
        .with_children(|c| {
            c.spawn((Mesh3d(parts.blade.clone()), MeshMaterial3d(parts.blade_mat.clone())));
            c.spawn((Mesh3d(parts.grip.clone()), MeshMaterial3d(parts.grip_mat.clone())));
            c.spawn((Mesh3d(parts.guard.clone()), MeshMaterial3d(parts.metal.clone())));
            c.spawn((Mesh3d(parts.pommel.clone()), MeshMaterial3d(parts.metal.clone())));
        })
        .id();
    let fire_mat = fires.add(FireMaterial {
        u: FireU {
            kind: 0,
            heat: 1.0,
            gain,
            ..default()
        },
    });
    let fire = commands
        .spawn((
            Mesh3d(parts.quad.clone()),
            MeshMaterial3d(fire_mat.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
            NoFrustumCulling,
        ))
        .id();
    let wake_mesh = meshes.add(forms::empty(true));
    let wake_mat = fires.add(FireMaterial {
        u: FireU {
            kind: 1,
            gain,
            ..default()
        },
    });
    let wake = commands
        .spawn((
            Mesh3d(wake_mesh.clone()),
            MeshMaterial3d(wake_mat.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
            NoFrustumCulling,
        ))
        .id();
    // the blade lights what is near it, red (the JS bands of red light from the blade's line): two lights along it
    let lights = [0, 1].map(|_| {
        commands
            .spawn((
                PointLight {
                    color: Color::srgb(1.0, 0.18, 0.08),
                    intensity: 0.0,
                    range: 4.0,
                    radius: 0.15,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::IDENTITY,
            ))
            .id()
    });
    let shield_mat = shields.add(ShieldMaterial {
        u: ShieldU {
            hit: 9.0,
            on: 1.0,
            gain: 2.5 * gain,
            ..default()
        },
    });
    let shield = commands
        .spawn((
            Mesh3d(parts.pane.clone()),
            MeshMaterial3d(shield_mat.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
            NoFrustumCulling,
            Name::new("shield"),
        ))
        .with_children(|c| {
            c.spawn((Mesh3d(parts.hub.clone()), MeshMaterial3d(parts.metal.clone())));
        })
        .id();
    Kit {
        sword,
        fire,
        fire_mat,
        wake,
        wake_mesh,
        wake_mat,
        lights,
        trail: VecDeque::new(),
        last: None,
        body: None,
        docking: 0.0,
        flow: Vec3::Y,
        power: 0.0,
        shield,
        shield_mat,
        hit: 9.0,
        on: 1.0,
        up: 0.0,
    }
}

/// The shield ripples when it takes a blow (the JS `shield.ripple()`, called from the view's and the weapons'
/// reactions).
fn react(seen: Res<Seen>, mut kits: ResMut<Kits>) {
    for e in &seen.events {
        if matches!(e.kind, "block" | "bash" | "loaded" | "solid")
            && let Some(k) = kits.0.get_mut(e.who)
        {
            k.hit = 0.0;
        }
    }
    if seen.reset {
        for k in &mut kits.0 {
            k.trail.clear();
            k.last = None;
            k.body = None;
            k.power = 0.0;
        }
    }
}

const TN: usize = 40;

/// Each fighter's sword, flame, wake and shield.
#[allow(clippy::too_many_arguments)]
fn weapons(
    mut commands: Commands,
    seen: Res<Seen>,
    parts: Res<Parts>,
    gain: Res<Gain>,
    mut kits: ResMut<Kits>,
    mut power: ResMut<Power>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fires: ResMut<Assets<FireMaterial>>,
    mut shields: ResMut<Assets<ShieldMaterial>>,
    cam: Query<&Transform, With<GameCamera>>,
    mut tf: Query<(&mut Transform, &mut Visibility), Without<GameCamera>>,
    mut lights: Query<&mut PointLight>,
) {
    let eye_at = cam
        .single()
        .map(|t| t.translation)
        .unwrap_or(Vec3::new(0.0, 20.0, 20.0));
    let (dt, now) = (seen.dt, seen.time);
    let heat = seen.heat.max(0.08) as f32;
    let place = super::view::place_of(&seen.map).is_some();
    while kits.0.len() < seen.crew.len() {
        let k = new_kit(&mut commands, &parts, &mut meshes, &mut fires, &mut shields, gain.0);
        kits.0.push(k);
    }
    power.0 = 0.0;
    for (i, k) in kits.0.iter_mut().enumerate() {
        let Some(f) = seen.crew.get(i) else {
            for e in [k.sword, k.fire, k.wake, k.shield] {
                if let Ok((_, mut v)) = tf.get_mut(e) {
                    *v = Visibility::Hidden;
                }
            }
            continue;
        };
        // ---- the sword
        let has = f.arm == "sword";
        let show = |v: &mut Visibility, on: bool| *v = if on { Visibility::Inherited } else { Visibility::Hidden };
        if let Ok((mut t, mut v)) = tf.get_mut(k.sword) {
            t.translation = f.wp;
            t.rotation = f.wq;
            show(&mut v, has);
        }
        let [a, b] = f.blade;
        let dir = (b - a).normalize_or(Vec3::Z);
        let mid = a.lerp(b, 0.7);
        let lit_by = if i == seen.me { 1.0 } else { 0.0 };
        if !has {
            for e in [k.fire, k.wake] {
                if let Ok((_, mut v)) = tf.get_mut(e) {
                    *v = Visibility::Hidden;
                }
            }
            for l in k.lights {
                if let Ok(mut l) = lights.get_mut(l) {
                    l.intensity = 0.0;
                }
            }
            k.trail.clear();
            k.last = None;
            k.body = None;
            k.power = 0.0;
        } else {
            if dt > 0.0
                && let Some(last) = k.last
            {
                let v = (mid - last) / dt;
                let carried = k.body.map_or(Vec3::ZERO, |b| (f.pos - b) / dt);
                k.docking = if f.mode == "climb" {
                    0.45
                } else {
                    (k.docking - dt).max(0.0)
                };
                let sp = if k.docking > 0.0 { 0.0 } else { (v - carried).length() }; // docking is no swing
                k.power += ((sp / 13.0).min(1.0) - k.power) * (dt * 20.0).min(1.0);
                k.flow = k.flow.lerp(v * -0.16 + Vec3::Y, (dt * 16.0).min(1.0));
            }
            if dt > 0.0 {
                k.last = Some(mid);
                k.body = Some(f.pos);
            }
            let glow = 0.25 + 0.4 * heat.min(1.5) + k.power * 0.5;
            // the places are exposed brighter (the lift) and their floors are satin metal, which showed the full light
            // as a hard red patch under the blade: there it is a glow round the blade, not a lamp
            let (lamp, reach) = if place { (PLACE_LAMP, PLACE_REACH) } else { (1.0, 4.0) };
            for (n, l) in k.lights.iter().enumerate() {
                if let Ok((mut t, _)) = tf.get_mut(*l) {
                    t.translation = a.lerp(b, if n == 0 { 0.3 } else { 0.78 });
                }
                if let Ok(mut l) = lights.get_mut(*l) {
                    l.intensity = glow * 12000.0 * lit_by * lamp;
                    l.range = reach;
                }
            }
            if let Some(mut m) = fires.get_mut(&k.fire_mat) {
                m.u.t = now as f32;
                m.u.heat = heat.min(1.7);
                m.u.pow = k.power;
                m.u.gain = gain.0;
            }
            if let Some(mut m) = fires.get_mut(&k.wake_mat) {
                m.u.t = now as f32;
                m.u.gain = gain.0;
            }
            // the flame sheet holds the blade and leans the way the air drags it, kept turned to the camera
            let eye = (eye_at - mid).normalize_or(Vec3::Y);
            let mut side = k.flow - dir * k.flow.dot(dir);
            side -= eye * side.dot(eye) * 0.75;
            if side.length_squared() < 0.02 {
                side = dir.cross(eye);
            }
            side = (side - dir * side.dot(dir)).normalize_or(Vec3::X);
            let (l, w) = (1.62, 0.62);
            let c = a.lerp(b, 0.5) + side * w * 0.28 - eye * 0.1;
            if let Ok((mut t, mut v)) = tf.get_mut(k.fire) {
                t.translation = c;
                t.rotation = Quat::from_mat3(&Mat3::from_cols(dir, side, dir.cross(side))).normalize();
                t.scale = Vec3::new(l, w, 1.0);
                *v = Visibility::Inherited;
            }
            // the wake
            if dt > 0.0 {
                k.trail.push_front((a, b, now, k.power));
            }
            let life = 0.2;
            while k.trail.len() > TN || k.trail.back().is_some_and(|s| now - s.2 > life) {
                k.trail.pop_back();
            }
            let n = k.trail.len();
            if let Some(mut m) = meshes.get_mut(&k.wake_mesh) {
                if n < 2 {
                    *m = forms::empty(true);
                } else {
                    let mut pos = Vec::with_capacity(n * 2);
                    let mut uv = Vec::with_capacity(n * 2);
                    let mut col = Vec::with_capacity(n * 2);
                    for s in &k.trail {
                        let kk = ((now - s.2) / life) as f32;
                        let amt = ((s.3 - 0.35) * 2.2).clamp(0.0, 1.0) * (0.6 + 0.4 * heat.min(1.4));
                        let inner = s.0.lerp(s.1, 0.12);
                        pos.push(inner.to_array());
                        pos.push(s.1.to_array());
                        uv.push([kk, 0.0]);
                        uv.push([kk, 1.0]);
                        col.push([amt, 0.0, 0.0, 1.0]);
                        col.push([amt, 0.0, 0.0, 1.0]);
                    }
                    let mut idx = Vec::with_capacity((n - 1) * 6);
                    for i in 0..(n - 1) as u32 {
                        idx.extend([i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2]);
                    }
                    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
                    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n * 2]);
                    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
                    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
                    m.insert_indices(Indices::U32(idx));
                }
            }
            if let Ok((_, mut v)) = tf.get_mut(k.wake) {
                *v = Visibility::Inherited;
            }
        }
        if i == seen.me {
            power.0 = k.power;
        }
        // ---- the shield
        k.hit += dt;
        let want_on = if f.up && f.rise > 0.6 && f.arm == "sword" && f.mode != "climb" {
            1.0
        } else {
            0.0
        };
        k.on += (want_on - k.on) * (dt * 14.0).min(1.0);
        k.up += (if f.shield.up { 1.0 } else { 0.0 } - k.up) * (dt * 18.0).min(1.0);
        if let Ok((mut t, mut v)) = tf.get_mut(k.shield) {
            t.translation = f.shield.p;
            t.rotation = f.shield.q;
            show(&mut v, k.on > 0.05);
        }
        if let Some(mut m) = shields.get_mut(&k.shield_mat) {
            m.u.t = now as f32;
            m.u.up = k.up;
            m.u.hit = k.hit;
            m.u.on = k.on;
            m.u.load = if f.mode == "brace" { f.load as f32 } else { 0.0 };
            m.u.gain = 2.5 * gain.0;
        }
    }
}

/// Sparks, puffs and rings: new ones made, live ones moved, old ones gone.
#[allow(clippy::too_many_arguments)]
fn flares(
    mut commands: Commands,
    seen: Res<Seen>,
    gain: Res<Gain>,
    mut fx: ResMut<Fx>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fires: ResMut<Assets<FireMaterial>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    cam: Query<&Transform, With<GameCamera>>,
    mut tf: Query<&mut Transform, (Without<GameCamera>, With<Flare>)>,
) {
    let fx = &mut *fx;
    let dt = seen.dt;
    let g = gain.0;
    let (eye_at, eye_q) = cam
        .single()
        .map(|t| (t.translation, t.rotation))
        .unwrap_or((Vec3::new(0.0, 20.0, 20.0), Quat::IDENTITY));
    if seen.reset {
        fx.sparks.clear();
        for p in fx.puffs.drain(..) {
            commands.entity(p.e).despawn();
        }
        for r in fx.rings.drain(..) {
            commands.entity(r.e).despawn();
        }
    }
    // new puffs and rings
    for (p, size, life, seed) in std::mem::take(&mut fx.want_puffs) {
        let mat = fires.add(FireMaterial {
            u: FireU {
                kind: 2,
                seed,
                gain: g,
                ..default()
            },
        });
        let e = commands
            .spawn((
                Mesh3d(fx.quad.clone().unwrap_or_default()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(p)
                    .with_rotation(eye_q)
                    .with_scale(Vec3::splat(size * 2.0)),
                NotShadowCaster,
                NoFrustumCulling,
                Flare,
            ))
            .id();
        fx.puffs.push(Puff { e, mat, t: 0.0, life });
    }
    for (p, n, size, colour) in std::mem::take(&mut fx.want_rings) {
        let c = linear(colour);
        let mat = mats.add(StandardMaterial {
            base_color: Color::linear_rgba(c[0] * 1.6 * g, c[1] * 1.6 * g, c[2] * 1.6 * g, 0.95),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            ..default()
        });
        let e = commands
            .spawn((
                Mesh3d(fx.ring_mesh.clone().unwrap_or_default()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(p)
                    .with_rotation(forms::face(n))
                    .with_scale(Vec3::splat(size * 0.25)),
                NotShadowCaster,
                NoFrustumCulling,
                Flare,
            ))
            .id();
        fx.rings.push(Ring {
            e,
            mat,
            t: 0.0,
            size,
            colour: c,
        });
    }
    // sparks: each a thin triangle streaking back along its path, turned to the camera
    let hot = [
        linear(0xfffaf8).map(|v| v * 3.0 * g),
        linear(0xff2a1a).map(|v| v * 1.8 * g),
        linear(0xb80d08).map(|v| v * g),
    ];
    let mut pos = Vec::with_capacity(fx.sparks.len() * 3);
    let mut col = Vec::with_capacity(fx.sparks.len() * 3);
    fx.sparks.retain_mut(|s| {
        s.t += dt;
        if s.t > s.life {
            return false;
        }
        s.v.y -= 16.0 * dt;
        s.p += s.v * dt;
        if s.p.y < 0.02 && seen.map != "deep" && seen.map != "hall" {
            s.p.y = 0.02;
            s.v.y *= -0.4;
        }
        let u = s.t / s.life;
        let back = s.p - s.v * 0.035 * (1.0 - u * 0.5);
        let w = s.v.cross(eye_at - s.p).normalize_or_zero() * 0.022 * (1.0 - u);
        let c = s.tint.map(|t| t.map(|v| v * 1.6 * g)).unwrap_or(
            hot[if u < 0.3 {
                0
            } else if u < 0.65 {
                1
            } else {
                2
            }],
        );
        for p in [s.p + w, s.p - w, back] {
            pos.push(p.to_array());
            col.push([c[0], c[1], c[2], 1.0]);
        }
        true
    });
    if let Some(h) = &fx.spark_mesh
        && let Some(mut m) = meshes.get_mut(h)
    {
        if pos.is_empty() {
            *m = forms::empty(true);
        } else {
            let n = pos.len();
            m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
            m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n]);
            m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; n]);
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
            m.insert_indices(Indices::U32((0..n as u32).collect()));
        }
    }
    // puffs: grow and burn out, turned to the camera, drifting up
    fx.puffs.retain_mut(|x| {
        x.t += dt;
        let k = x.t / x.life;
        if k >= 1.0 {
            commands.entity(x.e).despawn();
            return false;
        }
        if let Some(mut m) = fires.get_mut(&x.mat) {
            m.u.k = k;
        }
        if let Ok(mut t) = tf.get_mut(x.e) {
            t.rotation = eye_q;
            t.translation.y += dt * 0.6;
        }
        true
    });
    // rings: thrown out fast, then fading
    fx.rings.retain_mut(|x| {
        x.t += dt;
        let k = x.t / 0.28;
        if k >= 1.0 {
            commands.entity(x.e).despawn();
            return false;
        }
        let s = x.size * (0.25 + 0.75 * k.sqrt());
        if let Ok(mut t) = tf.get_mut(x.e) {
            t.scale = Vec3::splat(s);
        }
        let op = if k < 0.6 { 0.95 } else { 0.95 * (1.0 - (k - 0.6) / 0.4) };
        if let Some(mut m) = mats.get_mut(&x.mat) {
            let c = x.colour;
            m.base_color = Color::linear_rgba(c[0] * 1.6 * g, c[1] * 1.6 * g, c[2] * 1.6 * g, op);
        }
        true
    });
}

/// Marks a puff or a ring.
#[derive(Component)]
pub struct Flare;

/// The puff's material for a blast's fireball or a cut's arc (play::arms makes them too).
pub fn fire_mat(kind: u32, seed: f32, gain: f32) -> FireMaterial {
    FireMaterial {
        u: FireU {
            kind,
            seed,
            gain,
            ..default()
        },
    }
}
