//! The ship's rooms, conduits, systems overlay and the page around the fight, without the world view: a stand-in
//! fighter (a bone post) walks the ship under a fixed camera like the game's (high, tilted, looking in from one
//! corner), the tuning panel open.
//!
//!   cargo run -p game --example ui                              play: WASD, mouse, O, Tab, K, G, R, ... ([ and ] turn)
//!   cargo run -p game --example ui -- --map arena               the old open disc (no rooms: the page only)
//!   cargo run -p game --example ui -- --shots <dir>             fixed views saved as PNGs with frame times, then exit
use std::path::PathBuf;

use bevy::light::CascadeShadowConfigBuilder;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::PresentMode;
use game::play::{Game, Play, conduits, input, overlay, ship, ui};
use sim::math::V3;

#[derive(Resource, Clone)]
struct Args {
    shots: Option<PathBuf>,
}

/// The example's own camera: where it looks and from which turn (the game's camera belongs to the view).
#[derive(Resource)]
struct Eye {
    focus: Vec3,
    turn: f32,
    zoom: f32,
    /// follow the fighter
    follow: bool,
}

/// Wall-clock time spent stepping the sim, for the frame report.
#[derive(Resource, Default)]
struct StepTime {
    ms: f64,
    frames: u32,
    /// the ship's, conduits' and overlay's own systems (Play::Draw), every frame
    draw_ms: f64,
    draw_frames: u32,
    start: Option<std::time::Instant>,
}

#[derive(Component)]
struct Stand;
#[derive(Component)]
struct AimMark;

fn main() -> AppExit {
    let args: Vec<String> = std::env::args().collect();
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let shots = arg("--shots").map(PathBuf::from);
    if let Some(dir) = &shots {
        std::fs::create_dir_all(dir).expect("make the shots folder");
    }
    let mut cfg = input::play_cfg();
    if let Some(m) = arg("--map") {
        cfg.map = m;
        if cfg.map != "ship" {
            cfg.mobs = 0;
        }
    }
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "VoxelClash: ship and page".into(),
            resolution: bevy::window::WindowResolution::new(1600, 900).with_scale_factor_override(1.0),
            present_mode: if shots.is_some() {
                PresentMode::AutoNoVsync
            } else {
                PresentMode::AutoVsync
            },
            ..default()
        }),
        ..default()
    }))
    .insert_resource(ClearColor(ship::paint::color(ship::paint::hexn(ship::SHIP_SKY))))
    .insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.85, 0.9, 1.0),
        brightness: 700.0,
        ..default()
    })
    .insert_resource(Game::new(cfg))
    .insert_resource(Args { shots: shots.clone() })
    .init_resource::<StepTime>()
    .insert_resource(Eye {
        focus: Vec3::new(0.0, 2.1, 0.0),
        turn: 0.62,
        zoom: 27.0,
        follow: true,
    })
    .configure_sets(Update, (Play::Input, Play::Step, Play::Sync, Play::Draw).chain())
    .add_plugins((
        ship::ShipPlugin,
        conduits::ConduitsPlugin,
        overlay::OverlayPlugin,
        input::InputPlugin,
        ui::UiPlugin,
    ))
    .add_systems(Startup, setup)
    .add_systems(Update, step.in_set(Play::Step))
    .add_systems(Update, (look, stand).in_set(Play::Sync))
    .add_systems(Update, draw_start.after(Play::Sync).before(Play::Draw))
    .add_systems(Update, draw_end.after(Play::Draw));
    if shots.is_some() {
        app.add_systems(Update, take_shots.after(Play::Draw));
    }
    app.run()
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut panels: ResMut<ui::Panels>,
) {
    panels.tuning = true;
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 26f32.to_radians(),
            near: 1.0,
            far: 120.0,
            ..default()
        }),
        Transform::from_xyz(10.0, 20.0, 15.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // the sun from the upper left, following the focus (view.js)
    commands.spawn((
        DirectionalLight {
            illuminance: 9000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            maximum_distance: 80.0,
            first_cascade_far_bound: 30.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-17.0, 26.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // the stand-in fighter, and where the mouse aims
    commands.spawn((
        Stand,
        Mesh3d(meshes.add(Capsule3d::new(0.35, 1.1))),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: Color::srgb_u8(0xf3, 0xe9, 0xd2),
            ..default()
        })),
        Transform::from_xyz(0.0, 0.9, 0.0),
    ));
    commands.spawn((
        AimMark,
        Mesh3d(meshes.add(Cylinder::new(0.18, 0.02))),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: Color::srgb_u8(0xd8, 0xb4, 0x5e),
            unlit: true,
            ..default()
        })),
        Transform::from_xyz(0.0, 0.62, 0.0),
    ));
}

