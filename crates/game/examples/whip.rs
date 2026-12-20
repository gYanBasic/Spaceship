//! The monofilament whip on its own (design doc: "The monofilament whip"; art: concepts/out/weapons/05-whip-lash.png and
//! 06-whip-snag.png), to tune the aimed strike, the cut at the tip and the grab before the whip goes into the fighter.
//! The physics is sim::whip; this scene only feeds it bodies and draws what it does.
//!
//!   cargo run -p game --example whip --release
//!       WASD move, mouse aim (what is under the cursor is what is aimed at), left click strike, Q grab (hold it to
//!       keep hold and drag what is held to where you aim, sawing a dummy; let go to let go, throwing it; a tap
//!       snaps it towards you), 1-5 kits (standard, long reel, thin filament, heavy tip, strong reel motor), C side
//!       camera (to see the arc of the lash), R reset
//!   cargo run -p game --example whip --release -- --shots <dir>
//!       a scripted run: strikes at dummies past columns, a grab dragged and thrown, a grabbed cable; PNGs, then exit
//!
//! The scene: three columns, a pipe on two posts, two thin cables, and three dummies (a torso and two arms each, which
//! sway, and struggle when caught). Hits leave marks: a cut is a hot streak that cools, a wrap a ring. A dummy's part
//! wears with every cut and every second sawn; only past its limit is it cut through and falls (temporary first,
//! permanent last).
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::PrimaryWindow;
use game::play::view::forms;
use sim::core::DT;
use sim::math::V3;
use sim::whip::{Ask, Body, Hit, HitKind, Kit, Phase, Whip};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const LINE: u32 = 0xfff6ea;
const GLOW: u32 = 0xffe2c0;
const HOT: u32 = 0xff8a3a;
/// What a dummy weighs (kg), as a small robot.
const DUMMY_KG: f64 = 80.0;
/// Wear a dummy's part takes before it is cut through.
const LIMIT: f64 = 6.0;
const WRIST_Y: f64 = 1.25;

fn lin(hex: u32, k: f32) -> Color {
    let c = Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_linear();
    Color::linear_rgb(c.red * k, c.green * k, c.blue * k)
}
fn v3(p: V3) -> Vec3 {
    Vec3::new(p.x as f32, p.y as f32, p.z as f32)
}
fn w3(p: Vec3) -> V3 {
    V3::new(p.x as f64, p.y as f64, p.z as f64)
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Column,
    Pipe,
    Cable,
    Torso(usize),
    Arm(usize, usize),
}

/// One thing the line can meet, as drawn and as the whip sees it.
struct Thing {
    id: u32,
    what: What,
    a: Vec3,
    b: Vec3,
    r: f32,
    e: Entity,
    gone: bool,
    /// wear (dummies' parts)
    wear: f64,
}

struct Dummy {
    /// where it stands at the start; it is moved off that by the line
    at: Vec3,
    /// how far the line has moved it, and how fast it is moving
    off: Vec3,
    vel: Vec3,
    /// the line's pull on it this step (m/s^2)
    pull: Vec3,
    pulled: bool,
    phase: f32,
    /// seconds it has been caught
    caught: f32,
    eye: Entity,
    head: Entity,
}
impl Dummy {
    fn base(&self) -> Vec3 {
        self.at + self.off
    }
}

#[derive(Resource)]
struct Scene {
    whip: Whip,
    things: Vec<Thing>,
    dummies: Vec<Dummy>,
    me: Vec3,
    facing: f32,
    owed: f64,
    time: f64,
    /// held still while a picture is taken
    paused: bool,
    /// pressed since the last step
    strike: Option<Vec3>,
    grab: Option<Vec3>,
    /// what the cursor is on
    over: Option<usize>,
    yank: bool,
    hold: bool,
    aim: Vec3,
    trail: VecDeque<(Vec3, f64)>,
    /// a mark, its glow, its age and life, and the thing it is on with where on it (from the thing's end)
    marks: Vec<(Entity, Handle<StandardMaterial>, f32, f32, usize, Vec3)>,
    sparks: Vec<(Entity, Vec3, f32)>,
    said: VecDeque<String>,
    /// everything said, with the clock, for the scripted run's log
    log: Vec<String>,
    /// the camera low and to the side (C), to see the arc of the lash
    side: bool,
    kit: usize,
    figure: Entity,
    line: Handle<Mesh>,
    glow: Handle<Mesh>,
    trail_mesh: Handle<Mesh>,
    spark_mesh: Handle<Mesh>,
    spark_mat: Handle<StandardMaterial>,
    mark_mesh: Handle<Mesh>,
    ring_mesh: Handle<Mesh>,
}

const KITS: [(&str, Kit); 5] = [
    ("standard", Kit { reach: 4.6, speed: 1.0, thin: 1.0, tip: 5.0, pull: 3000.0 }),
    ("long reel", Kit { reach: 5.4, speed: 0.85, thin: 1.0, tip: 5.0, pull: 3000.0 }),
    ("thin filament", Kit { reach: 4.6, speed: 1.0, thin: 1.7, tip: 4.0, pull: 3000.0 }),
    ("heavy tip", Kit { reach: 4.6, speed: 0.9, thin: 1.0, tip: 10.0, pull: 3000.0 }),
    ("strong reel motor (upgrade)", Kit { reach: 4.6, speed: 1.0, thin: 1.0, tip: 5.0, pull: 12000.0 }),
];

