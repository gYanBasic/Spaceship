//! How the monofilament whip looks (design doc: "The monofilament whip"; art: concepts/out/weapons/05-whip-lash.png,
//! 06-whip-snag.png). The physics is sim::whip, run by the sim (whips.rs); this only draws what it sends.
//!
//! - The grip: a short dark handle in the hand, the reel's amber ring at its head where the line comes out.
//! - The line: a thin warm-white core with a soft glow, thinning towards the tip, and a short fading trail behind the
//!   tip while it flies (the crack is at the tip, so that is where the eye should go).
//! - Hits: a cut throws hot sparks and a bright ring where it went in; a scratch a few sparks; a wrap a ring round
//!   the line; sawing a steady trickle of sparks; a robot yanked off its feet a puff.
//!
//! The line and the trail are meshes rebuilt every frame (thin tubes along a smoothed line).
use std::collections::VecDeque;

use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::super::plasma::{Fx, Gain, lit};
use super::super::view::forms::{self, along_z, cylinder};
use super::super::view::{Cam, Dice, EventExt, Seen, ViewSet};
use super::{Shop, c, part};

/// The line's colours (sRGB): a warm white core, a warm glow; cuts are hot orange.
const CORE: u32 = 0xfff6ea;
const GLOW: u32 = 0xffe2c0;
const HOT: u32 = 0xff8a3a;
/// How long the tip's trail lasts (s).
const TRAIL: f32 = 0.11;

pub struct WhipPlugin;

impl Plugin for WhipPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lines>()
            .add_systems(Startup, setup.after(super::setup))
            .add_systems(Update, react.in_set(ViewSet::React))
            .add_systems(Update, draw.in_set(ViewSet::Draw));
    }
}

/// The meshes every line is drawn into, each crew member's grip, and the tips' recent places.
#[derive(Resource, Default)]
struct Lines {
    core: Handle<Mesh>,
    glow: Handle<Mesh>,
    trail: Handle<Mesh>,
    grips: Vec<Entity>,
    tips: Vec<VecDeque<(Vec3, f32)>>,
}

fn setup(
    mut commands: Commands,
    gain: Res<Gain>,
    mut lines: ResMut<Lines>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let g = gain.0;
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
    lines.core = mesh(CORE, 7.0, 1.0);
    lines.glow = mesh(GLOW, 1.2, 0.22);
    lines.trail = mesh(GLOW, 2.2, 0.45);
}

/// A grip: a dark handle along z, a steel collar, the reel's ring of light at its head.
fn grip(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, shop: &Shop, g: f32) -> Entity {
    let ring = mats.add(StandardMaterial {
        base_color: lit(0xffb060, 1.0),
        emissive: lit(0xffb060, 3.0 * g).into(),
        ..default()
    });
    commands
        .spawn((Transform::IDENTITY, Visibility::Hidden, Name::new("whip grip")))
        .with_children(|p| {
            part(p, meshes, shop, along_z(cylinder(0.022, 0.026, 0.2, 8)), c::INK2, Vec3::new(0.0, 0.0, -0.02));
            part(p, meshes, shop, along_z(cylinder(0.032, 0.032, 0.04, 8)), c::STEEL, Vec3::new(0.0, 0.0, 0.09));
            p.spawn((
                Mesh3d(meshes.add(along_z(cylinder(0.034, 0.034, 0.012, 8)))),
                MeshMaterial3d(ring),
                Transform::from_xyz(0.0, 0.0, 0.115),
            ));
        })
        .id()
}

/// The whip's events.
fn react(seen: Res<Seen>, mut fx: ResMut<Fx>, mut cam: ResMut<Cam>, mut dice: ResMut<Dice>) {
    let dice = &mut *dice;
    for e in &seen.events {
        let p = e.p("p");
        match e.kind {
            "crack" => {
                let n = e.p("n");
                fx.ring(p, n, 0.55, HOT);
                fx.ring(p, n, 0.3, CORE);
                for _ in 0..18 {
                    let v = n * 3.5
                        + Vec3::new(dice.r(5.0), dice.r(4.0) + 1.5, dice.r(5.0)).normalize_or(Vec3::Y)
                            * (2.0 + dice.next() * 5.0);
                    fx.spark(p, v, Some(if dice.next() < 0.3 { CORE } else { HOT }), dice);
                }
                fx.puff(p, 0.35, 0.25, dice);
                cam.shake = cam.shake.max(0.1);
            }
            // the tip through the sound barrier: a pale shock ring where it was fastest
            "snap" => {
                let d = Vec3::new(dice.r(1.0), 1.0, dice.r(1.0)).normalize();
                fx.ring(p, d, 0.4, CORE);
                fx.ring(p, -d, 0.22, GLOW);
                cam.shake = cam.shake.max(0.035);
            }
            "scratch" => {
                let n = e.p("n");
                for _ in 0..3 {
                    let v = n * 1.5 + Vec3::new(dice.r(2.0), dice.r(2.0) + 0.5, dice.r(2.0));
                    fx.spark(p, v, Some(HOT), dice);
                }
            }
            "wrap" => {
                fx.ring(p, e.p("n"), 0.3, GLOW);
                cam.shake = cam.shake.max(0.03);
            }
            "saw" => {
                let n = e.p("n");
                for _ in 0..2 {
                    let v = n * 2.0 + Vec3::new(dice.r(2.5), dice.r(2.0) + 0.6, dice.r(2.5));
                    fx.spark(p, v, Some(HOT), dice);
                }
            }
            "yank" => {
                fx.puff(p, 0.6, 0.35, dice);
                cam.shake = cam.shake.max(0.06);
            }
            "worn" => {
                fx.ring(p, Vec3::Y, 0.5, HOT);
                for _ in 0..12 {
                    let v = Vec3::new(dice.r(4.0), dice.r(3.0) + 1.5, dice.r(4.0));
                    fx.spark(p, v, Some(HOT), dice);
                }
            }
            _ => {}
        }
    }
}

