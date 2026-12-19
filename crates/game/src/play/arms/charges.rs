//! How the lightning charges look (they replace the sticky mines). Art: concepts/out/weapons/04-charges.png.
//!
//! - The rack, held at the hip where the launcher was: a steel frame with a row of charges in it. A charge being
//!   printed grows into its slot and pulses; a thrown one leaves its slot empty.
//! - A charge: a grey sealed puck with a ring of guide-laser emitters round its rim that glows blue and blinks faster
//!   as the fuse runs out.
//! - Going off: thin straight guide lasers to each mark first, and a moment later a branching bolt of lightning along
//!   each one, flickering. Blue-white: lightning is the only blue apart from the shield's cyan, and it is paler.
//! - No air: only the guide lasers, and a few sparks.
//!
//! The lightning is one mesh rebuilt every frame (thin tubes along jagged lines) with a soft glow mesh around it.
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use sim::charges::CHARGE;

use super::super::plasma::{Fx, Gain, lit};
use super::super::view::forms::{self, aim_q, along_z, bar, cylinder};
use super::super::view::{Cam, Dice, EventExt, Seen, ViewSet};
use super::{Shop, c, part};

/// The lightning's colours (sRGB): a near-white core, a blue glow, and the guide lasers a little deeper.
const BOLT: u32 = 0xe4eeff;
const GLOW: u32 = 0x6c98ff;
const GUIDE: u32 = 0x8fb6ff;

/// How long a strike is seen (s), and when its lightning starts after the guide laser.
const LIFE: f32 = 0.34;
const LAG: f32 = 0.045;

pub struct ChargesPlugin;

impl Plugin for ChargesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Racks>()
            .init_resource::<Storm>()
            .add_systems(Startup, setup.after(super::setup))
            .add_systems(Update, react.in_set(ViewSet::React))
            .add_systems(Update, (draw, storm).in_set(ViewSet::Draw));
    }
}

/// One fighter's rack: the frame, and a charge in each slot with its own light.
struct Rack {
    root: Entity,
    slots: Vec<(Entity, Handle<StandardMaterial>)>,
    ring: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
struct Racks(Vec<Rack>);

/// One strike of lightning (or one guide laser that found nothing to follow it).
struct Zap {
    a: Vec3,
    b: Vec3,
    k: f32,
    t: f32,
    /// lightning follows the guide laser (false: no air, the laser alone)
    bolt: bool,
    /// the jagged line, re-drawn now and then so it flickers
    line: Vec<Vec3>,
    forks: Vec<Vec<Vec3>>,
    shape_t: f32,
}

/// The charges in the field, and the lightning in the air.
#[derive(Resource, Default)]
struct Storm {
    pucks: Vec<(Entity, Handle<StandardMaterial>)>,
    zaps: Vec<Zap>,
    core: Handle<Mesh>,
    glow: Handle<Mesh>,
    guide: Handle<Mesh>,
}

fn light(mats: &mut Assets<StandardMaterial>, k: f32) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial {
        base_color: lit(GLOW, 1.0),
        emissive: lit(GLOW, k).into(),
        ..default()
    })
}

/// A charge: a dark base, a grey sealed casing, a ring of guide-laser emitters round the rim, a cap. Along z (its
/// face). Returns its light.
fn puck(
    p: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    shop: &Shop,
    g: f32,
) -> Handle<StandardMaterial> {
    let lm = light(mats, 1.5 * g);
    part(p, meshes, shop, along_z(cylinder(0.105, 0.115, 0.03, 8)), c::INK2, Vec3::new(0.0, 0.0, 0.015));
    part(p, meshes, shop, along_z(cylinder(0.12, 0.12, 0.05, 8)), c::STEEL, Vec3::new(0.0, 0.0, 0.05));
    part(p, meshes, shop, along_z(cylinder(0.08, 0.1, 0.025, 8)), c::DARK, Vec3::new(0.0, 0.0, 0.085));
    for i in 0..6 {
        let a = i as f32 / 6.0 * std::f32::consts::TAU;
        p.spawn((
            Mesh3d(meshes.add(bar(0.035, 0.022, 0.03, 0.004))),
            MeshMaterial3d(lm.clone()),
            Transform::from_xyz(a.cos() * 0.118, a.sin() * 0.118, 0.05).with_rotation(Quat::from_rotation_z(a)),
        ));
    }
    p.spawn((
        Mesh3d(meshes.add(along_z(cylinder(0.025, 0.025, 0.012, 6)))),
        MeshMaterial3d(lm.clone()),
        Transform::from_xyz(0.0, 0.0, 0.1),
    ));
    lm
}