#[derive(Resource)]
struct Args {
    shots: Option<PathBuf>,
}

#[derive(Component)]
struct Hud;
#[derive(Component)]
struct ViewCam;

fn main() -> AppExit {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let shots = args.iter().position(|a| a == "--shots").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    if let Some(d) = &shots {
        std::fs::create_dir_all(d).expect("make the shots folder");
    }
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "VoxelClash: the monofilament whip".into(),
            resolution: bevy::window::WindowResolution::new(1600, 900).with_scale_factor_override(1.0),
            ..default()
        }),
        ..default()
    }))
    .insert_resource(ClearColor(Color::srgb(0.05, 0.055, 0.07)))
    .insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.75, 0.78, 0.9),
        brightness: 260.0,
        ..default()
    })
    .insert_resource(Args { shots: shots.clone() })
    .add_systems(Startup, setup)
    .add_systems(Update, (input, step, draw, hud).chain());
    if shots.is_some() {
        app.add_systems(Update, script.before(step)).add_systems(Update, shoot.after(draw));
    }
    app.run()
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let deck = mats.add(StandardMaterial {
        base_color: Color::srgb(0.13, 0.14, 0.16),
        perceptual_roughness: 0.55,
        metallic: 0.4,
        ..default()
    });
    commands.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(60.0, 60.0))), MeshMaterial3d(deck)));
    // floor seams, so movement and scale read
    let seam = mats.add(StandardMaterial { base_color: Color::srgb(0.07, 0.075, 0.085), ..default() });
    for i in -10..=10 {
        let k = i as f32 * 3.0;
        for (sx, sz, x, z) in [(60.0, 0.04, 0.0, k), (0.04, 60.0, k, 0.0)] {
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(sx, 0.004, sz))),
                MeshMaterial3d(seam.clone()),
                Transform::from_xyz(x, 0.002, z),
            ));
        }
    }
    commands.spawn((
        DirectionalLight { color: Color::srgb(1.0, 0.96, 0.9), illuminance: 3200.0, shadow_maps_enabled: true, ..default() },
        Transform::from_xyz(-12.0, 24.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder { num_cascades: 2, maximum_distance: 60.0, ..default() }.build(),
    ));
    commands.spawn((
        Camera3d::default(),
        Hdr,
        Tonemapping::AcesFitted,
        Exposure { ev100: 9.7 },
        Bloom {
            intensity: 0.25,
            prefilter: BloomPrefilter { threshold: 1.0, threshold_softness: 0.4 },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        },
        Projection::Perspective(PerspectiveProjection { fov: 30f32.to_radians(), ..default() }),
        Transform::from_xyz(0.0, 16.0, 13.0).looking_at(Vec3::ZERO, Vec3::Y),
        ViewCam,
    ));
    commands.spawn((
        Text::new(""),
        TextFont { font_size: bevy::text::FontSize::Px(16.0), ..default() },
        TextColor(Color::srgb(0.92, 0.9, 0.86)),
        Node { position_type: PositionType::Absolute, top: Val::Px(14.0), left: Val::Px(16.0), ..default() },
        Hud,
    ));
    let metal = |c: f32| StandardMaterial {
        base_color: Color::srgb(c, c, c * 1.05),
        perceptual_roughness: 0.4,
        metallic: 0.7,
        ..default()
    };
    let figure = commands
        .spawn((
            Mesh3d(meshes.add(Capsule3d::new(0.28, 1.1))),
            MeshMaterial3d(mats.add(StandardMaterial { base_color: Color::srgb(0.9, 0.87, 0.8), ..default() })),
            Transform::from_xyz(0.0, 0.83, 0.0),
        ))
        .with_children(|f| {
            // the wrist unit, out on the right
            f.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.07, 0.16))),
                MeshMaterial3d(mats.add(metal(0.35))),
                Transform::from_xyz(-0.36, 0.42, 0.0).with_rotation(Quat::from_rotation_z(1.57)),
            ));
        })
        .id();
    let mut things = Vec::new();
    let mut id = 0u32;
    let mut add = |commands: &mut Commands, meshes: &mut Assets<Mesh>, mat: Handle<StandardMaterial>, what: What, a: Vec3, b: Vec3, r: f32| {
        id += 1;
        let d = b - a;
        let e = commands
            .spawn((
                Mesh3d(meshes.add(Capsule3d::new(r, d.length()))),
                MeshMaterial3d(mat),
                Transform::from_translation((a + b) / 2.0).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize())),
            ))
            .id();
        things.push(Thing { id, what, a, b, r, e, gone: false, wear: 0.0 });
    };
    let col = mats.add(metal(0.18));
    let pipe = mats.add(metal(0.42));
    let cable = mats.add(StandardMaterial { base_color: Color::srgb(0.08, 0.08, 0.09), ..default() });
    for (x, z) in [(-3.0, -2.5), (2.6, -4.2), (-1.0, -6.2)] {
        add(&mut commands, &mut meshes, col.clone(), What::Column, Vec3::new(x, 0.0, z), Vec3::new(x, 3.2, z), 0.24);
    }
    add(&mut commands, &mut meshes, pipe.clone(), What::Pipe, Vec3::new(3.0, 1.15, 0.5), Vec3::new(5.5, 1.15, -1.5), 0.07);
    for (x, z) in [(-4.6, 0.8), (0.9, -3.2)] {
        add(&mut commands, &mut meshes, cable.clone(), What::Cable, Vec3::new(x, 0.0, z), Vec3::new(x, 3.0, z), 0.018);
    }
    let body = mats.add(metal(0.12));
    let eye = mats.add(StandardMaterial { base_color: Color::BLACK, emissive: lin(0xff3020, 6.0).into(), ..default() });
    let mut dummies = Vec::new();
    for (i, (x, z)) in [(0.0, -4.4), (-4.2, -5.6), (4.0, -6.0)].into_iter().enumerate() {
        let at = Vec3::new(x, 0.0, z);
        add(&mut commands, &mut meshes, body.clone(), What::Torso(i), at + Vec3::Y * 0.55, at + Vec3::Y * 1.45, 0.2);
        for s in 0..2 {
            let side = if s == 0 { -1.0 } else { 1.0 };
            add(&mut commands, &mut meshes, body.clone(), What::Arm(i, s), at + Vec3::new(side * 0.3, 1.5, 0.0), at + Vec3::new(side * 0.42, 0.85, 0.1), 0.065);
        }
        let e = commands
            .spawn((Mesh3d(meshes.add(Cuboid::new(0.2, 0.05, 0.05))), MeshMaterial3d(eye.clone()), Transform::from_translation(at + Vec3::new(0.0, 1.68, 0.16))))
            .id();
        let head = commands
            .spawn((Mesh3d(meshes.add(Cuboid::new(0.26, 0.26, 0.26))), MeshMaterial3d(body.clone()), Transform::from_translation(at + Vec3::Y * 1.68)))
            .id();
        dummies.push(Dummy { at, off: Vec3::ZERO, vel: Vec3::ZERO, pull: Vec3::ZERO, pulled: false, phase: i as f32 * 2.1, caught: 0.0, eye: e, head });
    }
    let unlit = |mats: &mut Assets<StandardMaterial>, hex: u32, k: f32, a: f32| {
        mats.add(StandardMaterial {
            base_color: lin(hex, k).with_alpha(a),
            unlit: true,
            alpha_mode: if a < 1.0 { AlphaMode::Add } else { AlphaMode::Opaque },
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    };
    let mut dyn_mesh = |hex: u32, k: f32, a: f32| {
        let h = meshes.add(forms::empty(false));
        commands.spawn((Mesh3d(h.clone()), MeshMaterial3d(unlit(&mut mats, hex, k, a)), Transform::IDENTITY, NotShadowCaster, bevy::camera::visibility::NoFrustumCulling));
        h
    };
    let line = dyn_mesh(LINE, 9.0, 1.0);
    let glow = dyn_mesh(GLOW, 1.4, 0.22);
    let trail_mesh = dyn_mesh(GLOW, 2.5, 0.5);
    let spark_mat = unlit(&mut mats, HOT, 12.0, 1.0);
    let wrist = w3(Vec3::new(-0.36, WRIST_Y as f32, 0.0));
    commands.insert_resource(Scene {
        whip: Whip::new(KITS[0].1, wrist),
        things,
        dummies,
        me: Vec3::ZERO,
        facing: std::f32::consts::PI,
        owed: 0.0,
        time: 0.0,
        paused: false,
        strike: None,
        grab: None,
        over: None,
        yank: false,
        hold: false,
        aim: Vec3::new(0.0, 1.1, -4.0),
        trail: VecDeque::new(),
        marks: Vec::new(),
        sparks: Vec::new(),
        said: VecDeque::new(),
        log: Vec::new(),
        side: false,
        kit: 0,
        figure,
        line,
        glow,
        trail_mesh,
        spark_mesh: meshes.add(Cuboid::new(0.025, 0.025, 0.09)),
        spark_mat,
        mark_mesh: meshes.add(Cuboid::new(0.02, 0.02, 0.22)),
        ring_mesh: meshes.add(Torus { minor_radius: 0.03, major_radius: 1.0 }),
    });
}

fn say(s: &mut Scene, t: String) {
    s.log.push(format!("{:5.2}  {t}", s.time));
    s.said.push_front(t);
    s.said.truncate(6);
}

/// The keys and the mouse.
fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    cam: Query<(&Camera, &GlobalTransform), With<ViewCam>>,
    args: Res<Args>,
    mut scene: ResMut<Scene>,
) {
    if args.shots.is_some() {
        return;
    }
    let s = &mut *scene;
    if let (Ok(w), Ok((c, gt))) = (window.single(), cam.single())
        && let Some(cur) = w.cursor_position()
        && let Ok(ray) = c.viewport_to_world(gt, cur)
    {
        let d = *ray.direction;
        // the part under the cursor, as the game's target lock: aimed at its middle line, at the height the ray meets
        let mut best: Option<(f32, usize, Vec3)> = None;
        for (i, th) in s.things.iter().enumerate() {
            if th.gone {
                continue;
            }
            let (a, b) = (ray.origin, ray.origin + d * 200.0);
            let (u, v) = closest(a, b, th.a, th.b);
            let (p, q) = (a.lerp(b, u), th.a.lerp(th.b, v));
            if p.distance(q) < th.r + 0.08 && best.is_none_or(|x| u < x.0) {
                best = Some((u, i, q));
            }
        }
        s.over = best.map(|x| x.1);
        match best {
            Some((_, _, q)) => s.aim = q,
            None if d.y.abs() > 1e-4 => {
                let t = (1.1 - ray.origin.y) / d.y;
                s.aim = ray.origin + d * t;
            }
            None => {}
        }
    }
    let mut wish = Vec3::ZERO;
    for (k, v) in [(KeyCode::KeyW, -Vec3::Z), (KeyCode::KeyS, Vec3::Z), (KeyCode::KeyA, -Vec3::X), (KeyCode::KeyD, Vec3::X)] {
        if keys.pressed(k) {
            wish += v;
        }
    }
    s.me += wish.normalize_or_zero() * 3.2 * (1.0 / 60.0);
    if mouse.just_pressed(MouseButton::Left) {
        s.strike = Some(s.aim);
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        s.grab = Some(s.aim);
    }
    s.hold = keys.pressed(KeyCode::KeyQ);
    for (i, k) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5].into_iter().enumerate() {
        if keys.just_pressed(k) {
            s.kit = i;
            s.whip.kit = KITS[i].1;
            say(s, format!("Kit: {}", KITS[i].0));
        }
    }
    if keys.just_pressed(KeyCode::KeyC) {
        s.side = !s.side;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        for t in &mut s.things {
            t.gone = false;
            t.wear = 0.0;
        }
        for d in &mut s.dummies {
            d.off = Vec3::ZERO;
            d.vel = Vec3::ZERO;
        }
        say(s, "Reset".into());
    }
}

