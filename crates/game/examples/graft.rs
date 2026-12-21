//! Body size and field grafting, to feel it (design doc: Progression 2 "Size, shape and look" and 5 "Fitting").
//!
//! The envoy starts small (1.2 m) with nano-matter in two gaps, the sword forearm and the left shin; the zombie robots
//! are one size class up (1.8 m). Cut a limb off a robot whole, stand by it and press H: the construction screen shows
//! your body's couplings and gaps, and where the part could go. Choose one (click it, or its number) and nano-matter
//! grafts it in over a few seconds, while you stand open to hits. A robot part on a small body is the oversized part:
//! more reach and power on that side, slower turning, a lopsided walk, more power drawn, and it comes off more easily.
//! Every number is in `sim::body::Tune`.
//!
//!   cargo run -p game --example graft -- [--bot upright|tracked|spider|flyer] [--giant] [--rack] [--yard] [--cutters]
//!     [--shots <dir>]
//!
//! Four types of bot: upright, tracked, spider and flyer (sim::body::TYPES), each with its own gear in its own colours:
//! a part couples only on the type it was made for. Heads, power plants and batteries fit any type. The flyer is built
//! smaller (1.0 m to start), walks, and flies on the four jump jets of its pack: Space held takes off and climbs,
//! C held drops, WASD flies; let go and it hovers. Flying draws power, the more the faster; empty, it drops.
//!
//! Keys: H take the part at your feet (H again or Esc: leave it), 1-9 where it goes, N drop a rack of test parts
//! around you (every limb kind in every size class, robot-made and your own spares), Y the parts yard (a whole
//! medium bot and a whole large one in rows, every type's every part, and the internals),
//! T start again small as the next type of bot, R start again small; the game's own keys otherwise. `--bot` picks
//! the type to start as; `--giant` lets the giant fight too; `--rack` drops the test rack at the start; `--yard`
//! starts in the parts yard, without robots; `--cutters` makes every robot a cutter (quick, with a cutting laser for a
//! right forearm: sim::cutter); `--shots <dir>`
//! plays itself through a graft, saves pictures and quits.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use game::play::ui::UiWants;
use game::play::view::parts::{Drawing, Drawn};
use game::play::{Game, Play, PlayPlugin, Start};
use game::sound::SoundBank;
use sim::Cfg;
use sim::body::{Body, CLASS_NAME, Fill, Maker, NANO};
use sim::math::V3;

#[derive(Resource, Clone)]
struct Args {
    giant: bool,
    rack: bool,
    yard: bool,
    cutters: bool,
    bot: &'static str,
    shots: Option<PathBuf>,
}

fn parse() -> Args {
    let mut a = Args {
        giant: false,
        rack: false,
        yard: false,
        cutters: false,
        bot: "upright",
        shots: None,
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--giant" => a.giant = true,
            "--rack" => a.rack = true,
            "--yard" => a.yard = true,
            "--cutters" => a.cutters = true,
            "--bot" => {
                let want = args.get(i + 1).map(String::as_str).unwrap_or("");
                match sim::body::TYPES.iter().find(|(n, _)| *n == want) {
                    Some((n, _)) => a.bot = n,
                    None => eprintln!("--bot upright|tracked|spider|flyer"),
                }
                i += 1;
            }
            "--shots" => {
                a.shots = args.get(i + 1).map(PathBuf::from);
                i += 1;
            }
            other => eprintln!("unknown argument {other}"),
        }
        i += 1;
    }
    a
}

fn main() -> AppExit {
    let args = parse();
    if let Some(dir) = &args.shots {
        std::fs::create_dir_all(dir).expect("make the shots folder");
    }
    let cfg = Cfg {
        map: "arena".into(),
        arm: Some("sword".into()),
        mobs: if args.yard { 0 } else { 6 },
        foe: if args.giant { "any" } else { "none" }.into(),
        // the robots built of their own parts: scrap ones patched together, soldiers and heavies in proper sets
        mixed_robots: true,
        only_rank: args.cutters.then_some("cutter"),
        ..Cfg::default()
    };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "VoxelClash: size and grafting".into(),
            resolution: bevy::window::WindowResolution::new(1600, 900).with_scale_factor_override(1.0),
            focused: args.shots.is_none(),
            ..default()
        }),
        ..default()
    }))
    .insert_resource(Start(cfg))
    .add_plugins(PlayPlugin)
    .insert_resource(args.clone())
    .init_resource::<Screen>()
    .add_systems(Startup, nano_setup)
    .add_systems(Update, close_in.after(Play::Sync).before(Play::Draw))
    .add_systems(Update, keys.before(Play::Input))
    .add_systems(Update, tick.after(Play::Step).before(Play::Sync))
    .add_systems(Update, nano.after(Play::Sync).before(Play::Draw))
    .init_resource::<Jets>()
    .add_systems(Update, jet_flames.after(Play::Sync).before(Play::Draw))
    .add_systems(EguiPrimaryContextPass, screen);
    if args.shots.is_some() {
        app.add_systems(Startup, mute)
            .add_systems(Update, script.after(Play::Input).before(Play::Step))
            .add_systems(Update, shots.after(Play::Draw));
    }
    app.run()
}

fn mute(mut bank: ResMut<SoundBank>, mut ui: ResMut<game::uiscale::UiScale>) {
    bank.muted = true;
    ui.user = 0.5; // pictures at a window's size: the interface as it is on a 1080p screen
}

/// A small body needs the camera nearer: once, at the start and after each reset (the wheel still zooms).
fn close_in(game: Res<Game>, args: Res<Args>, mut cam: ResMut<game::play::view::cam::Cam>, mut last: Local<f64>) {
    let t = game.sim.time;
    if t < *last || *last == 0.0 {
        cam.zoom = if args.shots.is_some() { 8.0 } else { 15.0 }; // pictures: close enough to see the cuts
    }
    *last = t.max(1e-6);
}

/// The construction screen's state between frames.
#[derive(Resource, Default)]
struct Screen {
    /// a coupling clicked on the diagram, to graft into next frame
    pick: Option<usize>,
    /// the node under the mouse on the diagram
    hover: Option<usize>,
    /// sim time last ticked
    last: f64,
    /// the game slowed while choosing
    slowed: bool,
    /// --shots: a picture every few frames (the cuts and the thrust)
    burst: bool,
}

