//! The place viewer: `--place hall` or `--place deep` opens a place with a free camera (WASD to move, Q and E down and
//! up, Shift faster, right or middle mouse drag to look), the real fighter (dressed voxels) on the terrace for scale,
//! and the hall's lighting. `--shots <dir>` renders fixed cameras, saves a PNG of each, writes the frame times, then exits.

use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    camera::{Exposure, Hdr},
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::AccumulatedMouseMotion,
    light::VolumetricFog,
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel, ScreenSpaceReflections},
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use std::path::PathBuf;

use crate::hall::{self, Place, env::EnvCube, haze::Haze, look};
use crate::voxels::{Look, VoxelPart, VoxelsPlugin, bend_arm, shape};
use sim::voxels::fighter_grids;

/// What the command line asked for.
#[derive(Resource, Clone, Debug)]
pub struct ViewerArgs {
    pub place: Place,
    pub shots: Option<PathBuf>,
    pub tonemap: Tonemapping,
    /// only these shots (by name), or all
    pub only: Vec<String>,
    /// features turned off, to measure what each costs: bloom, taa, ssao, ssr, fog, haze, shadows, spotshadows
    pub off: Vec<String>,
    /// --burst N: after each view settles, N consecutive frames with the camera still and N more drifting slowly
    /// sideways, saved as {place}-{view}-b{k}.png, to find flicker by diffing them
    pub burst: u32,
}

pub struct ViewerPlugin;

impl Plugin for ViewerPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<VoxelsPlugin>() {
            app.add_plugins(VoxelsPlugin);
        }
        app.add_systems(Startup, (spawn_camera, spawn_figure))
            .add_systems(Update, fly_camera.run_if(|a: Res<ViewerArgs>| a.shots.is_none()))
            .add_systems(Update, take_shots.run_if(|a: Res<ViewerArgs>| a.shots.is_some()))
            .add_systems(Update, report_fps.run_if(|a: Res<ViewerArgs>| a.shots.is_none()));
    }
}

#[derive(Component)]
pub struct ViewCamera {
    yaw: f32,
    pitch: f32,
}

/// The figure's feet: where a fighter starts in the place.
fn figure_at(place: Place) -> Vec3 {
    let s = match place {
        Place::Hall => sim::places::hall::start(),
        Place::Deep => sim::places::deep::start(),
    };
    Vec3::new(s.x as f32, 0.0, s.z as f32)
}

fn spawn_camera(mut commands: Commands, args: Res<ViewerArgs>, env: Res<EnvCube>) {
    let high = hall::srgb(look::FOG_HIGH);
    let feet = figure_at(args.place);
    let (tf, fov) = match args.place {
        Place::Hall => shot_list(Place::Hall)
            .into_iter()
            .find(|s| s.0 == "start")
            .map(|s| (s.1, s.2))
            .unwrap_or_else(|| eye_view(args.place, feet)),
        Place::Deep => eye_view(args.place, feet),
    };
    let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
    let on = |name: &str| !args.off.iter().any(|o| o == name);
    let mut e = commands.spawn((
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(Color::from(high)),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov,
            near: 0.1,
            far: 4000.0,
            ..default()
        }),
        tf,
        Hdr,
        Msaa::Off,
        args.tonemap,
        Exposure {
            ev100: hall::look::EV100,
        },
        ViewCamera { yaw, pitch },
        hall::view_layers(),
    ));
    if on("env") {
        e.insert((hall::env::env_light(&env), hall::env::UsesHallEnv));
    }
    if on("bloom") {
        // as the JS's bloom: only what is brighter than white (in the JS's terms, so times the lift) glows
        e.insert(Bloom {
            intensity: 0.35,
            prefilter: BloomPrefilter {
                threshold: hall::look::LIFT,
                threshold_softness: 0.3,
            },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        });
    }
    if on("taa") {
        e.insert(TemporalAntiAliasing::default());
    }
    if on("ssao") {
        e.insert(ScreenSpaceAmbientOcclusion {
            quality_level: ScreenSpaceAmbientOcclusionQualityLevel::High,
            radius: 1.2,
            ..default()
        });
    }
    // the great hall has no surface smooth enough for screen-space reflections (as play::view::scene)
    if on("ssr") && args.place != Place::Hall {
        e.insert(ScreenSpaceReflections {
            min_perceptual_roughness: 0.0..0.05,
            max_perceptual_roughness: 0.12..0.24,
            thickness: 0.6,
            linear_steps: 16,
            linear_march_exponent: 1.5,
            bisection_steps: 4,
            use_secant: true,
            edge_fadeout: 0.0..0.12,
        });
    } else {
        e.insert((
            bevy::core_pipeline::prepass::DepthPrepass,
            bevy::core_pipeline::prepass::DeferredPrepass,
        ));
    }
    if on("fog") {
        e.insert(VolumetricFog {
            ambient_intensity: 0.0,
            step_count: 48,
            jitter: 2.0,
            ..default()
        });
    }
    if on("haze") {
        e.insert(Haze::hall());
    }
}