/// Where a dummy's parts are now: it sways, and when caught it struggles.
fn pose(s: &mut Scene, t: f32) {
    for (i, d) in s.dummies.iter().enumerate() {
        let k = if d.caught > 0.0 { 1.0 } else { 0.0 };
        let at = d.base();
        let sway = Vec3::new((t * 1.3 + d.phase).sin() * 0.08 + k * (t * 9.0).sin() * 0.14, 0.0, k * (t * 7.0).cos() * 0.08);
        for th in s.things.iter_mut() {
            match th.what {
                What::Torso(j) if j == i => {
                    th.a = at + Vec3::Y * 0.55 + sway * 0.3;
                    th.b = at + Vec3::Y * 1.45 + sway;
                }
                What::Arm(j, side) if j == i => {
                    let sg = if side == 0 { -1.0 } else { 1.0 };
                    let swing = (t * (1.6 + k * 6.0) + d.phase + side as f32 * 1.4).sin() * (0.25 + k * 0.5);
                    th.a = at + Vec3::new(sg * 0.3, 1.45, 0.0) + sway;
                    th.b = th.a + Vec3::new(sg * 0.15, -0.62, swing * 0.5).normalize() * 0.68;
                }
                _ => {}
            }
        }
    }
}

/// The whip in fixed steps, and what its hits do.
fn step(time: Res<Time>, mut scene: ResMut<Scene>, mut commands: Commands, mut mats: ResMut<Assets<StandardMaterial>>) {
    let s = &mut *scene;
    if s.paused {
        return;
    }
    s.owed += time.delta_secs_f64().min(0.05);
    while s.owed >= DT {
        s.owed -= DT;
        s.time += DT;
        let t = s.time as f32;
        pose(s, t);
        let to = (s.aim - s.me).with_y(0.0);
        if to.length() > 0.3 && !(s.whip.phase == Phase::Lash) {
            s.facing = to.x.atan2(to.z);
        }
        let right = Vec3::new(-s.facing.cos(), 0.0, s.facing.sin());
        let wrist = s.me + right * 0.36 + Vec3::Y * WRIST_Y as f32;
        let bodies: Vec<Body> = s
            .things
            .iter()
            .filter(|th| !th.gone)
            .map(|th| Body {
                id: th.id,
                a: w3(th.a),
                b: w3(th.b),
                r: th.r as f64,
                enemy: matches!(th.what, What::Torso(_) | What::Arm(..)),
                thin: th.what == What::Cable,
                // a dummy weighs as a small robot; the rest is fixed
                mass: if matches!(th.what, What::Torso(_) | What::Arm(..)) { DUMMY_KG } else { f64::INFINITY },
            })
            .collect();
        let ask = Ask {
            strike: s.strike.take().map(w3),
            grab: s.grab.take().map(w3),
            hold: s.hold,
            aim: Some(w3(s.aim)),
            yank: std::mem::take(&mut s.yank),
        };
        s.whip.step(w3(wrist), ask, &bodies);
        let hits: Vec<Hit> = s.whip.hits.clone();
        for h in hits {
            react(s, &h, &mut commands, &mut mats);
        }
        move_dummies(s);
        let caught = s.whip.caught();
        for (i, d) in s.dummies.iter_mut().enumerate() {
            let on = s.things.iter().any(|th| caught.contains(&th.id) && matches!(th.what, What::Torso(j) | What::Arm(j, _) if j == i));
            d.caught = if on { d.caught + DT as f32 } else { 0.0 };
        }
        let tip = v3(s.whip.tip());
        if s.whip.shown() {
            s.trail.push_front((tip, s.time));
        }
        while s.trail.back().is_some_and(|x| s.time - x.1 > 0.11) || s.trail.len() > 40 {
            s.trail.pop_back();
        }
    }
}