// ---------------------------------------------------------------- keys and the body's tick

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    args: Res<Args>,
    mut game: ResMut<Game>,
    mut wants: ResMut<UiWants>,
    mut screen: ResMut<Screen>,
) {
    let g = &mut *game;
    let me = g.me;
    if me >= g.sim.crew.len() {
        return;
    }
    if g.sim.body.get(me).is_none() {
        g.sim.body.start_type = args.bot;
        g.sim.start_body(me);
        if args.yard {
            g.sim.drop_rack(me, "yard");
        } else if args.rack {
            g.sim.drop_test_parts(me);
        }
    }
    // the giant back in the arena (the start, or a reset): out of the way again
    if !args.giant && g.sim.monster.pos.z > -40.0 {
        park_giant(&mut g.sim);
    }
    let choosing = g.sim.body.get(me).and_then(|b| b.choosing).is_some();
    if keys.just_pressed(KeyCode::KeyH) {
        if choosing {
            g.sim.close_graft(me);
        } else if let Some(i) = g.sim.loot_near(me) {
            g.sim.open_graft(me, i);
        } else {
            g.sim.say(me, "No part whole enough near you to take".into());
        }
    }
    if choosing && keys.just_pressed(KeyCode::Escape) {
        g.sim.close_graft(me);
    }
    if !choosing && keys.just_pressed(KeyCode::KeyN) {
        g.sim.drop_test_parts(me);
    }
    if !choosing && keys.just_pressed(KeyCode::KeyY) {
        g.sim.drop_rack(me, "yard");
    }
    if !choosing && keys.just_pressed(KeyCode::KeyT) && g.sim.body.get(me).is_some_and(|b| b.graft.is_none()) {
        let types = sim::body::TYPES;
        let now = types.iter().position(|(n, _)| *n == g.sim.body.start_type).unwrap_or(0);
        g.sim.start_as(me, types[(now + 1) % types.len()].0);
    }
    if choosing {
        let opts = g.sim.graft_options(me);
        let digits = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
        ];
        for (n, k) in digits.iter().enumerate() {
            if keys.just_pressed(*k)
                && let Some((node, _)) = opts.get(n)
            {
                screen.pick = Some(*node);
            }
        }
    }
    if let Some(node) = screen.pick.take()
        && let Err(why) = g.sim.start_graft(me, node)
    {
        g.sim.say(me, format!("Will not couple: {why}"));
    }
    let b = g.sim.body.get(me);
    let choosing = b.and_then(|b| b.choosing).is_some();
    let grafting = b.and_then(|b| b.graft.as_ref()).is_some();
    // while choosing or grafting the game's keys and buttons do nothing: no walking, no blade, no shield
    if choosing || grafting {
        wants.keyboard = true;
        wants.pointer = true;
    }
    let slow = g.sim.body.tune.choose_speed;
    if choosing && !screen.slowed {
        g.speed = slow;
        screen.slowed = true;
    } else if !choosing && screen.slowed {
        g.speed = 1.0;
        screen.slowed = false;
    }
}

/// The giant stands still without --giant; it is moved, whole, far out of the arena so the camera (which leans toward
/// it when near) frames the envoy and the robots.
fn park_giant(sim: &mut sim::Sim) {
    let off = V3::new(0.0, 0.0, -70.0);
    for id in sim.parts.ids() {
        let p = &mut sim.parts[id];
        if p.owner != sim::core::Owner::M {
            continue;
        }
        p.p = p.p + off;
        p.pp = p.pp + off;
        if let Some(rb) = p.rb
            && let Some(b) = sim.world.bodies.get_mut(rb)
        {
            let t = V3::from(b.translation()) + off;
            b.set_translation(t.r(), true);
        }
    }
    let root = sim.monster.root;
    if let Some(b) = sim.world.bodies.get_mut(root) {
        let t = V3::from(b.translation()) + off;
        b.set_translation(t.r(), true);
    }
    sim.monster.pos = sim.monster.pos + off;
}

fn tick(mut game: ResMut<Game>, mut screen: ResMut<Screen>) {
    let g = &mut *game;
    let t = g.sim.time;
    let dt = (t - screen.last).max(0.0);
    screen.last = t;
    if dt > 0.0 {
        g.sim.step_body(dt);
    }
    let me = g.me;
    if me < g.sim.crew.len() && !g.sim.crew[me].f.up {
        g.sim.close_graft(me); // knocked down: the part stays on the floor
    }
}

// ---------------------------------------------------------------- the nano-matter look

/// One small glossy cube of nano-matter: where it lives in its part, its own rhythm, its size.
#[derive(Component)]
struct NanoCube;

struct Bead {
    e: Entity,
    home: Vec3,
    ph: [f32; 4],
    size: f32,
    /// the limb's long axis (local), which the strands lie along and the ooze runs down
    long: Vec3,
}

/// How the nano-matter is drawn: pulled right in to the limb's axis, a thin strand far slimmer than any real part
/// (SLIM of the part's width), strands per cube, their width and length (in cubes), and how much they wobble.
mod liquid {
    pub const SLIM: f32 = 0.16;
    pub const PER_CUBE: u32 = 2;
    pub const WIDTH: f32 = 0.24;
    pub const LENGTH: f32 = 1.1;
    pub const WOBBLE: f32 = 0.05;
    /// share of strands that glint deep blue
    pub const GLINT: f32 = 0.05;
}

#[derive(Resource)]
struct Nano {
    mesh: Handle<Mesh>,
    glossy: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    /// by part key: its beads, and the shape they were made for (cube count, scale)
    by_key: HashMap<u32, (Vec<Bead>, (usize, u32))>,
}

fn nano_setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(Nano {
        mesh: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        // blue-black liquid metal: almost no colour of its own, a mirror gloss, the faintest deep blue in the shadows
        glossy: mats.add(StandardMaterial {
            base_color: Color::srgb(0.012, 0.016, 0.035),
            metallic: 1.0,
            perceptual_roughness: 0.04,
            reflectance: 1.0,
            emissive: LinearRgba::rgb(0.002, 0.006, 0.03),
            ..default()
        }),
        glow: mats.add(StandardMaterial {
            base_color: Color::srgb(0.03, 0.06, 0.25),
            metallic: 0.9,
            perceptual_roughness: 0.08,
            emissive: LinearRgba::rgb(0.05, 0.16, 1.1),
            ..default()
        }),
        by_key: HashMap::new(),
    });
}

fn hash(a: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x & 0xffff) as f32 / 65535.0
}

fn ease(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}

/// A flyer's jet flames: a short flame at each jump jet's nozzle, the smoke they trail, a light under the pack.
#[derive(Resource, Default)]
struct Jets {
    flames: Vec<(Entity, Handle<game::play::plasma::FireMaterial>)>,
    smoke: Vec<Smoke>,
    /// seconds until each jet puffs again
    next: [f32; 4],
    light: Option<Entity>,
    quad: Option<Handle<Mesh>>,
}

/// One puff of smoke: where it is, how it drifts, how far through its life.
struct Smoke {
    e: Entity,
    mat: Handle<game::play::plasma::FireMaterial>,
    p: Vec3,
    v: Vec3,
    t: f32,
    life: f32,
    size: f32,
}

/// How many puffs of smoke there can be at once, and how often each firing jet puffs (s).
const SMOKE_MAX: usize = 48;
const SMOKE_EVERY: f32 = 0.06;

