//! How the ablation laser's pulses look (design doc: "The ablation laser"; art: concepts/out/weapons/07-laser-b.png).
//! The cannon itself, its diode cells, fins and lens, is drawn with the other weapons (arms.rs). Here: what it does.
//!
//! - A pulse: a thin line of white light with a faint violet sheath from the lens to where it landed, there for a
//!   blink (a loaded one thicker and a little longer).
//! - Through: a pulse that kills goes on through the body. The line is thicker and stays longer, and out of the back
//!   a second jet bursts along the line of fire, with sparks flung ahead and a hard ring.
//! - The jet: where it landed, a cone of glowing vapour blasts off the surface, back the way the light came (the
//!   surface's normal), hot white at its root fading as it spreads; with it hot sparks thrown down the cone, a small
//!   bright ring burned into the plate, and a puff of vapour hanging after.
//! - Launched off the floor: a ring of blast at the feet and dust.
//! - The heat: shut off, the fins vent (sparks and a puff of steam); a dry click throws a few red sparks.
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::super::plasma::{Fx, Gain, lit};
use super::super::view::forms::{self, along_z, cylinder};
use super::super::view::{Bits, Cam, Dice, EventExt, Seen, ViewSet};

/// The light (sRGB): a white core, a violet sheath (the diodes' colour); the vapour hot white going amber.
const CORE: u32 = 0xffffff;
const SHEATH: u32 = 0xb8a8ff;
const VAPOUR: u32 = 0xfff0dc;
const EMBER: u32 = 0xffa860;
const HOT: u32 = 0xff3a1a;
/// How long a pulse's line shows (s), and a jet.
const BLINK: f32 = 0.07;
const JET: f32 = 0.32;
/// How many lines and jets can be showing at once.
const POOL: usize = 8;

pub struct AblatePlugin;

impl Plugin for AblatePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shots>()
            .add_systems(Startup, setup)
            .add_systems(Update, react.in_set(ViewSet::React))
            .add_systems(Update, draw.in_set(ViewSet::Draw));
    }
}

/// One pulse's line: its core and sheath entities, from a to b, its power, and its age (None: not showing).
struct Line {
    e: Entity,
    core: Entity,
    sheath: Entity,
    a: Vec3,
    b: Vec3,
    power: f32,
    /// robots it went through
    through: f32,
    age: Option<f32>,
}
/// One jet: the cone's entity and its material (its own, so it can fade), where and which way, how strong, its age.
struct Jet {
    e: Entity,
    mat: Handle<StandardMaterial>,
    inner: Entity,
    inner_mat: Handle<StandardMaterial>,
    p: Vec3,
    n: Vec3,
    power: f32,
    age: Option<f32>,
}

#[derive(Resource, Default)]
struct Shots {
    lines: Vec<Line>,
    jets: Vec<Jet>,
    next_line: usize,
    next_jet: usize,
}

fn additive(mats: &mut Assets<StandardMaterial>, hex: u32, k: f32, alpha: f32) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial {
        base_color: lit(hex, k).with_alpha(alpha),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        ..default()
    })
}

fn setup(
    mut commands: Commands,
    gain: Res<Gain>,
    mut shots: ResMut<Shots>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let g = gain.0;
    // a unit rod along z, centred; and a cone along z from its narrow root at 0 to its wide mouth at 1
    let rod = meshes.add(along_z(cylinder(1.0, 1.0, 1.0, 8)));
    let cone = meshes.add(along_z(cylinder(1.0, 0.08, 1.0, 14)).translated_by(Vec3::Z * 0.5));
    let core_m = additive(&mut mats, CORE, 9.0 * g, 1.0);
    let sheath_m = additive(&mut mats, SHEATH, 2.2 * g, 0.35);
    for _ in 0..POOL {
        let (mut core, mut sheath) = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
        let e = commands
            .spawn((Transform::IDENTITY, Visibility::Hidden, NoFrustumCulling, Name::new("pulse")))
            .with_children(|b| {
                core = b
                    .spawn((Mesh3d(rod.clone()), MeshMaterial3d(core_m.clone()), Transform::IDENTITY, NotShadowCaster, NoFrustumCulling))
                    .id();
                sheath = b
                    .spawn((Mesh3d(rod.clone()), MeshMaterial3d(sheath_m.clone()), Transform::IDENTITY, NotShadowCaster, NoFrustumCulling))
                    .id();
            })
            .id();
        shots.lines.push(Line { e, core, sheath, a: Vec3::ZERO, b: Vec3::ZERO, power: 1.0, through: 0.0, age: None });
    }
    for _ in 0..POOL {
        let mat = additive(&mut mats, VAPOUR, 2.0 * g, 0.5);
        let inner_mat = additive(&mut mats, CORE, 5.0 * g, 0.8);
        let mut inner = Entity::PLACEHOLDER;
        let e = commands
            .spawn((Mesh3d(cone.clone()), MeshMaterial3d(mat.clone()), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster, NoFrustumCulling, Name::new("jet")))
            .with_children(|b| {
                inner = b
                    .spawn((Mesh3d(cone.clone()), MeshMaterial3d(inner_mat.clone()), Transform::from_scale(Vec3::new(0.45, 0.45, 0.6)), NotShadowCaster, NoFrustumCulling))
                    .id();
            })
            .id();
        shots.jets.push(Jet { e, mat, inner, inner_mat, p: Vec3::ZERO, n: Vec3::Y, power: 1.0, age: None });
    }
}