/// The dummies, moved by the line: pulled while held, then on their own, falling to the deck and sliding to a stop.
/// Let go of fast, a robot is tossed a little up as well as on.
fn move_dummies(s: &mut Scene) {
    let dt = DT as f32;
    for d in &mut s.dummies {
        let was_pulled = d.vel.length() > 0.0 && d.pull == Vec3::ZERO && d.pulled;
        if was_pulled {
            let flat = d.vel.with_y(0.0).length();
            if flat > 2.0 {
                d.vel.y += (flat * 0.3).min(4.0);
            }
            d.pulled = false;
        }
        d.vel += d.pull * dt;
        let on_deck = d.off.y <= 0.0;
        if !on_deck || d.pull.y > 9.81 {
            d.vel.y -= 9.81 * dt;
        }
        if on_deck && d.pull == Vec3::ZERO {
            let k = (1.0 - 5.0 * dt).max(0.0);
            d.vel.x *= k;
            d.vel.z *= k;
        }
        d.off += d.vel * dt;
        if d.off.y < 0.0 {
            d.off.y = 0.0;
            d.vel.y = d.vel.y.max(0.0);
        }
        d.pull = Vec3::ZERO;
    }
}

fn name(w: What) -> String {
    match w {
        What::Column => "column".into(),
        What::Pipe => "pipe".into(),
        What::Cable => "cable".into(),
        What::Torso(i) => format!("dummy {}'s torso", i + 1),
        What::Arm(i, s) => format!("dummy {}'s {} arm", i + 1, if s == 0 { "left" } else { "right" }),
    }
}