/// Fire at each jump jet that fires: a short flame at the nozzle along its way, turned to the camera, bigger and
/// hotter with more thrust (climbing, flying fast), smaller as the lift fails; smoke puffing out of it, drifting off
/// and spreading as it cools to grey; a warm light thrown on the floor below. Nothing while it walks.
#[allow(clippy::too_many_arguments)]
fn jet_flames(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    mut jets: ResMut<Jets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fires: ResMut<Assets<game::play::plasma::FireMaterial>>,
    gain: Option<Res<game::play::plasma::Gain>>,
    mut dice: ResMut<game::play::view::Dice>,
    cams: Query<&GlobalTransform, With<Camera3d>>,
    mut tf: Query<(&mut Transform, &mut Visibility)>,
    mut lights: Query<&mut PointLight>,
) {
    use game::play::view::sync::{quat, v3};
    let gain = gain.map_or(1.0, |g| g.0);
    let now = time.elapsed_secs();
    let dt = time.delta_secs().min(0.05);
    let jets = &mut *jets;
    let quad = jets
        .quad
        .get_or_insert_with(|| meshes.add(Rectangle::new(1.0, 1.0)))
        .clone();
    let spawn = |commands: &mut Commands, fires: &mut Assets<game::play::plasma::FireMaterial>, kind: u32, seed: f32| {
        let mut m = game::play::plasma::fire_mat(kind, seed, gain);
        m.u.heat = 1.0;
        let mat = fires.add(m);
        let e = commands
            .spawn((
                Mesh3d(quad.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
                bevy::light::NotShadowCaster,
                bevy::camera::visibility::NoFrustumCulling,
            ))
            .id();
        (e, mat)
    };
    while jets.flames.len() < 4 {
        let seed = jets.flames.len() as f32 * 13.7;
        let f = spawn(&mut commands, &mut fires, 5, seed);
        jets.flames.push(f);
    }
    if jets.light.is_none() {
        jets.light = Some(
            commands
                .spawn((
                    PointLight { color: Color::srgb(1.0, 0.45, 0.2), intensity: 0.0, range: 5.0, shadow_maps_enabled: false, ..default() },
                    Transform::IDENTITY,
                ))
                .id(),
        );
    }
    let sim = &game.sim;
    let me = game.me;
    let eye = cams.iter().next().map(|c| c.translation());
    // the rotation that lays a camera-facing quad along `way` (its local -y), from `at`
    let along = |at: Vec3, way: Vec3| {
        let to_eye = eye.map_or(Vec3::Z, |c| (c - at).normalize_or(Vec3::Z));
        let y = -way;
        let x = y.cross(to_eye).normalize_or(Vec3::X);
        Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))).normalize()
    };
    // the jets that fire: nozzle, way out, thrust, size
    let mut firing: Vec<(Vec3, Vec3, f32, f32)> = Vec::new();
    let mut drift = Vec3::ZERO;
    if let Some(b) = sim.body.get(me)
        && me < sim.crew.len()
        && sim.flying(me)
    {
        let f = &sim.crew[me].f;
        let lift = sim.sizes(me).lift as f32;
        let vel = v3(sim.world.bodies[f.root].linvel().into());
        drift = vel;
        let thrust = (lift * (0.55 + 0.25 * (vel.length() / 6.0).min(1.0) + 0.35 * f.wish.y.max(0.0) as f32)).min(1.2);
        for n in b.nodes.iter().filter(|n| n.kind == "jet") {
            let Some(id) = f.parts.get(n.slot) else { continue };
            let part = &sim.parts[id];
            let (p, q) = (v3(part.p), quat(part.q));
            let k = (part.grid.k * part.grid.form[1]) as f32;
            let way = q * Vec3::NEG_Y;
            // a nano-matter jet fires weakly
            let t = if matches!(n.fill, Fill::Liquid) { thrust * 0.5 } else { thrust };
            firing.push((p + way * (0.45 * k), way, t, (part.grid.k as f32 / 0.57).max(0.6)));
        }
    }
    let mut under = Vec3::ZERO;
    for (i, (e, mat)) in jets.flames.iter().enumerate() {
        let Ok((mut t, mut vis)) = tf.get_mut(*e) else { continue };
        let Some(&(nozzle, way, thrust, k)) = firing.get(i) else {
            *vis = Visibility::Hidden;
            continue;
        };
        under += nozzle;
        let flick = 0.88 + 0.24 * ((now * 31.0 + i as f32 * 2.1).sin() * 0.5 + 0.5);
        let len = (0.2 + 0.18 * thrust) * flick * k;
        let wide = 0.24 * k;
        t.translation = nozzle + way * (len * 0.45);
        t.rotation = along(nozzle, way);
        t.scale = Vec3::new(wide, len, 1.0);
        *vis = Visibility::Inherited;
        if let Some(mut m) = fires.get_mut(mat) {
            m.u.t = now;
            m.u.pow = thrust.min(1.0);
            m.u.gain = gain;
        }
    }
    // smoke: each firing jet puffs out past its flame
    for (i, &(nozzle, way, thrust, k)) in firing.iter().enumerate() {
        jets.next[i] -= dt;
        if jets.next[i] > 0.0 || thrust <= 0.05 {
            continue;
        }
        jets.next[i] = SMOKE_EVERY * (1.4 - 0.5 * thrust.min(1.0)) * (0.8 + 0.4 * dice.next());
        if jets.smoke.len() >= SMOKE_MAX {
            // the oldest puff starts again here
            let oldest = (0..jets.smoke.len()).max_by(|&a, &b| (jets.smoke[a].t / jets.smoke[a].life).total_cmp(&(jets.smoke[b].t / jets.smoke[b].life)));
            if let Some(o) = oldest {
                let s = jets.smoke.swap_remove(o);
                commands.entity(s.e).despawn();
            }
        }
        let (e, mat) = spawn(&mut commands, &mut fires, 6, dice.next() * 40.0);
        let v = way * (1.6 + 1.2 * thrust) + drift * 0.3 + Vec3::new(dice.r(0.8), dice.r(0.5), dice.r(0.8));
        jets.smoke.push(Smoke {
            e,
            mat,
            p: nozzle + way * (0.32 * k),
            v,
            t: 0.0,
            life: 0.8 + 0.5 * dice.next(),
            size: 0.18 * k,
        });
    }
    let mut i = 0;
    while i < jets.smoke.len() {
        let s = &mut jets.smoke[i];
        s.t += dt;
        if s.t >= s.life {
            let s = jets.smoke.swap_remove(i);
            commands.entity(s.e).despawn();
            continue;
        }
        // it slows in the air and rises a little as it cools, spreading as it goes
        s.v = s.v * (-dt * 2.2).exp() + Vec3::Y * (0.9 * dt);
        s.p += s.v * dt;
        let k = s.t / s.life;
        if let Ok((mut t, mut vis)) = tf.get_mut(s.e) {
            let to_eye = eye.map_or(Vec3::Z, |c| (c - s.p).normalize_or(Vec3::Z));
            t.translation = s.p;
            t.rotation = Quat::from_rotation_arc(Vec3::Z, to_eye);
            t.scale = Vec3::splat(s.size * (1.0 + 3.0 * k));
            *vis = Visibility::Inherited;
        }
        if let Some(mut m) = fires.get_mut(&s.mat) {
            m.u.t = now;
            m.u.k = k;
        }
        i += 1;
    }
    if let Some(l) = jets.light {
        let on = !firing.is_empty();
        if on
            && let Ok((mut t, _)) = tf.get_mut(l)
        {
            t.translation = under / firing.len() as f32 + Vec3::new(0.0, -0.4, 0.0);
        }
        if let Ok(mut pl) = lights.get_mut(l) {
            let flick = 0.8 + 0.2 * (now * 23.0).sin();
            pl.intensity = if on { 45000.0 * flick * gain } else { 0.0 };
        }
    }
}