/// The laser's events.
fn react(
    seen: Res<Seen>,
    mut shots: ResMut<Shots>,
    mut fx: ResMut<Fx>,
    mut bits: ResMut<Bits>,
    mut cam: ResMut<Cam>,
    mut dice: ResMut<Dice>,
) {
    let dice = &mut *dice;
    if seen.reset {
        for l in &mut shots.lines {
            l.age = None;
        }
        for j in &mut shots.jets {
            j.age = None;
        }
    }
    for e in &seen.events {
        let p = e.p("p");
        let power = e.n("power").max(1.0);
        match e.kind {
            "pulse" => {
                let i = shots.next_line;
                shots.next_line = (i + 1) % POOL;
                let l = &mut shots.lines[i];
                (l.a, l.b, l.power, l.through, l.age) = (e.p("a"), e.p("b"), power, e.n("through"), Some(0.0));
                let d = (l.b - l.a).normalize_or(Vec3::Z);
                fx.ring(l.a, d, 0.16 + 0.08 * power, SHEATH);
                cam.shake = cam.shake.max(0.03 + 0.04 * power);
            }
            "ablate" => {
                let n = e.p("n").normalize_or(Vec3::Y);
                let i = shots.next_jet;
                shots.next_jet = (i + 1) % POOL;
                let j = &mut shots.jets[i];
                (j.p, j.n, j.power, j.age) = (p, n, power, Some(0.0));
                fx.ring(p, n, 0.18 + 0.06 * power, EMBER);
                fx.ring(p, n, 0.08 + 0.03 * power, CORE);
                // hot sparks down the cone of the jet
                let side = n.any_orthonormal_vector();
                let side2 = n.cross(side);
                for k in 0..(10.0 * power) as u32 {
                    let spread = dice.r(0.55);
                    let around = dice.r(0.55);
                    let dir = (n + side * spread + side2 * around).normalize();
                    let v = dir * (5.0 + dice.next() * 9.0) * power.sqrt();
                    fx.spark(p, v, Some(if k % 3 == 0 { CORE } else { EMBER }), dice);
                }
                fx.puff(p + n * 0.25 * power, 0.3 + 0.12 * power, 0.5, dice);
                cam.shake = cam.shake.max(0.05 + 0.04 * power);
            }
            // out the back of a robot it killed: a jet along the line of fire, sparks flung on ahead
            "punch" => {
                let d = e.p("d").normalize_or(Vec3::Z);
                let i = shots.next_jet;
                shots.next_jet = (i + 1) % POOL;
                let j = &mut shots.jets[i];
                (j.p, j.n, j.power, j.age) = (p, d, power * 1.5, Some(0.0));
                fx.ring(p, d, 0.35 + 0.1 * power, CORE);
                fx.ring(p, d, 0.7 + 0.15 * power, SHEATH);
                let side = d.any_orthonormal_vector();
                let side2 = d.cross(side);
                for k in 0..(22.0 * power.sqrt()) as u32 {
                    let dir = (d + side * dice.r(0.3) + side2 * dice.r(0.3)).normalize();
                    let v = dir * (10.0 + dice.next() * 16.0);
                    fx.spark(p, v, Some(if k % 2 == 0 { CORE } else { EMBER }), dice);
                }
                fx.puff(p + d * 0.4, 0.45, 0.6, dice);
                cam.shake = cam.shake.max(0.16);
            }
            "launch" => {
                let k = e.n("power");
                fx.ring(p.with_y(p.y + 0.05), Vec3::Y, 0.8 + 0.08 * k, VAPOUR);
                fx.ring(p.with_y(p.y + 0.05), Vec3::Y, 0.4 + 0.05 * k, EMBER);
                bits.dust(p, 10 + k as usize, 4.0 + 0.3 * k, dice);
                cam.shake = cam.shake.max(0.12 + 0.012 * k);
            }
            "overheat" => {
                for _ in 0..16 {
                    let v = Vec3::new(dice.r(2.0), 2.5 + dice.next() * 3.0, dice.r(2.0));
                    fx.spark(p, v, Some(HOT), dice);
                }
                fx.puff(p, 0.5, 1.2, dice);
                fx.ring(p, Vec3::Y, 0.35, HOT);
            }
            "cooled" => fx.puff(p, 0.25, 0.5, dice),
            "dud" => {
                for _ in 0..4 {
                    let v = Vec3::new(dice.r(1.5), 1.0 + dice.next() * 1.5, dice.r(1.5));
                    fx.spark(p, v, Some(HOT), dice);
                }
            }
            _ => {}
        }
    }
}