fn sparks(s: &mut Scene, commands: &mut Commands, at: Vec3, n: Vec3, k: usize, speed: f32) {
    for j in 0..k {
        let a = j as f32 * 2.399 + s.time as f32 * 13.0;
        let v = (n * 0.8 + Vec3::new(a.cos(), 0.6 + (a * 1.7).sin().abs(), a.sin()) * 0.7) * speed;
        let e = commands
            .spawn((Mesh3d(s.spark_mesh.clone()), MeshMaterial3d(s.spark_mat.clone()), Transform::from_translation(at), NotShadowCaster))
            .id();
        s.sparks.push((e, v, 0.35));
    }
}

/// A hot mark that cools: a short streak along the surface, or a ring round the body.
fn mark(s: &mut Scene, commands: &mut Commands, mats: &mut Assets<StandardMaterial>, ti: usize, at: Vec3, n: Vec3, ring: bool, k: f32) {
    let m = mats.add(StandardMaterial { base_color: Color::BLACK, emissive: lin(HOT, 8.0 * k).into(), ..default() });
    let th = &s.things[ti];
    let tf = if ring {
        let axis = (th.b - th.a).normalize();
        let r = th.r + 0.004;
        Transform::from_translation(at - n * (th.r + 0.012))
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, axis))
            .with_scale(Vec3::new(r, 0.5, r))
    } else {
        let along = n.cross(Vec3::Y).normalize_or(Vec3::X);
        Transform::from_translation(at - n * 0.004).with_rotation(Quat::from_rotation_arc(Vec3::Z, along))
    };
    let mesh = if ring { s.ring_mesh.clone() } else { s.mark_mesh.clone() };
    let off = tf.translation - th.a;
    let e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(m.clone()), tf, NotShadowCaster)).id();
    s.marks.push((e, m, 0.0, 2.5, ti, off));
}