/// The gaps drawn as thick liquid of tiny glossy cubes that wobble and slide; a graft under way grows the new part out
/// of its coupling while the liquid around it thins away. Drawing only: the sim treats a gap as a weak part.
#[allow(clippy::too_many_arguments)]
fn nano(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    drawing: Option<Res<Drawing>>,
    mut nano: ResMut<Nano>,
    mut drawn: Query<(&mut Transform, &mut Visibility), (With<Drawn>, Without<NanoCube>)>,
    mut beads: Query<(&mut Transform, &mut Visibility), (With<NanoCube>, Without<Drawn>)>,
) {
    let Some(drawing) = drawing else { return };
    let sim = &game.sim;
    let me = game.me;
    let t = time.elapsed_secs();
    let mut want: HashMap<u32, (sim::voxels::Grid, f32)> = HashMap::new();
    if let Some(b) = sim.body.get(me)
        && me < sim.crew.len()
    {
        let graft = sim.graft_progress(me);
        for n in &b.nodes {
            let Some(id) = sim.crew[me].f.parts.get(n.slot) else { continue };
            let key = id.0;
            let part = &sim.parts[id];
            let liquid = part.grid.skin.as_deref() == Some(NANO);
            let growing = graft
                .as_ref()
                .filter(|(_, nodes)| nodes.iter().any(|&i| b.nodes[i].slot == n.slot))
                .map(|(p, _)| *p);
            let Some(&e) = drawing.by_key.get(&key) else { continue };
            if let Ok((mut tf, mut vis)) = drawn.get_mut(e) {
                if liquid {
                    *vis = Visibility::Hidden;
                } else {
                    *vis = Visibility::Inherited;
                    if let Some(p) = growing {
                        tf.scale *= 0.05 + 0.95 * ease(p); // grows out of its coupling
                    }
                }
            }
            if liquid {
                want.insert(key, (part.grid.clone(), 1.0));
            } else if let Some(p) = growing {
                // the liquid it is grafted from, in the shape of the gap, thinning as the part grows
                let mut g = sim::kit::grid(n.kind, n.side, Maker::Envoy, &sim::voxels::fighter_grids(), b.plan);
                g.k = b.size();
                g.form = sim::kit::form(&sim::body::Build::PLAIN, n.kind, b.plan);
                want.insert(key, (g, 1.0 - ease(p)));
            }
        }
    }
    // beads for parts that stopped being liquid go
    let gone: Vec<u32> = nano.by_key.keys().filter(|k| !want.contains_key(k)).copied().collect();
    for k in gone {
        if let Some((list, _)) = nano.by_key.remove(&k) {
            for b in list {
                commands.entity(b.e).despawn();
            }
        }
    }
    let (mesh, glossy, glow) = (nano.mesh.clone(), nano.glossy.clone(), nano.glow.clone());
    for (key, (g, presence)) in want {
        let shape = (g.count, (g.k * 1000.0) as u32);
        if nano.by_key.get(&key).is_none_or(|(_, s)| *s != shape) {
            if let Some((list, _)) = nano.by_key.remove(&key) {
                for b in list {
                    commands.entity(b.e).despawn();
                }
            }
            let v = (sim::voxels::V * g.k) as f32;
            let mut list = Vec::new();
            let mut n = 0u32;
            // the limb's middle line: the core the liquid is pulled in to, along its longest side
            let bb = g.bounds();
            let mid = Vec3::new(bb.mid[0] as f32, bb.mid[1] as f32, bb.mid[2] as f32);
            let ax = (0..3).max_by(|&a, &b| bb.half[a].total_cmp(&bb.half[b])).unwrap_or(1);
            let long = [Vec3::X, Vec3::Y, Vec3::Z][ax];
            g.each(|x, y, z, _, _| {
                let c = Vec3::new(g.lx(x as f64) as f32, g.ly(y as f64) as f32, g.lz(z as f64) as f32);
                for j in 0..liquid::PER_CUBE {
                    let s = key.wrapping_mul(7919) ^ n.wrapping_mul(104_729) ^ j;
                    n += 1;
                    let r = |i: u32| hash(s.wrapping_add(i * 31));
                    let at = c + Vec3::new(r(1) - 0.5, r(2) - 0.5, r(3) - 0.5) * v * 0.8 - mid;
                    let along = long * at.dot(long);
                    let home = mid + along + (at - along) * liquid::SLIM;
                    let lit = r(4) < liquid::GLINT;
                    let e = commands
                        .spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(if lit { glow.clone() } else { glossy.clone() }),
                            Transform::from_scale(Vec3::ZERO),
                            Visibility::default(),
                            NanoCube,
                        ))
                        .id();
                    list.push(Bead {
                        e,
                        home,
                        ph: [r(5) * 6.28, r(6) * 6.28, r(7) * 6.28, r(8) * 6.28],
                        size: v * (0.75 + 0.5 * r(9)),
                        long,
                    });
                }
            });
            nano.by_key.insert(key, (list, shape));
        }
        let Some(&e) = drawing.by_key.get(&key) else { continue };
        let Ok((tf, _)) = drawn.get(e) else { continue };
        let (rot, at) = (tf.rotation, tf.translation);
        let v = (sim::voxels::V * g.k) as f32;
        let stir = 1.0 + 2.5 * (1.0 - presence);
        for b in &nano.by_key[&key].0 {
            let Ok((mut bt, mut vis)) = beads.get_mut(b.e) else { continue };
            let [a, c, d, f] = b.ph;
            // a slow, small wobble about the core and a slower ooze down the limb: a thick liquid metal, calm
            let wob = Vec3::new(
                (t * 1.3 + a).sin(),
                (t * 1.1 + c).sin(),
                (t * 1.7 + d).sin(),
            ) * liquid::WOBBLE
                * v
                * stir;
            let wob = wob - b.long * wob.dot(b.long);
            let ooze = b.long * ((t * 0.7 - b.home.dot(b.long) / v * 0.45 + f * 0.25).sin()) * 0.35 * v;
            bt.translation = rot * (b.home + wob + ooze) + at;
            bt.rotation = rot * Quat::from_axis_angle(b.long, (t * 0.4 + a).sin() * 0.3);
            let pulse = 0.92 + 0.08 * (t * 2.3 + c).sin();
            let w = b.size * liquid::WIDTH * pulse * presence.max(0.0);
            let l = b.size * liquid::LENGTH * presence.max(0.0);
            bt.scale = Vec3::splat(w) + b.long * (l - w);
            *vis = Visibility::Inherited;
        }
    }
}