/// The fixed steps owed since the last frame, as play/mod.rs does them.
fn step(time: Res<Time>, mut game: ResMut<Game>, mut spent: ResMut<StepTime>) {
    let t0 = std::time::Instant::now();
    if game.paused {
        return;
    }
    spent.frames += 1;
    let g = &mut *game;
    g.owed = (g.owed + time.delta_secs_f64() * g.speed).min(sim::core::DT * 8.0);
    while g.owed >= sim::core::DT {
        g.owed -= sim::core::DT;
        for c in 0..g.sim.crew.len() {
            g.sim.bind(c);
            g.drivers[c].steer(&mut g.sim, &g.held[c]);
        }
        g.sim.bind(g.me);
        g.sim.step();
    }
    spent.ms += t0.elapsed().as_secs_f64() * 1000.0;
}

fn draw_start(mut spent: ResMut<StepTime>) {
    spent.start = Some(std::time::Instant::now());
}
fn draw_end(mut spent: ResMut<StepTime>) {
    if let Some(t) = spent.start.take() {
        spent.draw_ms += t.elapsed().as_secs_f64() * 1000.0;
        spent.draw_frames += 1;
    }
}

/// The camera: high and tilted (pitch 0.74, field of view 26 degrees), following the fighter.
fn look(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    game: Res<Game>,
    mut eye: ResMut<Eye>,
    mut cam: Query<&mut Transform, With<Camera3d>>,
    mut sun: Query<&mut Transform, (With<DirectionalLight>, Without<Camera3d>)>,
) {
    let dt = time.delta_secs();
    if keys.pressed(KeyCode::BracketLeft) {
        eye.turn += dt;
    }
    if keys.pressed(KeyCode::BracketRight) {
        eye.turn -= dt;
    }
    if eye.follow
        && let Some(c) = game.sim.crew.get(game.me)
    {
        let want = Vec3::new(c.f.pos.x as f32, 2.1 + c.f.gy as f32, c.f.pos.z as f32);
        let k = 1.0 - (-dt * 4.0).exp();
        eye.focus = eye.focus.lerp(want, k);
    }
    let pitch = 0.74f32;
    let d = eye.zoom;
    let at = eye.focus
        + Vec3::new(
            eye.turn.sin() * pitch.cos() * d,
            pitch.sin() * d,
            eye.turn.cos() * pitch.cos() * d,
        );
    for mut t in &mut cam {
        *t = Transform::from_translation(at).looking_at(eye.focus, Vec3::Y);
    }
    for mut t in &mut sun {
        *t = Transform::from_translation(eye.focus + Vec3::new(-17.0, 26.0, 7.0)).looking_at(eye.focus, Vec3::Y);
    }
}

/// The stand-in fighter and the aim mark.
fn stand(
    game: Res<Game>,
    mut q: Query<&mut Transform, (With<Stand>, Without<AimMark>)>,
    mut a: Query<&mut Transform, (With<AimMark>, Without<Stand>)>,
) {
    let Some(c) = game.sim.crew.get(game.me) else { return };
    for mut t in &mut q {
        t.translation = Vec3::new(c.f.pos.x as f32, c.f.gy as f32 + 0.9, c.f.pos.z as f32);
    }
    let aim = game.held[game.me].aim;
    for mut t in &mut a {
        t.translation = Vec3::new(aim.x as f32, aim.y as f32 + 0.02, aim.z as f32);
    }
}

// ---------------------------------------------------------------- shots

/// One fixed view: its name, where the camera looks (x, z on the floor), from which turn, how far, whether the flow
/// overlay is on, and what is done to the ship first.
struct View {
    name: &'static str,
    focus: (f32, f32),
    turn: f32,
    zoom: f32,
    flows: bool,
    act: Act,
}

#[derive(Clone, Copy, PartialEq)]
enum Act {
    None,
    /// break the breaker: the reactor room's chamber goes dark, doors held by it open
    Breaker,
    /// break the pump and hit the reactor's shield
    Pump,
}