/// A hit: a mark, sparks, wear, a line of text.
fn react(s: &mut Scene, h: &Hit, commands: &mut Commands, mats: &mut Assets<StandardMaterial>) {
    let Some(ti) = s.things.iter().position(|t| t.id == h.on) else { return };
    let what = s.things[ti].what;
    let enemy = matches!(what, What::Torso(_) | What::Arm(..));
    let (at, n) = (v3(h.at), v3(h.n));
    let thin = s.whip.kit.thin;
    match h.kind {
        HitKind::Cut => {
            mark(s, commands, mats, ti, at, n, false, 1.0);
            sparks(s, commands, at, n, 12, 5.0);
            if enemy {
                s.things[ti].wear += 1.0 * thin;
            }
            say(s, format!("Tip cuts the {} at {:.0} m/s", name(what), h.amount));
        }
        HitKind::Scratch => {
            mark(s, commands, mats, ti, at, n, false, 0.25);
            sparks(s, commands, at, n, 3, 2.0);
            if enemy {
                s.things[ti].wear += 0.1;
            }
            say(s, format!("Line scratches the {} ({:.0} m/s)", name(what), h.amount));
        }
        HitKind::Grab => {
            mark(s, commands, mats, ti, at, n, true, 0.8);
            sparks(s, commands, at, n, 6, 2.5);
            say(s, format!("Grabs the {} ({} points of line coiled)", name(what), h.amount as usize));
        }
        HitKind::Saw => {
            s.things[ti].wear += h.amount * 2.0;
            if (s.time * 30.0) as i64 % 3 == 0 {
                sparks(s, commands, at, n, 2, 3.0);
            }
        }
        HitKind::Pull => {
            // a robot is dragged by the part the line is round; an arm held that way is strained. Columns, the pipe
            // and the cables are fixed and only take the strain.
            if let What::Torso(i) | What::Arm(i, _) = what {
                s.dummies[i].pull += n * h.amount as f32;
                s.dummies[i].pulled = true;
                if matches!(what, What::Arm(..)) {
                    s.things[ti].wear += h.amount * DT * 0.02;
                }
            }
        }
        HitKind::Free => {
            let speed = match what {
                What::Torso(i) | What::Arm(i, _) => s.dummies[i].vel.length(),
                _ => 0.0,
            };
            if speed > 2.0 {
                say(s, format!("Throws the {} at {:.1} m/s", name(what), speed));
            } else {
                say(s, format!("Lets go of the {}", name(what)));
            }
        }
        HitKind::Sever => {
            s.things[ti].gone = true;
            sparks(s, commands, at, n, 16, 4.0);
            say(s, format!("Letting go cuts the {}", name(what)));
        }
    }
    if enemy && s.things[ti].wear >= LIMIT && !s.things[ti].gone {
        s.things[ti].gone = true;
        sparks(s, commands, at, n, 20, 4.0);
        say(s, format!("The {} is cut through", name(what)));
    }
}

/// A thin square tube along a line.
fn tube(b: &mut forms::Build, pts: &[Vec3], r: impl Fn(usize) -> f32) {
    for (k, w) in pts.windows(2).enumerate() {
        let (p, q) = (w[0], w[1]);
        let d = (q - p).normalize_or(Vec3::Y);
        let s = d.any_orthonormal_vector();
        let t = d.cross(s);
        let (ra, rb) = (r(k), r(k + 1));
        let i0 = b.pos.len() as u32;
        for o in [s, t, -s, -t] {
            b.vert(p + o * ra, o, [0.0, 0.0]);
            b.vert(q + o * rb, o, [1.0, 0.0]);
        }
        for j in 0..4u32 {
            let (a0, a1) = (i0 + j * 2, i0 + j * 2 + 1);
            let (b0, b1) = (i0 + ((j + 1) % 4) * 2, i0 + ((j + 1) % 4) * 2 + 1);
            b.idx.extend([a0, b0, a1, a1, b0, b1]);
        }
    }
}
/// The line smoothed through its points (Catmull-Rom, three between each two).
fn smooth(p: &[Vec3]) -> Vec<Vec3> {
    let mut out = Vec::new();
    for i in 0..p.len() - 1 {
        let (a, b, c, d) = (p[i.saturating_sub(1)], p[i], p[i + 1], p[(i + 2).min(p.len() - 1)]);
        for k in 0..3 {
            let t = k as f32 / 3.0;
            let (t2, t3) = (t * t, t * t * t);
            out.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3));
        }
    }
    out.push(*p.last().unwrap());
    out
}