// ---------------------------------------------------------------- the screen: the body panel, loot marks, the construction screen

const INK: egui::Color32 = egui::Color32::from_rgb(0x20, 0x22, 0x2e);
const BONE: egui::Color32 = egui::Color32::from_rgb(0xf3, 0xe9, 0xd2);
const NANO_C: egui::Color32 = egui::Color32::from_rgb(0x5a, 0x74, 0xff);
const RUST: egui::Color32 = egui::Color32::from_rgb(0xc0, 0x6a, 0x38);
const STEEL: egui::Color32 = egui::Color32::from_rgb(0xb8, 0xbc, 0xc4);
const GOOD: egui::Color32 = egui::Color32::from_rgb(0x7c, 0xe0, 0x6a);
const BAD: egui::Color32 = egui::Color32::from_rgb(0xe0, 0x5a, 0x4a);
const OVER: egui::Color32 = egui::Color32::from_rgb(0xf0, 0xa0, 0x30);

fn text(ui: &mut egui::Ui, s: impl Into<String>, size: f32, c: egui::Color32) {
    ui.add(egui::Label::new(egui::RichText::new(s.into()).size(size).color(c)).wrap_mode(egui::TextWrapMode::Extend));
}

/// The size each kind of part is drawn at on the diagram (metres at medium size).
fn box_of(kind: &str) -> (f32, f32) {
    match kind {
        "torso" => (0.5, 0.55),
        "pelvis" => (0.38, 0.16),
        "head" => (0.26, 0.26),
        "uarm" => (0.15, 0.42),
        "farm" => (0.14, 0.5),
        "thigh" => (0.17, 0.44),
        "shin" => (0.15, 0.42),
        "foot" => (0.2, 0.09),
        "hub" => (0.5, 0.14),
        "tracks" => (0.16, 0.6),
        "sleg" => (0.09, 0.4),
        "stip" => (0.08, 0.5),
        "tread" => (0.18, 0.3),
        "jet" => (0.1, 0.22),
        "plant" => (0.16, 0.13),
        "cell" => (0.09, 0.13),
        _ => (0.2, 0.2),
    }
}