fn draw(
    seen: Res<Seen>,
    mut shots: ResMut<Shots>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    gain: Res<Gain>,
    mut q: Query<(&mut Transform, &mut Visibility)>,
) {
    let (dt, g) = (seen.dt as f32, gain.0);
    let show = |e: Entity, on: bool, q: &mut Query<(&mut Transform, &mut Visibility)>| {
        if let Ok((_, mut v)) = q.get_mut(e) {
            let want = if on { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
    };
    for l in &mut shots.lines {
        let Some(age) = l.age else {
            show(l.e, false, &mut q);
            continue;
        };
        let life = BLINK * (1.0 + 0.4 * (l.power - 1.0) + 1.2 * l.through.min(2.0));
        if age > life {
            l.age = None;
            show(l.e, false, &mut q);
            continue;
        }
        l.age = Some(age + dt);
        show(l.e, true, &mut q);
        let dir = l.b - l.a;
        let len = dir.length().max(0.01);
        // full at once, thinning to nothing as it goes
        let k = 1.0 - age / life;
        let r = (0.022 + 0.014 * (l.power - 1.0)) * (1.0 + 0.6 * l.through.min(2.0)) * (0.3 + 0.7 * k);
        if let Ok((mut t, _)) = q.get_mut(l.e) {
            t.translation = l.a + dir * 0.5;
            t.rotation = forms::face(dir);
        }
        if let Ok((mut t, _)) = q.get_mut(l.core) {
            t.scale = Vec3::new(r, r, len);
        }
        if let Ok((mut t, _)) = q.get_mut(l.sheath) {
            t.scale = Vec3::new(r * 3.2, r * 3.2, len);
        }
    }
    for j in &mut shots.jets {
        let Some(age) = j.age else {
            show(j.e, false, &mut q);
            continue;
        };
        let life = JET * (1.0 + 0.3 * (j.power - 1.0));
        if age > life {
            j.age = None;
            show(j.e, false, &mut q);
            continue;
        }
        j.age = Some(age + dt);
        show(j.e, true, &mut q);
        let u = age / life;
        // it blasts out fast, then hangs and spreads as it fades
        let grow = 1.0 - (1.0 - u).powi(3);
        let reach = (0.35 + 1.1 * grow) * j.power.powf(0.6);
        let wide = (0.12 + 0.3 * grow) * j.power.powf(0.5);
        if let Ok((mut t, _)) = q.get_mut(j.e) {
            t.translation = j.p;
            t.rotation = forms::face(j.n);
            t.scale = Vec3::new(wide, wide, reach);
        }
        let fade = (1.0 - u).powf(1.5);
        if let Some(mut m) = mats.get_mut(&j.mat) {
            m.base_color = lit(VAPOUR, 2.0 * g).with_alpha(0.5 * fade);
        }
        if let Some(mut m) = mats.get_mut(&j.inner_mat) {
            m.base_color = lit(CORE, 5.0 * g).with_alpha(0.85 * (1.0 - u).powi(3));
        }
        let _ = j.inner;
    }
}