/// The line: smoothed through its points (Catmull-Rom), several steps between each two.
fn smooth(p: &[Vec3]) -> Vec<Vec3> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mut out = Vec::with_capacity(p.len() * 3);
    for i in 0..p.len() - 1 {
        let (a, b, c, d) = (p[i.saturating_sub(1)], p[i], p[i + 1], p[(i + 2).min(p.len() - 1)]);
        for k in 0..3 {
            let t = k as f32 / 3.0;
            let (t2, t3) = (t * t, t * t * t);
            out.push(0.5 * ((2.0 * b) + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3));
        }
    }
    out.push(*p.last().unwrap());
    out
}

/// A thin square tube along a line, its thickness by how far along it is.
fn tube(b: &mut forms::Build, pts: &[Vec3], r: impl Fn(f32) -> f32) {
    let n = pts.len().max(2) as f32 - 1.0;
    for (i, w) in pts.windows(2).enumerate() {
        let (p, q) = (w[0], w[1]);
        let d = (q - p).normalize_or(Vec3::Y);
        let s = d.any_orthonormal_vector();
        let t = d.cross(s);
        let (ra, rb) = (r(i as f32 / n), r((i + 1) as f32 / n));
        let i0 = b.pos.len() as u32;
        for (o, k) in [(s, 1.0), (t, 1.0), (-s, 1.0), (-t, 1.0)] {
            b.vert(p + o * ra * k, o, [0.0, 0.0]);
            b.vert(q + o * rb * k, o, [1.0, 0.0]);
        }
        for k in 0..4u32 {
            let (a0, a1) = (i0 + k * 2, i0 + k * 2 + 1);
            let (b0, b1) = (i0 + ((k + 1) % 4) * 2, i0 + ((k + 1) % 4) * 2 + 1);
            b.idx.extend([a0, b0, a1, a1, b0, b1]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    seen: Res<Seen>,
    shop: Res<Shop>,
    gain: Res<Gain>,
    mut lines: ResMut<Lines>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut tf: Query<(&mut Transform, &mut Visibility)>,
) {
    let lines = &mut *lines;
    let g = gain.0;
    let now = seen.time as f32;
    while lines.grips.len() < seen.crew.len() {
        let e = grip(&mut commands, &mut meshes, &mut mats, &shop, g);
        lines.grips.push(e);
        lines.tips.push(VecDeque::new());
    }
    // the grip in the hand of whoever carries the whip
    for (i, f) in seen.crew.iter().enumerate() {
        if let Ok((mut t, mut v)) = tf.get_mut(lines.grips[i]) {
            let on = f.arm == "whip" && f.up;
            let want = if on { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
            if on {
                t.translation = f.wp;
                t.rotation = f.wq;
            }
        }
    }
    let (mut core, mut glow, mut trail) = (forms::Build::default(), forms::Build::default(), forms::Build::default());
    for tips in &mut lines.tips {
        if seen.reset {
            tips.clear();
        }
        while tips.back().is_some_and(|x| now - x.1 > TRAIL) {
            tips.pop_back();
        }
    }
    for (c, pts) in &seen.whips {
        if pts.len() < 2 {
            continue;
        }
        let line = smooth(pts);
        tube(&mut core, &line, |u| 0.007 * (1.0 - 0.5 * u));
        tube(&mut glow, &line, |u| 0.024 * (1.0 - 0.4 * u));
        let tip = *line.last().unwrap();
        // a bright bead at the tip, the guided head
        tube(&mut core, &[tip - Vec3::Y * 0.018, tip + Vec3::Y * 0.018], |_| 0.02);
        if let Some(tips) = lines.tips.get_mut(*c) {
            if tips.front().is_none_or(|x| x.0.distance(tip) > 0.01) {
                tips.push_front((tip, now));
            }
            tips.truncate(40);
        }
    }
    for tips in &lines.tips {
        if tips.len() > 1 {
            let pts: Vec<Vec3> = tips.iter().map(|x| x.0).collect();
            tube(&mut trail, &pts, |u| 0.018 * (1.0 - u));
        }
    }
    for (h, b) in [(&lines.core, core), (&lines.glow, glow), (&lines.trail, trail)] {
        if let Some(mut m) = meshes.get_mut(h) {
            *m = if b.idx.is_empty() { forms::empty(false) } else { b.mesh() };
        }
    }
}