fn piece_line(b: &Body, i: usize, t: &sim::body::Tune) -> String {
    let n = &b.nodes[i];
    match &n.fill {
        Fill::Liquid => format!("{}: nano-matter, weak (strength {:.2}), rebuilds itself", n.slot, t.liquid_strength),
        Fill::Part(p) => format!(
            "{}: {} {} {}part, strength {:.2}, holds {:.0}/{:.0} hits{}{}",
            n.slot,
            CLASS_NAME[p.class],
            match p.maker {
                Maker::Robot => "robot",
                Maker::Envoy => "own",
            },
            if p.build.name.is_empty() { String::new() } else { format!("{} ", p.build.name) },
            p.strength,
            p.hp.max(0.0),
            p.hp_max,
            if p.grafted { ", grafted" } else { "" },
            if b.oversized(i) { ", OVERSIZED" } else { "" }
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn screen(
    mut contexts: EguiContexts,
    mut game: ResMut<Game>,
    mut ui_state: ResMut<Screen>,
    time: Res<Time<Real>>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let g = &mut *game;
    let me = g.me;
    let Some(b) = g.sim.body.get(me).cloned() else {
        return Ok(());
    };
    let tune = g.sim.body.tune.clone();
    let now = time.elapsed_secs();
    let ppp = ctx.pixels_per_point();
    // ---- loose parts: a ring under each, the nearest in reach named
    let near = g.sim.loot_near(me);
    if let Some((cam, gt)) = cams.iter().filter(|(c, _)| c.is_active).max_by_key(|(c, _)| c.order) {
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("loot")));
        // the yard's row signs, on the floor at the start of each row
        for (w, label) in &g.sim.body.signs {
            if let Ok(s) = cam.world_to_viewport(gt, Vec3::new(w.x as f32, w.y as f32, w.z as f32)) {
                p.text(
                    egui::pos2(s.x / ppp, s.y / ppp),
                    egui::Align2::RIGHT_CENTER,
                    label,
                    egui::FontId::proportional(15.0),
                    OVER,
                );
            }
        }
        for (i, l) in g.sim.body.loot.iter().enumerate() {
            let w = g.sim.parts[l.pieces[0].2].mid();
            let Ok(s) = cam.world_to_viewport(gt, Vec3::new(w.x as f32, w.y as f32, w.z as f32)) else {
                continue;
            };
            let s = egui::pos2(s.x / ppp, s.y / ppp);
            let here = Some(i) == near;
            let c = match l.pieces[0].3.maker {
                Maker::Robot => RUST,
                Maker::Envoy => STEEL,
            };
            let r = if here { 16.0 + 3.0 * (now * 6.0).sin() } else { 9.0 };
            p.circle_stroke(s, r, egui::Stroke::new(if here { 3.0 } else { 1.5 }, if here { NANO_C } else { c }));
            if here {
                p.text(
                    s + egui::vec2(0.0, -26.0),
                    egui::Align2::CENTER_BOTTOM,
                    format!("H: take the {}", l.name()),
                    egui::FontId::proportional(17.0),
                    BONE,
                );
            }
        }
    }
    // ---- the body panel, bottom left above the weapons
    egui::Area::new(egui::Id::new("body"))
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(24.0, -120.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new().fill(INK.gamma_multiply(0.9)).inner_margin(8).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let e = b.effects(&tune);
                let gaps = b.nodes.iter().filter(|n| matches!(n.fill, Fill::Liquid)).count();
                text(
                    ui,
                    format!(
                        "{} {} bot {:.1} m · gaps {gaps} · oversized {}/{}",
                        CLASS_NAME[b.class], b.plan, b.height(), e.oversized, tune.oversized_max
                    ),
                    13.0,
                    BONE,
                );
                text(
                    ui,
                    format!("sword arm {:.2} · shield arm {:.2} · turning ×{:.2}", e.arm[1], e.arm[0], e.turn),
                    12.0,
                    BONE,
                );
                let (r, _) = ui.allocate_exact_size(egui::vec2(220.0, 6.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 0, egui::Color32::from_gray(50));
                let mut f = r;
                f.set_width(r.width() * b.power as f32);
                let low = b.power < tune.low_power;
                ui.painter().rect_filled(f, 0, if low { BAD } else { NANO_C });
                text(
                    ui,
                    format!(
                        "power {:.0}% of {:.2} · plant +{:.2}/s · draw {:.2}/s{}",
                        b.power * 100.0,
                        e.store,
                        e.regen,
                        e.draw,
                        if low { " · LOW: arms weaken" } else { "" }
                    ),
                    11.0,
                    BONE,
                );
                if b.plan == "flyer" {
                    let lift = g.sim.sizes(me).lift;
                    text(
                        ui,
                        format!(
                            "{} · lift {:.0}% · jets draw {:.2}/s up, +{:.2}/s per m/s{}",
                            if g.sim.flying(me) { "flying (Space up, C down)" } else { "walking (hold Space to fly)" },
                            lift * 100.0,
                            tune.lift_hover,
                            tune.lift_move,
                            if lift < 0.99 && g.sim.flying(me) { " · SINKING" } else { "" }
                        ),
                        11.0,
                        if lift < 0.99 && g.sim.flying(me) { BAD } else { BONE },
                    );
                }
                if let Some(gr) = &b.graft {
                    let k = (gr.t / gr.dur).min(1.0);
                    let (r, _) = ui.allocate_exact_size(egui::vec2(220.0, 8.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 0, egui::Color32::from_gray(50));
                    let mut f = r;
                    f.set_width(r.width() * k as f32);
                    ui.painter().rect_filled(f, 0, GOOD);
                    text(ui, "Grafting: open to hits", 12.0, OVER);
                }
                if let Some((s, at)) = &b.note
                    && g.sim.time - at < 5.0
                {
                    text(ui, s.clone(), 12.0, OVER);
                }
                text(ui, "H take a part · N next test rack · Y parts yard · T next bot type · R again", 10.0, egui::Color32::from_gray(150));
            });
        });
    // ---- the construction screen
    let Some(loot) = b.choosing.and_then(|id| g.sim.loot_by_id(id)).cloned() else {
        ui_state.hover = None;
        return Ok(());
    };
    let opts = g.sim.graft_options(me);
    let mut pick = None;
    let mut hover = None;
    egui::Area::new(egui::Id::new("construction"))
.anchor(egui::Align2::RIGHT_CENTER, egui::vec2(-24.0, 10.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(INK.gamma_multiply(0.94))
                .inner_margin(14)
                .stroke(egui::Stroke::new(1.0, NANO_C.gamma_multiply(0.5)))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    text(ui, format!("Graft the {}", loot.name()), 20.0, BONE);
                    let p0 = &loot.pieces[0].3;
                    text(
                        ui,
                        format!(
                            "{} segment{} · strength {:.2} · holds {:.0} hits · grafting takes {:.0} s, open to hits",
                            loot.pieces.len(),
                            if loot.pieces.len() == 1 { "" } else { "s" },
                            p0.strength * if p0.grafted { 1.0 } else { tune.graft_strength },
                            p0.hp_max * if p0.grafted { 1.0 } else { tune.graft_durability },
                            tune.graft_time
                        ),
                        13.0,
                        egui::Color32::from_gray(190),
                    );
                    // the body seen from behind, as you see it in the game: its left on the left
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(340.0, 330.0), egui::Sense::click());
                    let p = ui.painter_at(rect);
                    // the frame fills the view whatever its class; an oversized part shows bigger than the rest
                    let base = 1.0f32;
                    let px = 145.0f32;
                    let to = |x: f64, y: f64| {
                        egui::pos2(rect.center().x - x as f32 * px * base, rect.top() + (2.2 - y as f32) * px * base)
                    };
                    let mouse = resp.hover_pos();
                    // couplings: lines from each part to what it hangs on
                    for n in &b.nodes {
                        if let Some(pi) = n.parent {
                            let a = b.nodes[pi].at;
                            p.line_segment(
                                [to(a[0], a[1]), to(n.at[0], n.at[1])],
                                egui::Stroke::new(1.5, egui::Color32::from_gray(90)),
                            );
                        }
                    }
                    for (i, n) in b.nodes.iter().enumerate() {
                        let k = (b.scale(i) / b.size()) as f32;
                        let (w, h) = box_of(n.kind);
                        // a build's shape shows too: long and thin, short and thick
                        let bd = b.build(i);
                        let (w, h) = (w * k * bd.girth as f32, h * k * bd.len as f32);
                        let c = to(n.at[0], n.at[1] - (h / 2.0 / k * 0.9) as f64);
                        let r = egui::Rect::from_center_size(c, egui::vec2(w * px * base, h * px * base));
                        let opt = opts.iter().position(|(o, _)| *o == i);
                        if !b.open(i) {
                            // a battery socket past the torso's room: an empty outline
                            p.rect_stroke(r, 2, egui::Stroke::new(1.0, egui::Color32::from_gray(80)), egui::StrokeKind::Inside);
                            continue;
                        }
                        match &n.fill {
                            Fill::Liquid => {
                                // nano-matter: a shimmer of little squares
                                p.rect_filled(r, 3, NANO_C.gamma_multiply(0.18));
                                let s = 5.0;
                                let (cols, rows) = ((r.width() / s) as i32, (r.height() / s) as i32);
                                for yy in 0..rows {
                                    for xx in 0..cols {
                                        let wv = ((now * 2.0 + xx as f32 * 0.9 + yy as f32 * 0.6).sin() * 0.5 + 0.5) * 0.8;
                                        let q = egui::Rect::from_min_size(
                                            r.min + egui::vec2(xx as f32 * s + 0.5, yy as f32 * s + 0.5),
                                            egui::vec2(s - 1.5, s - 1.5),
                                        );
                                        p.rect_filled(q, 0, NANO_C.gamma_multiply(0.25 + wv));
                                    }
                                }
                            }
                            Fill::Part(pc) => {
                                let fill = match pc.maker {
                                    Maker::Robot => RUST,
                                    Maker::Envoy => STEEL,
                                };
                                p.rect_filled(r, 3, fill.gamma_multiply(0.85));
                            }
                        }
                        if b.oversized(i) {
                            p.rect_stroke(r, 3, egui::Stroke::new(2.5, OVER), egui::StrokeKind::Outside);
                        }
                        if let Some(o) = opt {
                            let ok = opts[o].1.is_ok();
                            let pulse = 0.6 + 0.4 * (now * 5.0).sin().abs();
                            let col = if ok { GOOD.gamma_multiply(pulse) } else { BAD.gamma_multiply(0.8) };
                            p.rect_stroke(r.expand(4.0), 4, egui::Stroke::new(2.5, col), egui::StrokeKind::Outside);
                            let badge = egui::pos2(r.left() - 16.0 * n.side.signum() as f32 - 6.0, r.top());
                            p.circle_filled(badge, 11.0, if ok { GOOD } else { BAD });
                            p.text(badge, egui::Align2::CENTER_CENTER, format!("{}", o + 1), egui::FontId::proportional(14.0), INK);
                        }
                        if mouse.is_some_and(|m| r.expand(4.0).contains(m)) {
                            hover = Some(i);
                            if resp.clicked() && opt.is_some() {
                                pick = Some(i);
                            }
                        }
                    }
                    // what the chosen coupling would do
                    let show = hover.or(ui_state.hover).or(opts.iter().find(|(_, r)| r.is_ok()).map(|(i, _)| *i));
                    if let Some(i) = show {
                        text(ui, piece_line(&b, i, &tune), 13.0, BONE);
                        match opts.iter().find(|(o, _)| *o == i).map(|(_, r)| r) {
                            Some(Ok(into)) => {
                                let after = b.with(&loot, into, &tune);
                                let (e0, e1) = (b.effects(&tune), after.effects(&tune));
                                let side = if b.nodes[i].side > 0.0 { 0 } else { 1 };
                                let arm = if side == 1 { "sword arm" } else { "shield arm" };
                                let mut lines = vec![];
                                if b.nodes[i].job == sim::body::Job::Arm {
                                    lines.push(format!("{arm} strength {:.2} to {:.2}", e0.arm[side], e1.arm[side]));
                                    lines.push(format!("{arm} reach {:.0}% to {:.0}%", e0.reach[side] * 100.0, e1.reach[side] * 100.0));
                                } else {
                                    lines.push(format!(
                                        "legs {:.0}% / {:.0}% to {:.0}% / {:.0}% (left / right)",
                                        e0.leg[0] * 100.0,
                                        e0.leg[1] * 100.0,
                                        e1.leg[0] * 100.0,
                                        e1.leg[1] * 100.0
                                    ));
                                }
                                lines.push(format!(
                                    "turning ×{:.2} to ×{:.2}   power draw {:.2} to {:.2}/s",
                                    e0.turn, e1.turn, e0.draw, e1.draw
                                ));
                                if after.oversized(i) {
                                    lines.push("OVERSIZED: lopsided, slower turning, comes off more easily".into());
                                }
                                if into.iter().any(|&n| matches!(b.nodes[n].fill, Fill::Part(_))) {
                                    lines.push("the part there now drops to the floor".into());
                                }
                                for l in lines {
                                    text(ui, l, 14.0, GOOD);
                                }
                                text(ui, "click it or press its number", 12.0, egui::Color32::from_gray(150));
                            }
                            Some(Err(why)) => text(ui, format!("Will not couple: {why}"), 14.0, BAD),
                            None => text(ui, "this part does not couple here", 13.0, egui::Color32::from_gray(150)),
                        }
                    }
                    text(ui, "H or Esc: leave it", 12.0, egui::Color32::from_gray(150));
                });
        });
    if hover.is_some() {
        ui_state.hover = hover;
    }
    if pick.is_some() {
        ui_state.pick = pick;
    }
    Ok(())
}