/// Two-bone reach (src/math.js knee): the middle joint and the reachable end.
fn knee(a: Vec3, b: Vec3, l1: f32, l2: f32, pole: Vec3) -> (Vec3, Vec3) {
    let mut d = b - a;
    let mut l = d.length();
    d /= l;
    let end = if l > (l1 + l2) * 0.999 {
        a + d * (l1 + l2) * 0.999
    } else {
        b
    };
    l = l.clamp((l1 - l2).abs() + 0.01, (l1 + l2) * 0.999);
    let c = (l1 * l1 + l * l - l2 * l2) / (2.0 * l);
    let h = (l1 * l1 - c * c).max(0.0).sqrt();
    let mut n = pole - d * pole.dot(d);
    if n.length_squared() < 1e-6 {
        n = Vec3::Z;
    }
    (a + d * c + n.normalize() * h, end)
}

/// A rotation whose +y is `y` and whose +z leans to `z` (src/math.js frame).
fn frame(y: Vec3, z: Vec3) -> Quat {
    let y = y.normalize();
    let x = y.cross(z).normalize();
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

/// The fighter's parts standing at ease, as poseFighter places them (facing +z, +x its left), feet on y = 0 (as the
/// models example poses it).
fn pose_fighter() -> std::collections::HashMap<String, Transform> {
    let hip = Vec3::new(0.0, 1.15, 0.0);
    let waist = hip + Vec3::Y * 0.16;
    let neck = waist + Vec3::Y * 0.71;
    let mut out = std::collections::HashMap::new();
    out.insert("pelvis".to_string(), Transform::from_translation(hip));
    out.insert("torso".to_string(), Transform::from_translation(waist));
    out.insert("head".to_string(), Transform::from_translation(neck));
    for s in [1.0f32, -1.0] {
        let n = if s > 0.0 { "L" } else { "R" };
        let sh = waist + Vec3::new(s * 0.47, 0.56, 0.0);
        let hand = sh + Vec3::new(s * 0.14, -0.96, 0.26);
        let (mid, end) = knee(sh, hand, 0.47, 0.6, Vec3::new(s * 0.9, -0.7, -0.5));
        out.insert(
            format!("uarm{n}"),
            Transform::from_translation(sh).with_rotation(frame(sh - mid, Vec3::Z)),
        );
        out.insert(
            format!("farm{n}"),
            Transform::from_translation(mid).with_rotation(frame(mid - end, Vec3::Z)),
        );
        let hj = hip + Vec3::new(s * 0.15, -0.06, 0.0);
        let ank = Vec3::new(s * 0.19, 0.135, 0.06);
        let (km, ke) = knee(hj, ank, 0.47, 0.5, Vec3::Z);
        out.insert(
            format!("thigh{n}"),
            Transform::from_translation(hj).with_rotation(frame(hj - km, Vec3::Z)),
        );
        out.insert(
            format!("shin{n}"),
            Transform::from_translation(km).with_rotation(frame(km - ke, Vec3::Z)),
        );
        out.insert(format!("foot{n}"), Transform::from_translation(ke));
    }
    out
}

/// The real fighter, dressed in the mature look (the voxels module's cubes and drawing), standing where a fighter
/// starts (and in the great hall, also on the bridge by the cut opening and on the floor), so the room is judged
/// against the robot it is built for.
fn spawn_figure(mut commands: Commands, args: Res<ViewerArgs>) {
    let figures = match args.place {
        Place::Hall => hall::bay::views::figures(sim::places::bay::hall()),
        Place::Deep => {
            let feet = figure_at(args.place);
            let to = -Vec2::new(feet.x, feet.z);
            vec![(feet, to.x.atan2(to.y))]
        }
    };
    let look = Look::Mature;
    let grids = fighter_grids();
    let mut tr = pose_fighter();
    let t = tr["torso"];
    for (side, n) in [(1.0, "L"), (-1.0, "R")] {
        let (mut u, mut a) = (tr[&format!("uarm{n}")], tr[&format!("farm{n}")]);
        bend_arm(&t, &mut u, &mut a, side);
        tr.insert(format!("uarm{n}"), u);
        tr.insert(format!("farm{n}"), a);
    }
    for (feet, yaw) in figures {
        let root = commands
            .spawn((
                Transform::from_translation(feet).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::default(),
                Name::new("fighter"),
            ))
            .id();
        for (role, grid) in grids.parts() {
            let g = shape(look, grid, "F", role, grid.count).into_owned();
            let e = commands
                .spawn((VoxelPart::new(g), tr[role], Visibility::default()))
                .id();
            commands.entity(root).add_child(e);
        }
    }
}

/// The view from low behind the figure, looking down the bridge at the tower (src/view.js, the hall's V camera).
fn eye_view(place: Place, feet: Vec3) -> (Transform, f32) {
    let a = (-feet.z).atan2(-feet.x);
    let f = Vec3::new(a.cos(), 0.0, a.sin());
    // 6 m behind, but never through the deep's round wall
    let back = match place {
        Place::Hall => 6.0,
        Place::Deep => (sim::places::deep::DEEP.outer as f32 - feet.length() - 0.8).min(6.0),
    };
    let pos = feet - f * back + Vec3::Y * 2.6;
    let at = feet + f * 40.0 + Vec3::Y * (2.6 + 40.0 * 0.08f32.tan());
    (
        Transform::from_translation(pos).looking_at(at, Vec3::Y),
        52f32.to_radians(),
    )
}

/// The game's high tilted camera (src/view.js, play::view::cam::rig): 27 m out at a pitch of 0.74, fov 26 in the
/// arenas; lower, farther and wider in the great hall.
fn game_view(map: &str, feet: Vec3, turn: f32, d: f32) -> (Transform, f32) {
    let (eye, at, fov) = crate::play::view::cam::rig(map, feet + Vec3::Y * 2.1, turn, d);
    (Transform::from_translation(eye).looking_at(at, Vec3::Y), fov)
}

/// The fixed cameras of --shots: in the great hall the views found from its parts (crate::hall::bay::views) and the
/// game's own camera at the start; in the deep room the eye, the game's camera and a close view.
fn shot_list(place: Place) -> Vec<(&'static str, Transform, f32)> {
    let feet = figure_at(place);
    if place == Place::Hall {
        let turn = hall::bay::views::game_turn();
        let mut v: Vec<(&'static str, Transform, f32)> = hall::bay::views::hall_shots()
            .iter()
            .map(|s| (s.name, Transform::from_translation(s.eye).looking_at(s.to, Vec3::Y), s.fov))
            .collect();
        for (n, d) in [("game", crate::play::view::cam::HALL_ZOOM), ("zoomed", 95.0)] {
            let (t, f) = game_view("hall", feet, turn, d);
            v.push((n, t, f));
        }
        return v;
    }
    let view = 0.62f32;
    let mut v = vec![
        ("eye", eye_view(place, feet)),
        ("game", game_view("", feet, view, 27.0)),
        ("zoomed", game_view("", feet, view, 95.0)),
        ("turned", game_view("", feet, view + 1.9, 27.0)),
    ];
    // close: the figure on the floor, from behind and to one side, the room beyond it
    let toward = -Vec3::new(feet.x, 0.0, feet.z).normalize();
    let side = Vec3::new(-toward.z, 0.0, toward.x);
    let cpos = feet - toward * 2.6 + side * 1.9 + Vec3::Y * 1.5;
    let target = feet + toward * 1.2 + Vec3::Y * 1.1;
    v.push((
        "close",
        (
            Transform::from_translation(cpos).looking_at(target, Vec3::Y),
            45f32.to_radians(),
        ),
    ));
    v.into_iter().map(|(n, (t, f))| (n, t, f)).collect()
}

/// Free flying: WASD, Q/E, Shift; right or middle mouse drag to look.
fn fly_camera(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
    mut q: Query<(&mut Transform, &mut ViewCamera)>,
) {
    let Ok((mut tf, mut cam)) = q.single_mut() else {
        return;
    };
    if buttons.pressed(MouseButton::Right) || buttons.pressed(MouseButton::Middle) {
        cam.yaw -= motion.delta.x * 0.003;
        cam.pitch = (cam.pitch - motion.delta.y * 0.003).clamp(-1.54, 1.54);
    }
    tf.rotation = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);
    let mut dir = Vec3::ZERO;
    let fwd = tf.forward().as_vec3();
    let right = tf.right().as_vec3();
    if keys.pressed(KeyCode::KeyW) {
        dir += fwd;
    }
    if keys.pressed(KeyCode::KeyS) {
        dir -= fwd;
    }
    if keys.pressed(KeyCode::KeyD) {
        dir += right;
    }
    if keys.pressed(KeyCode::KeyA) {
        dir -= right;
    }
    if keys.pressed(KeyCode::KeyE) {
        dir += Vec3::Y;
    }
    if keys.pressed(KeyCode::KeyQ) {
        dir -= Vec3::Y;
    }
    let speed = if keys.pressed(KeyCode::ShiftLeft) { 60.0 } else { 8.0 };
    tf.translation += dir.normalize_or_zero() * speed * time.delta_secs();
}

/// Prints the frame rate every two seconds.
fn report_fps(time: Res<Time>, mut acc: Local<(f32, u32)>) {
    acc.0 += time.delta_secs();
    acc.1 += 1;
    if acc.0 >= 2.0 {
        info!(
            "{:.1} fps ({:.2} ms a frame)",
            acc.1 as f32 / acc.0,
            acc.0 * 1000.0 / acc.1 as f32
        );
        *acc = (0.0, 0);
    }
}

/// Where --shots is: warming up, settling on a view, waiting for its picture.
#[derive(Default)]
struct ShotState {
    index: usize,
    frames: u32,
    settle_time: f32,
    times: Vec<f32>,
    waiting: bool,
    report: Vec<String>,
    /// frames of the burst taken so far on this view
    burst: u32,
}

/// Frames to wait on the first view (pipelines compile, shadows and reflections settle) and on each later one.
const WARMUP: u32 = 400;
const SETTLE: u32 = 90;

#[derive(Resource, Default, Clone)]
struct ShotDone(std::sync::Arc<std::sync::atomic::AtomicBool>);

fn take_shots(
    mut commands: Commands,
    args: Res<ViewerArgs>,
    time: Res<Time>,
    mut state: Local<ShotState>,
    done: Local<ShotDone>,
    mut cam: Query<(&mut Transform, &mut Projection), With<ViewCamera>>,
    mut exit: MessageWriter<AppExit>,
) {
    let list: Vec<_> = shot_list(args.place)
        .into_iter()
        .filter(|(n, _, _)| args.only.is_empty() || args.only.iter().any(|o| o == n))
        .collect();
    let dir = args.shots.clone().unwrap();
    if state.index >= list.len() {
        if !state.waiting {
            let text = state.report.join("\n") + "\n";
            std::fs::write(dir.join(format!("{}-fps.txt", place_name(args.place))), &text).ok();
            println!("{text}");
            exit.write(AppExit::Success);
            state.waiting = true;
        }
        return;
    }
    let (name, tf, fov) = &list[state.index];
    let Ok((mut ctf, mut proj)) = cam.single_mut() else {
        return;
    };
    *ctf = *tf;
    if let Projection::Perspective(p) = proj.as_mut() {
        p.fov = *fov;
    }
    // the burst: one picture a frame, still and then drifting, after the view's own picture
    if state.waiting && args.burst > 0 && done.0.load(std::sync::atomic::Ordering::SeqCst) && state.burst < 2 * args.burst {
        let k = state.burst;
        if k >= args.burst {
            let right = ctf.right();
            ctf.translation += right * (0.03 * (k - args.burst + 1) as f32);
        }
        let path = dir.join(format!("{}-{}-b{:02}.png", place_name(args.place), name, k));
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        state.burst += 1;
        return;
    }
    if state.waiting {
        state.burst = 0;
        if done.0.load(std::sync::atomic::Ordering::SeqCst) {
            done.0.store(false, std::sync::atomic::Ordering::SeqCst);
            state.waiting = false;
            state.index += 1;
            state.frames = 0;
            state.times.clear();
        }
        return;
    }
    state.frames += 1;
    let wait = if state.index == 0 { WARMUP } else { SETTLE };
    // time the last 60 frames of each view
    if state.frames + 60 > wait {
        state.times.push(time.delta_secs());
        state.settle_time += time.delta_secs();
    }
    if state.frames >= wait {
        let n = state.times.len().max(1) as f32;
        let mean = state.times.iter().sum::<f32>() / n;
        let mut sorted = state.times.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
        let line = format!(
            "{}-{}: {:.1} fps mean ({:.2} ms), median {:.2} ms",
            place_name(args.place),
            name,
            1.0 / mean,
            mean * 1000.0,
            median * 1000.0
        );
        info!("{line}");
        state.report.push(line);
        let path = dir.join(format!("{}-{}.png", place_name(args.place), name));
        let flag = done.0.clone();
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path))
            .observe(move |_: On<bevy::render::view::screenshot::ScreenshotCaptured>| {
                flag.store(true, std::sync::atomic::Ordering::SeqCst);
            });
        state.waiting = true;
    }
}

fn place_name(p: Place) -> &'static str {
    match p {
        Place::Hall => "hall",
        Place::Deep => "deep",
    }
}