fn views() -> Vec<View> {
    vec![
        View {
            name: "bay",
            focus: (0.0, 0.0),
            turn: 0.62,
            zoom: 27.0,
            flows: false,
            act: Act::None,
        },
        View {
            name: "bay-flows",
            focus: (0.0, 0.0),
            turn: 0.62,
            zoom: 27.0,
            flows: true,
            act: Act::None,
        },
        View {
            name: "reactor",
            focus: (-2.0, -22.0),
            turn: 0.62,
            zoom: 40.0,
            flows: false,
            act: Act::None,
        },
        View {
            name: "reactor-flows",
            focus: (-2.0, -22.0),
            turn: 0.62,
            zoom: 40.0,
            flows: true,
            act: Act::None,
        },
        View {
            name: "hold",
            focus: (20.0, 20.0),
            turn: 0.62,
            zoom: 36.0,
            flows: false,
            act: Act::None,
        },
        View {
            name: "shaft",
            focus: (11.0, 2.0),
            turn: -0.8,
            zoom: 30.0,
            flows: false,
            act: Act::None,
        },
        View {
            name: "pump-broken",
            focus: (-4.0, -22.0),
            turn: 0.62,
            zoom: 34.0,
            flows: true,
            act: Act::Pump,
        },
        View {
            name: "breaker-broken",
            focus: (-4.0, -22.0),
            turn: 0.62,
            zoom: 34.0,
            flows: false,
            act: Act::Breaker,
        },
    ]
}

#[derive(Default)]
struct ShotState {
    index: usize,
    frames: u32,
    times: Vec<f32>,
    waiting: bool,
    report: Vec<String>,
    done: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

/// Frames before the first view (pipelines compile, the systems settle) and before each later one.
const WARMUP: u32 = 360;
const SETTLE: u32 = 150;

#[allow(clippy::too_many_arguments)]
fn take_shots(
    mut commands: Commands,
    args: Res<Args>,
    time: Res<Time<Real>>,
    mut state: Local<ShotState>,
    mut game: ResMut<Game>,
    mut eye: ResMut<Eye>,
    mut flows: ResMut<overlay::Flows>,
    mut spent: ResMut<StepTime>,
    mut exit: MessageWriter<AppExit>,
) {
    let dir = args.shots.clone().unwrap();
    let list = views();
    if state.waiting {
        if state.done.load(std::sync::atomic::Ordering::SeqCst) {
            state.done.store(false, std::sync::atomic::Ordering::SeqCst);
            state.waiting = false;
            state.index += 1;
            state.frames = 0;
            state.times.clear();
        }
        return;
    }
    if state.index >= list.len() {
        let text = state.report.join("\n") + "\n";
        std::fs::write(dir.join("ui-fps.txt"), &text).ok();
        println!("{text}");
        exit.write(AppExit::Success);
        state.waiting = true;
        return;
    }
    let v = &list[state.index];
    let in_ship = game.sim.map.is_some();
    if state.frames == 0 {
        *spent = StepTime::default();
        eye.follow = false;
        eye.turn = v.turn;
        eye.zoom = v.zoom;
        flows.on = v.flows;
        if in_ship {
            eye.focus = Vec3::new(v.focus.0, 2.1, v.focus.1);
        }
        let g = &mut *game;
        match v.act {
            Act::Breaker => {
                if let Some(s) = g.sim.systems.as_mut() {
                    s.damage("breaker", 1e6);
                }
            }
            Act::Pump => {
                if let Some(s) = g.sim.systems.as_mut() {
                    s.damage("pump", 1e6);
                    s.damage("reactor", 50.0);
                    s.damage("fabricator", 20.0);
                }
            }
            Act::None => {}
        }
    }
    // the cutaway follows the fighter: stand it (not stepped while the picture settles) where the camera looks
    let g = &mut *game;
    let me = g.me;
    let settling = state.frames + 70 > if state.index == 0 { WARMUP } else { SETTLE };
    g.paused = settling;
    if in_ship && g.paused {
        g.sim.crew[me].f.pos = V3::new(v.focus.0 as f64, 0.0, v.focus.1 as f64);
    }
    state.frames += 1;
    let wait = if state.index == 0 { WARMUP } else { SETTLE };
    if state.frames + 60 > wait {
        state.times.push(time.delta_secs());
    }
    if state.frames >= wait {
        let n = state.times.len().max(1) as f32;
        let mean = state.times.iter().sum::<f32>() / n;
        let mut sorted = state.times.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
        let line = format!(
            "ui-{}: {:.1} fps mean ({:.2} ms), median {:.2} ms, drawing only (paused); the views' own systems {:.2} ms a frame; before that the sim stepped {:.2} ms a frame",
            v.name,
            1.0 / mean,
            mean * 1000.0,
            median * 1000.0,
            spent.draw_ms / spent.draw_frames.max(1) as f64,
            spent.ms / spent.frames.max(1) as f64
        );
        println!("{line}");
        state.report.push(line);
        let path = dir.join(format!("ui-{}.png", v.name));
        let flag = state.done.clone();
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path))
            .observe(move |_: On<ScreenshotCaptured>| {
                flag.store(true, std::sync::atomic::Ordering::SeqCst);
            });
        state.waiting = true;
    }
}