// ---------------------------------------------------------------- --shots: a scripted run through a graft

/// Walks to the nearest robot, cuts until a limb lies whole, takes it into the sword-arm gap, then drops the test
/// rack and grafts a whole leg; pictures along the way.
fn script(mut game: ResMut<Game>, mut screen: ResMut<Screen>, mut stage: Local<u32>, mut since: Local<f64>) {
    let g = &mut *game;
    let me = g.me;
    if g.sim.body.get(me).is_none() || me >= g.sim.crew.len() {
        return;
    }
    let t = g.sim.time;
    let pos = g.sim.crew[me].f.pos;
    let h = &mut g.held[me];
    h.wish = V3::ZERO;
    h.lmb = false;
    screen.burst = false;
    let near = g.sim.mobs.alive().min_by(|a, b| a.pos.distance_to(pos).total_cmp(&b.pos.distance_to(pos))).map(|z| z.pos);
    match *stage {
        0 => {
            // fight: walk at the nearest robot and cut
            if let Some(i) = g.sim.loot_near(me).or_else(|| (!g.sim.body.loot.is_empty()).then_some(0)) {
                let lp = g.sim.parts[g.sim.body.loot[i].pieces[0].2].mid();
                let to = (lp - pos).set_y(0.0);
                if to.length() > 0.9 {
                    h.wish = to.normalize();
                    h.aim = lp.set_y(0.0);
                } else {
                    g.sim.open_graft(me, g.sim.loot_near(me).unwrap_or(i));
                    *stage = 1;
                    *since = t;
                }
                return;
            }
            let z = g.sim.mobs.alive().min_by(|a, b| a.pos.distance_to(pos).total_cmp(&b.pos.distance_to(pos))).map(|z| z.pos);
            if let Some(zp) = z {
                let to = (zp - pos).set_y(0.0);
                h.aim = zp.set_y(0.0);
                if to.length() > 1.6 {
                    h.wish = to.normalize();
                }
                if to.length() < 2.6 {
                    h.lmb = true;
                    g.sim.bind(me);
                    let mode = g.sim.crew[me].f.mode;
                    if mode == "recover" || mode == "guard" {
                        g.drivers[me].press(&mut g.sim, "attack", Some(false));
                    }
                }
            }
            if t > 40.0 {
                // no luck cutting one off whole: take one off by hand so the rest of the run still shows
                let z = g.sim.mobs.live.iter().copied().find(|&z| g.sim.mobs.get(z).alive);
                if let Some(z) = z {
                    g.sim.sever_mob(z, "farmL", V3::new(1.0, 0.0, 0.0));
                }
            }
        }
        1 => {
            // the construction screen is open: choose the sword-arm gap after a moment
            if t - *since > 0.6 {
                let gap = g.sim.body.get(me).unwrap().slot("farmR").unwrap();
                screen.pick = Some(gap);
                *stage = 2;
                *since = t;
            }
        }
        2 => {
            if g.sim.body.get(me).unwrap().graft.is_none() && t - *since > 0.5 {
                *stage = 3;
                *since = t;
            }
        }
        3 => {
            // swing the grafted arm a few times: sword and shield, light cuts crossing in front
            if let Some(zp) = near {
                h.aim = zp.set_y(0.0);
            }
            if t - *since < 2.5 {
                screen.burst = true;
                h.lmb = true;
                g.sim.bind(me);
                let mode = g.sim.crew[me].f.mode;
                if mode == "recover" || mode == "guard" {
                    g.drivers[me].press(&mut g.sim, "attack", Some(false));
                }
            } else {
                *stage = 30;
                *since = t;
            }
        }
        30 => {
            // the thrust, twice
            if let Some(zp) = near {
                h.aim = zp.set_y(0.0);
            }
            if t - *since < 2.0 {
                screen.burst = true;
                g.sim.bind(me);
                let mode = g.sim.crew[me].f.mode;
                if (mode == "recover" || mode == "guard") && g.sim.crew[me].f.t > 0.25 {
                    g.drivers[me].press(&mut g.sim, "thrust", Some(false));
                }
            } else {
                g.sim.drop_test_parts(me);
                *stage = 4;
                *since = t;
            }
        }
        4 => {
            if t - *since > 1.5 {
                let i = g.sim.body.loot.iter().position(|l| l.pieces[0].0 == "thigh" && l.pieces[0].3.class == 1 && l.pieces[0].3.maker == Maker::Robot);
                if let Some(i) = i {
                    let lp = g.sim.parts[g.sim.body.loot[i].pieces[0].2].mid();
                    let to = (lp - pos).set_y(0.0);
                    if to.length() > 0.9 {
                        h.wish = to.normalize();
                        h.aim = lp.set_y(0.0);
                    } else {
                        g.sim.open_graft(me, i);
                        *stage = 5;
                        *since = t;
                    }
                }
            }
        }
        5 => {
            if t - *since > 0.6 {
                // a medium leg will not couple while the arm is the one oversized part: the screen says so
                let th = g.sim.body.get(me).unwrap().slot("thighL").unwrap();
                screen.pick = Some(th);
                *stage = 6;
                *since = t;
            }
        }
        6 => {
            if t - *since > 1.0 {
                g.sim.close_graft(me);
                *stage = 7;
                *since = t;
            }
        }
        7 => {
            // a small robot shin is not oversized on a small frame: it fills the shin gap
            let i = g.sim.body.loot.iter().position(|l| l.pieces[0].0 == "shin" && l.pieces[0].3.class == 0 && l.pieces[0].3.maker == Maker::Robot);
            if let Some(i) = i {
                let lp = g.sim.parts[g.sim.body.loot[i].pieces[0].2].mid();
                let to = (lp - pos).set_y(0.0);
                if to.length() > 0.9 {
                    h.wish = to.normalize();
                    h.aim = lp.set_y(0.0);
                } else if g.sim.open_graft(me, i) {
                    *stage = 8;
                    *since = t;
                }
            } else {
                *stage = 10;
            }
        }
        8 => {
            if t - *since > 0.6 {
                let sh = g.sim.body.get(me).unwrap().slot("shinL").unwrap();
                screen.pick = Some(sh);
                *stage = 9;
                *since = t;
            }
        }
        9 => {
            if g.sim.body.get(me).unwrap().graft.is_none() {
                g.sim.drop_test_parts(me); // the builds rack
                *stage = 11;
                *since = t;
            }
        }
        11 => {
            // a long robot forearm in place of the oversized one
            if t - *since < 1.5 {
                return;
            }
            let i = g.sim.body.loot.iter().position(|l| {
                l.pieces.len() == 1 && l.pieces[0].0 == "farm" && l.pieces[0].3.class == 0 && l.pieces[0].3.build.name == "long"
            });
            if let Some(i) = i {
                let lp = g.sim.parts[g.sim.body.loot[i].pieces[0].2].mid();
                let to = (lp - pos).set_y(0.0);
                if to.length() > 0.9 {
                    h.wish = to.normalize();
                    h.aim = lp.set_y(0.0);
                } else if g.sim.open_graft(me, i) {
                    *stage = 12;
                    *since = t;
                }
            } else {
                *stage = 14;
            }
        }
        12 => {
            if t - *since > 0.6 {
                screen.pick = g.sim.body.get(me).unwrap().slot("farmR");
                *stage = 13;
                *since = t;
            }
        }
        13 => {
            if g.sim.body.get(me).unwrap().graft.is_none() {
                g.sim.drop_test_parts(me); // the wrecks rack
                *stage = 14;
                *since = t;
            }
        }
        14 => {
            // the long arm's cuts, then walk
            if let Some(zp) = near {
                h.aim = zp.set_y(0.0);
            }
            if t - *since < 2.0 {
                screen.burst = true;
                h.lmb = true;
                g.sim.bind(me);
                let mode = g.sim.crew[me].f.mode;
                if mode == "recover" || mode == "guard" {
                    g.drivers[me].press(&mut g.sim, "attack", Some(false));
                }
            } else {
                *stage = 10;
                *since = t;
            }
        }
        _ => {
            // walk about to show the gait
            let a = (t - *since) * 0.6;
            h.wish = V3::new(a.cos(), 0.0, a.sin());
            h.aim = pos.add_scaled(h.wish, 4.0);
        }
    }
}