fn new_rack(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    shop: &Shop,
    g: f32,
) -> Rack {
    let ring = light(mats, 0.8 * g);
    let mut slots = Vec::new();
    let root = commands
        .spawn((Transform::IDENTITY, Visibility::Hidden, Name::new("charge rack")))
        .with_children(|r| {
            // the frame: two rails along the weapon, a spine under them, an end plate at each end
            for x in [-0.075f32, 0.075] {
                part(r, meshes, shop, bar(0.025, 0.06, 0.86, 0.006), c::STEEL, Vec3::new(x, 0.0, 0.13));
            }
            part(r, meshes, shop, bar(0.12, 0.03, 0.86, 0.006), c::INK2, Vec3::new(0.0, -0.11, 0.13));
            for z in [-0.3f32, 0.56] {
                part(r, meshes, shop, bar(0.18, 0.26, 0.04, 0.01), c::DARK, Vec3::new(0.0, 0.0, z));
            }
            // a light strip along the spine, lit while the rack prints
            r.spawn((
                Mesh3d(meshes.add(bar(0.03, 0.012, 0.6, 0.003))),
                MeshMaterial3d(ring.clone()),
                Transform::from_xyz(0.0, -0.09, 0.13),
            ));
            // the slots: charges standing on edge in a row, faces across the weapon
            for i in 0..CHARGE::RACK {
                let z = -0.2 + i as f32 * 0.2;
                let mut lm = Handle::default();
                let e = r
                    .spawn((
                        Transform::from_xyz(0.0, 0.0, z).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
                        Visibility::Inherited,
                    ))
                    .with_children(|p| {
                        lm = puck(p, meshes, mats, shop, g);
                    })
                    .id();
                slots.push((e, lm));
            }
        })
        .id();
    Rack { root, slots, ring }
}

fn setup(
    mut commands: Commands,
    gain: Res<Gain>,
    shop: Res<Shop>,
    mut storm: ResMut<Storm>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let g = gain.0;
    for _ in 0..16 {
        let mut lm = Handle::default();
        let e = commands
            .spawn((Transform::IDENTITY, Visibility::Hidden, Name::new("charge")))
            .with_children(|p| {
                lm = puck(p, &mut meshes, &mut mats, &shop, g);
            })
            .id();
        storm.pucks.push((e, lm));
    }
    let mut mesh = |hex: u32, k: f32, alpha: f32| {
        let h = meshes.add(forms::empty(false));
        let blend = alpha < 1.0;
        commands.spawn((
            Mesh3d(h.clone()),
            MeshMaterial3d(mats.add(StandardMaterial {
                base_color: lit(hex, k * g).with_alpha(alpha),
                unlit: true,
                alpha_mode: if blend { AlphaMode::Add } else { AlphaMode::Opaque },
                double_sided: true,
                cull_mode: None,
                ..default()
            })),
            Transform::IDENTITY,
            NotShadowCaster,
            NoFrustumCulling,
        ));
        h
    };
    storm.core = mesh(BOLT, 7.0, 1.0);
    storm.glow = mesh(GLOW, 1.6, 0.25);
    storm.guide = mesh(GUIDE, 2.2, 0.55);
}

/// A jagged line from a to b: kinks across the line, largest in the middle, none at the ends.
fn jag(a: Vec3, b: Vec3, rough: f32, dice: &mut Dice) -> Vec<Vec3> {
    let d = b - a;
    let len = d.length().max(0.01);
    let n = ((len / 0.22) as usize).clamp(5, 28);
    let side = d.any_orthonormal_vector();
    let up = d.normalize().cross(side);
    (0..=n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let w = (u * std::f32::consts::PI).sin() * rough * len.min(4.0) * 0.09;
            if i == 0 || i == n {
                a + d * u
            } else {
                a + d * u + side * dice.r(2.0) * w + up * dice.r(2.0) * w
            }
        })
        .collect()
}

/// A thin square tube along a line, for an unlit mesh.
fn tube(b: &mut forms::Build, pts: &[Vec3], r: f32) {
    for w in pts.windows(2) {
        let (p, q) = (w[0], w[1]);
        let d = (q - p).normalize_or(Vec3::Y);
        let s = d.any_orthonormal_vector();
        let t = d.cross(s);
        let ring = [s * r, t * r, -s * r, -t * r];
        let i0 = b.pos.len() as u32;
        for o in ring {
            b.vert(p + o, o, [0.0, 0.0]);
            b.vert(q + o, o, [1.0, 0.0]);
        }
        for k in 0..4u32 {
            let (a0, a1) = (i0 + k * 2, i0 + k * 2 + 1);
            let (b0, b1) = (i0 + ((k + 1) % 4) * 2, i0 + ((k + 1) % 4) * 2 + 1);
            b.idx.extend([a0, b0, a1, a1, b0, b1]);
        }
    }
}