fn draw(
    time: Res<Time>,
    mut scene: ResMut<Scene>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut tf: Query<(&mut Transform, &mut Visibility), Without<ViewCam>>,
    mut cam: Query<&mut Transform, With<ViewCam>>,
    args: Res<Args>,
) {
    let s = &mut *scene;
    let dt = time.delta_secs();
    if let Ok((mut t, _)) = tf.get_mut(s.figure) {
        t.translation = s.me + Vec3::Y * 0.83;
        t.rotation = Quat::from_rotation_y(s.facing);
    }
    for th in &s.things {
        if let Ok((mut t, mut v)) = tf.get_mut(th.e) {
            let d = th.b - th.a;
            t.translation = (th.a + th.b) / 2.0;
            t.rotation = Quat::from_rotation_arc(Vec3::Y, d.normalize());
            *v = if th.gone { Visibility::Hidden } else { Visibility::Inherited };
        }
    }
    for d in &s.dummies {
        if let Ok((mut t, _)) = tf.get_mut(d.eye) {
            let k = if d.caught > 0.0 { (s.time as f32 * 30.0).sin() * 0.02 } else { 0.0 };
            t.translation = d.base() + Vec3::new(k, 1.68, 0.16);
        }
        if let Ok((mut t, _)) = tf.get_mut(d.head) {
            t.translation = d.base() + Vec3::Y * 1.68;
        }
    }
    // the line: a bright core and a soft glow, thinning to the tip; a short trail behind the tip
    let (mut core, mut glow, mut trail) = (forms::Build::default(), forms::Build::default(), forms::Build::default());
    if s.whip.shown() {
        let pts: Vec<Vec3> = s.whip.p.iter().map(|&p| v3(p)).collect();
        let line = smooth(&pts);
        let n = line.len() as f32;
        tube(&mut core, &line, |i| 0.009 * (1.0 - 0.5 * i as f32 / n));
        tube(&mut glow, &line, |i| 0.03 * (1.0 - 0.4 * i as f32 / n));
        let tip = *line.last().unwrap();
        tube(&mut core, &[tip - Vec3::Y * 0.02, tip + Vec3::Y * 0.02], |_| 0.025);
    }
    if s.trail.len() > 1 {
        let pts: Vec<Vec3> = s.trail.iter().map(|x| x.0).collect();
        let l = pts.len() as f32;
        tube(&mut trail, &pts, |i| 0.022 * (1.0 - i as f32 / l));
    }
    for (h, b) in [(&s.line, core), (&s.glow, glow), (&s.trail_mesh, trail)] {
        if let Some(mut m) = meshes.get_mut(h) {
            *m = if b.idx.is_empty() { forms::empty(false) } else { b.mesh() };
        }
    }
    // marks cool, sparks fly and fall
    let things = &s.things;
    s.marks.retain_mut(|(e, m, t, life, ti, off)| {
        *t += dt;
        if let Ok((mut tr, mut v)) = tf.get_mut(*e) {
            tr.translation = things[*ti].a + *off;
            *v = if things[*ti].gone { Visibility::Hidden } else { Visibility::Inherited };
        }
        if let Some(mut mm) = mats.get_mut(m) {
            let k = (1.0 - *t / *life).max(0.0);
            mm.emissive = lin(HOT, 8.0 * k * k + 0.05).into();
        }
        if *t > *life * 6.0 {
            commands.entity(*e).despawn();
            return false;
        }
        true
    });
    s.sparks.retain_mut(|(e, v, life)| {
        *life -= dt;
        v.y -= 9.8 * dt;
        if let Ok((mut t, _)) = tf.get_mut(*e) {
            t.translation += *v * dt;
            t.rotation = Quat::from_rotation_arc(Vec3::Z, v.normalize_or(Vec3::Z));
            t.scale = Vec3::splat((*life / 0.35).max(0.05));
        }
        if *life <= 0.0 {
            commands.entity(*e).despawn();
            return false;
        }
        true
    });
    if let Ok(mut c) = cam.single_mut() {
        let ahead = Vec3::new(s.facing.sin(), 0.0, s.facing.cos());
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        // from above and behind; or low from the side, a little behind, looking across the lash
        let (from, to) = if s.side {
            (s.me + right * 14.0 + ahead * 2.2 + Vec3::Y * 2.6, s.me + ahead * 2.2 + Vec3::Y * 2.4)
        } else {
            (s.me + Vec3::new(0.0, 16.0, 13.0), s.me)
        };
        // a scripted run cuts straight to it
        let k = if args.shots.is_some() { 1.0 } else { (dt * 4.0).min(1.0) };
        c.translation = c.translation.lerp(from, k);
        c.look_at(to, Vec3::Y);
    }
}

fn hud(scene: Res<Scene>, mut text: Query<&mut Text, With<Hud>>) {
    let s = &*scene;
    let Ok(mut t) = text.single_mut() else { return };
    let w = &s.whip;
    let mut out = format!(
        "THE MONOFILAMENT WHIP   kit {} (1-5): reach {:.1} m, drive {:.2}, filament {:.1}, tip {:.0}\n\
         LMB strike   Q grab (hold: drag it to your aim; let go: throw; tap: snap it to you)   WASD move   C side camera   R reset\n\
         aiming at {}   {:?}{}   tip {:.0} m/s   holding {}\n",
        KITS[s.kit].0,
        w.kit.reach,
        w.kit.speed,
        w.kit.thin,
        w.kit.tip,
        s.over.map_or("the floor".to_string(), |i| name(s.things[i].what)),
        w.phase,
        if w.grabbing() { " (grab)" } else { "" },
        w.tip_speed,
        if w.caught().is_empty() {
            "nothing".to_string()
        } else {
            w.caught()
                .iter()
                .filter_map(|id| s.things.iter().find(|t| t.id == *id))
                .map(|t| name(t.what))
                .collect::<Vec<_>>()
                .join(", ")
        },
    );
    for th in &s.things {
        if matches!(th.what, What::Torso(_) | What::Arm(..)) && th.wear > 0.0 {
            out += &format!("  {} wear {:.1}/{LIMIT:.0}{}\n", name(th.what), th.wear.min(LIMIT), if th.gone { " cut through" } else { "" });
        }
    }
    out += "\n";
    for l in &s.said {
        out += &format!("{l}\n");
    }
    t.0 = out;
}