#[derive(Default)]
struct Shots {
    frames: u32,
    n: usize,
    waiting: bool,
    done: Arc<AtomicBool>,
    last: f64,
    seen_stage: u32,
    /// the frame a picture is due (a few frames after a change, so the screen has drawn it)
    due: u32,
    /// frames the game ran (not paused for a picture)
    ran: u32,
}

/// A picture every few seconds of the run and at each change in the body; quits after the walk.
fn shots(
    mut commands: Commands,
    args: Res<Args>,
    screen: Res<Screen>,
    mut game: ResMut<Game>,
    mut st: Local<Shots>,
    mut exit: MessageWriter<AppExit>,
) {
    let dir = args.shots.clone().unwrap();
    st.frames += 1;
    if st.frames < 200 {
        game.paused = true;
        return;
    }
    if st.frames == 200 {
        game.paused = false;
        return;
    }
    if st.waiting {
        game.paused = true;
        if st.done.load(Ordering::SeqCst) {
            st.done.store(false, Ordering::SeqCst);
            st.waiting = false;
            game.paused = false;
        }
        return;
    }
    st.ran += 1;
    let t = game.sim.time;
    let me = game.me;
    let b = game.sim.body.get(me);
    let stage = (b.is_some_and(|b| b.choosing.is_some()) as u32)
        | ((b.is_some_and(|b| b.graft.is_some()) as u32) << 1)
        | ((b.map_or(0, |b| b.n_oversized()) as u32) << 2);
    let half = b.and_then(|b| b.graft.as_ref()).is_some_and(|g| g.t / g.dur > 0.5) as u32;
    let stage = stage | (half << 8);
    if stage != st.seen_stage {
        st.seen_stage = stage;
        st.due = st.frames + 8;
    }
    if st.frames == st.due || t - st.last > 5.0 || (screen.burst && st.ran % 4 == 0) {
        st.last = t;
        st.n += 1;
        let path = dir.join(format!("graft-{:02}-t{:.0}.png", st.n, t));
        let flag = st.done.clone();
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path))
            .observe(move |_: On<ScreenshotCaptured>| {
                flag.store(true, Ordering::SeqCst);
            });
        st.waiting = true;
        game.paused = true;
    }
    if t > 110.0 || st.n > 260 {
        if let Some(b) = game.sim.body.get(me) {
            let lines: Vec<String> = (0..b.nodes.len()).map(|i| piece_line(b, i, &game.sim.body.tune)).collect();
            std::fs::write(dir.join("graft-body.txt"), lines.join("\n") + "\n").ok();
        }
        exit.write(AppExit::Success);
    }
}