/// The charges' events.
fn react(seen: Res<Seen>, mut fx: ResMut<Fx>, mut storm: ResMut<Storm>, mut cam: ResMut<Cam>, mut dice: ResMut<Dice>) {
    let dice = &mut *dice;
    let kick = |cam: &mut Cam, k: f32| cam.shake = cam.shake.max(k);
    for e in &seen.events {
        let p = e.p("p");
        match e.kind {
            "lob" => {
                fx.ring(p, e.p("d"), 0.3, GLOW);
                kick(&mut cam, 0.04);
            }
            "stick" => {
                let n = e.p("n");
                fx.ring(p, n, 0.28, GLOW);
                for _ in 0..3 {
                    let v = n * 2.0 + Vec3::new(dice.r(3.0), dice.r(3.0) + 1.0, dice.r(3.0));
                    fx.spark(p, v, Some(GLOW), dice);
                }
            }
            "trigger" => fx.ring(p, Vec3::Y, 0.5, GLOW),
            "dry" => fx.ring(p, Vec3::Y, 0.18, c::DARK),
            "vent" => {
                let air = e.flag("air").unwrap_or(true);
                fx.ring(p, Vec3::Y, 2.4, if air { 0xf2f6ff } else { 0x8a92a6 });
                fx.puff(p, 1.2, 0.5, dice);
            }
            "discharge" => {
                let n = e.p("n");
                fx.ring(p, n, 0.9, BOLT);
                fx.ring(p, n, 0.5, GLOW);
                for _ in 0..14 {
                    let v = Vec3::new(dice.r(2.0), dice.r(2.0) + 0.5, dice.r(2.0)).normalize_or(Vec3::Y)
                        * (4.0 + dice.next() * 7.0);
                    fx.spark(p, v, Some(if dice.next() < 0.5 { BOLT } else { GLOW }), dice);
                }
                let near = (1.0 - cam.focus.distance(p) / 14.0).max(0.0);
                kick(&mut cam, 0.12 + 0.18 * near);
            }
            "zap" => {
                let to = e.p("to");
                let k = e.num("k").unwrap_or(1.0) as f32;
                storm.zaps.push(Zap {
                    a: p,
                    b: to,
                    k,
                    t: 0.0,
                    bolt: true,
                    line: Vec::new(),
                    forks: Vec::new(),
                    shape_t: -1.0,
                });
                let what = e.text("what").unwrap_or("");
                let n = if what == "deck" { 7 } else { 4 + (k * 6.0) as usize };
                for _ in 0..n {
                    let v = (p - to).normalize_or(Vec3::Y) * 3.0
                        + Vec3::new(dice.r(7.0), dice.r(6.0) + 2.0, dice.r(7.0));
                    fx.spark(to, v, Some(if dice.next() < 0.4 { BOLT } else { GLOW }), dice);
                }
                if what != "deck" && what != "wall" {
                    fx.ring(to, (p - to).normalize_or(Vec3::Y), 0.35 * k + 0.15, BOLT);
                }
            }
            "fizzle" => {
                for to in e.pts("to") {
                    storm.zaps.push(Zap {
                        a: p,
                        b: to,
                        k: 0.5,
                        t: 0.0,
                        bolt: false,
                        line: Vec::new(),
                        forks: Vec::new(),
                        shape_t: -1.0,
                    });
                }
                for _ in 0..5 {
                    let v = Vec3::new(dice.r(3.0), dice.r(2.0) + 1.0, dice.r(3.0));
                    fx.spark(p, v, Some(GLOW), dice);
                }
            }
            "burnt" => {
                fx.puff(p, 0.45, 0.6, dice);
                for _ in 0..8 {
                    let v = Vec3::new(dice.r(4.0), dice.r(3.0) + 2.0, dice.r(4.0));
                    fx.spark(p, v, Some(BOLT), dice);
                }
            }
            _ => {}
        }
    }
}