// ---------------------------------------------------------------- the scripted run (--shots)

/// What the script does, by the scene's clock.
fn script(mut scene: ResMut<Scene>, mut fired: Local<usize>, mut last: Local<f64>) {
    let s = &mut *scene;
    let t = s.time;
    // the walk goes by the scene's clock, not by frames, so a run is the same however fast it draws
    let dt = (t - *last).max(0.0) as f32;
    *last = t;
    // strikes: dummy 1 straight ahead at full reach, dummy 2 past a column, dummy 3 past the cable; then a grab on
    // dummy 1's torso, held and dragged off to the left, flicked to the right and let go (a throw); and a grab on a
    // cable let go (cut)
    let plan: [(f64, Vec3, bool); 5] = [
        (0.5, Vec3::new(0.0, 1.1, -4.4), false),
        (1.6, Vec3::new(-4.2, 1.1, -5.6), false),
        (2.7, Vec3::new(4.0, 1.1, -6.0), false),
        (3.8, Vec3::new(0.0, 1.0, -4.4), true),
        (6.4, Vec3::new(-4.6, 1.2, 0.8), true),
    ];
    // a frame runs several steps, so each is fired once its time has come, not in a window
    if let Some(&(at, aim, grab)) = plan.get(*fired) {
        if t >= at {
            *fired += 1;
            s.aim = aim;
            if grab {
                s.grab = Some(aim);
            } else {
                s.strike = Some(aim);
            }
        }
    }
    s.hold = (3.8..5.25).contains(&t) || (6.4..7.0).contains(&t);
    // the drag: the aim swung off to the left, then flicked right
    if (4.3..5.0).contains(&t) {
        let k = ((t - 4.3) / 0.7) as f32;
        s.aim = Vec3::new(0.0, 1.1, -4.4).lerp(Vec3::new(-3.2, 1.1, -2.0), k);
    } else if (5.0..5.25).contains(&t) {
        s.aim = Vec3::new(3.5, 1.1, -3.0);
    }
    // the first strike and the grab seen from the side, to show the arc
    s.side = t < 1.4 || (3.6..4.2).contains(&t);
    // walk up for the far dummies, back for the cable
    let to = if t < 1.4 {
        Vec3::ZERO
    } else if t < 2.4 {
        Vec3::new(-1.6, 0.0, -2.4)
    } else if t < 3.6 {
        Vec3::new(1.6, 0.0, -2.6)
    } else if t < 6.0 {
        Vec3::ZERO
    } else {
        Vec3::new(-2.0, 0.0, 2.0)
    };
    s.me = s.me.lerp(to, 1.0 - (-6.0 * dt).exp());
}

/// The closest points of two segments, as fractions along each.
fn closest(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> (f32, f32) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.dot(d1), d2.dot(d2), d2.dot(r));
    let c = d1.dot(r);
    let b = d1.dot(d2);
    let den = a * e - b * b;
    let mut s = if den > 1e-9 { ((b * f - c * e) / den).clamp(0.0, 1.0) } else { 0.0 };
    let mut t = (b * s + f) / e.max(1e-9);
    if t < 0.0 {
        t = 0.0;
        s = (-c / a).clamp(0.0, 1.0);
    } else if t > 1.0 {
        t = 1.0;
        s = ((b - c) / a).clamp(0.0, 1.0);
    }
    (s, t)
}

#[derive(Default)]
struct Shots {
    next: usize,
    waiting: bool,
    done: Arc<AtomicBool>,
    frames: u32,
}

/// The moments shot: the scene's clock, and a name.
const MOMENTS: [(f64, &str); 9] = [
    (0.74, "strike"),
    (0.83, "cut"),
    (1.82, "past-column"),
    (2.95, "past-cable"),
    (4.05, "grab"),
    (4.95, "drag"),
    (5.6, "throw"),
    (6.65, "cable"),
    (7.5, "after"),
];

fn shoot(mut commands: Commands, args: Res<Args>, mut scene: ResMut<Scene>, mut st: Local<Shots>, mut exit: MessageWriter<AppExit>, time: Res<Time>) {
    let dir = args.shots.clone().unwrap();
    st.frames += 1;
    if st.frames < 90 {
        scene.paused = true;
        return;
    }
    if st.waiting {
        scene.paused = true;
        if st.done.load(Ordering::SeqCst) {
            st.done.store(false, Ordering::SeqCst);
            st.waiting = false;
            st.next += 1;
        }
        return;
    }
    scene.paused = false;
    let _ = time;
    if st.next >= MOMENTS.len() {
        std::fs::write(dir.join("whip-said.txt"), scene.log.join("\n") + "\n").ok();
        exit.write(AppExit::Success);
        return;
    }
    let (at, name) = MOMENTS[st.next];
    if scene.time >= at {
        let path = dir.join(format!("whip-{}-{name}.png", st.next + 1));
        let flag = st.done.clone();
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path))
            .observe(move |_: On<ScreenshotCaptured>| flag.store(true, Ordering::SeqCst));
        st.waiting = true;
        scene.paused = true;
    }
}