/// Each fighter's rack, and the charges in the field.
#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    seen: Res<Seen>,
    shop: Res<Shop>,
    gain: Res<Gain>,
    storm: Res<Storm>,
    mut racks: ResMut<Racks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut tf: Query<(&mut Transform, &mut Visibility)>,
) {
    let g = gain.0;
    let now = seen.time as f32;
    while racks.0.len() < seen.crew.len() {
        let r = new_rack(&mut commands, &mut meshes, &mut mats, &shop, g);
        racks.0.push(r);
    }
    let show = |tf: &mut Query<(&mut Transform, &mut Visibility)>, e: Entity, on: bool| {
        if let Ok((_, mut v)) = tf.get_mut(e) {
            let want = if on { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
    };
    let glow = |mats: &mut Assets<StandardMaterial>, h: &Handle<StandardMaterial>, k: f32, white: bool| {
        if let Some(mut m) = mats.get_mut(h) {
            m.emissive = lit(if white { BOLT } else { GLOW }, k * g).into();
        }
    };
    for (i, r) in racks.0.iter().enumerate() {
        let Some(f) = seen.crew.get(i).filter(|f| f.arm == "mines") else {
            show(&mut tf, r.root, false);
            continue;
        };
        show(&mut tf, r.root, true);
        if let Ok((mut t, _)) = tf.get_mut(r.root) {
            t.translation = f.wp;
            t.rotation = aim_q(f.wq * Vec3::Z, Vec3::Y);
        }
        let (held, _) = seen.rack.get(i).copied().unwrap_or((CHARGE::RACK as f32, true));
        let whole = held.floor() as usize;
        let part = held.fract();
        for (s, (e, lm)) in r.slots.iter().enumerate() {
            // the slot nearest the muzzle empties first
            let slot = CHARGE::RACK - 1 - s;
            let full = slot < whole;
            let printing = slot == whole && held < CHARGE::RACK as f32;
            show(&mut tf, *e, full || printing);
            if let Ok((mut t, _)) = tf.get_mut(*e) {
                t.scale = Vec3::splat(if printing { 0.25 + 0.6 * part } else { 1.0 });
            }
            let k = if printing { 0.6 + 0.6 * (now * 9.0).sin().abs() } else { 1.2 };
            glow(&mut mats, lm, k, false);
        }
        let printing = held < CHARGE::RACK as f32;
        glow(&mut mats, &r.ring, if printing { 0.8 + 0.8 * (now * 6.0).sin().abs() } else { 0.25 }, false);
    }
    let mut list = seen.charges.iter();
    for (e, lm) in &storm.pucks {
        let Some(m) = list.next() else {
            show(&mut tf, *e, false);
            continue;
        };
        show(&mut tf, *e, true);
        let q = match m.n {
            Some(n) => forms::face(n),
            None => Quat::from_euler(EulerRot::XYZ, m.t * 9.0, m.t * 4.0, 0.0),
        };
        if let Ok((mut t, _)) = tf.get_mut(*e) {
            t.translation = m.p;
            t.rotation = q;
        }
        let left = m.fuse.max(0.0);
        let rate = 7.0 + (CHARGE::FUSE as f32 - left).max(0.0) * 30.0;
        let on = !m.stuck || (now * rate).sin() > 0.0;
        let white = on && m.stuck && left < 0.3;
        glow(&mut mats, lm, if on { 2.2 } else { 0.2 }, white);
    }
}

/// The lightning: guide lasers, then bolts along them, re-drawn as they flicker, and gone after LIFE.
fn storm(seen: Res<Seen>, mut storm: ResMut<Storm>, mut dice: ResMut<Dice>, mut meshes: ResMut<Assets<Mesh>>) {
    let dice = &mut *dice;
    let storm = &mut *storm;
    if seen.reset {
        storm.zaps.clear();
    }
    let dt = seen.dt;
    let (mut core, mut glow, mut guide) = (forms::Build::default(), forms::Build::default(), forms::Build::default());
    storm.zaps.retain_mut(|z| {
        z.t += dt;
        z.t < LIFE
    });
    for z in &mut storm.zaps {
        let fade = 1.0 - z.t / LIFE;
        // the guide laser: straight and steady, thinning as it fades
        tube(&mut guide, &[z.a, z.b], 0.006 + 0.006 * fade);
        if !z.bolt || z.t < LAG {
            continue;
        }
        // a new shape every few hundredths of a second
        if z.t - z.shape_t > 0.035 {
            z.shape_t = z.t;
            z.line = jag(z.a, z.b, 1.0, dice);
            z.forks.clear();
            for _ in 0..2 {
                let i = 1 + (dice.next() * (z.line.len() - 2) as f32) as usize;
                let from = z.line[i.min(z.line.len() - 2)];
                let along = (z.b - z.a).normalize_or(Vec3::Y);
                let out = (along + Vec3::new(dice.r(2.4), dice.r(2.0), dice.r(2.4))).normalize_or(Vec3::Y);
                let to = from + out * (0.3 + dice.next() * 0.6) * z.k.max(0.4);
                z.forks.push(jag(from, to, 1.4, dice));
            }
        }
        // it flickers: now and then a frame without it
        if dice.next() < 0.18 * (1.0 - fade) + 0.06 {
            continue;
        }
        let w = (0.01 + 0.01 * z.k) * (0.4 + 0.6 * fade);
        tube(&mut core, &z.line, w);
        tube(&mut glow, &z.line, w * 2.6);
        for f in &z.forks {
            tube(&mut core, f, w * 0.6);
            tube(&mut glow, f, w * 1.8);
        }
    }
    for (h, b) in [(&storm.core, core), (&storm.glow, glow), (&storm.guide, guide)] {
        if let Some(mut m) = meshes.get_mut(h) {
            *m = if b.idx.is_empty() { forms::empty(false) } else { b.mesh() };
        }
    }
}
