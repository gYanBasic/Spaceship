//! The place viewer: `--place hall` or `--place deep` opens a place with a free camera (WASD to move, Q and E down and
//! up, Shift faster, right or middle mouse drag to look), a stand-in figure 1.8 m tall on the terrace for scale, and
//! the hall's lighting. `--shots <dir>` renders fixed cameras, saves a PNG of each, writes the frame times, then exits.

use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    camera::{Exposure, Hdr},
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::AccumulatedMouseMotion,
    light::{NotShadowCaster, VolumetricFog},
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel, ScreenSpaceReflections},
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use std::path::PathBuf;

use crate::hall::{self, Place, env::EnvCube, haze::Haze, look};
use sim::places::hall as hd;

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
}

pub struct ViewerPlugin;

impl Plugin for ViewerPlugin {
    fn build(&self, app: &mut App) {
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
        Place::Hall => hd::start(),
        Place::Deep => sim::places::deep::start(),
    };
    Vec3::new(s.x as f32, 0.0, s.z as f32)
}

fn spawn_camera(mut commands: Commands, args: Res<ViewerArgs>, env: Res<EnvCube>) {
    let low = hall::srgb(look::FOG_LOW);
    let high = hall::srgb(look::FOG_HIGH);
    let feet = figure_at(args.place);
    let (tf, fov) = eye_view(args.place, feet);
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
        e.insert((
            GeneratedEnvironmentMapLight {
                environment_map: env.0.clone(),
                intensity: 1.1 * 1.2 * 2f32.powf(hall::look::EV100),
                ..default()
            },
            hall::env::UsesHallEnv,
        ));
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
    if on("ssr") {
        e.insert(ScreenSpaceReflections {
            min_perceptual_roughness: 0.0..0.05,
            max_perceptual_roughness: 0.12..0.24,
            thickness: 0.6,
            linear_steps: 24,
            linear_march_exponent: 1.5,
            bisection_steps: 6,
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
            step_count: 96,
            jitter: 2.0,
            ..default()
        });
    }
    if on("haze") {
        e.insert(Haze {
            world_from_clip: Mat4::IDENTITY,
            cam: Vec4::new(0.0, 0.0, 0.0, look::DENSITY),
            low: Vec4::new(low.red, low.green, low.blue, look::FOG_FROM),
            high: Vec4::new(high.red, high.green, high.blue, look::FOG_TO),
            gain: Vec4::new(hall::look::LIFT, hall::look::LIFT, 1.0, 0.0),
        });
    }
}

/// A stand-in figure 1.8 m tall, in cubes like the robots, standing where a fighter starts.
fn spawn_figure(
    mut commands: Commands,
    args: Res<ViewerArgs>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let feet = figure_at(args.place);
    let bone = mats.add(StandardMaterial {
        base_color: Color::srgb_u8(0xd8, 0xd2, 0xc4),
        perceptual_roughness: 0.55,
        metallic: 0.1,
        ..default()
    });
    let dark = mats.add(StandardMaterial {
        base_color: Color::srgb_u8(0x2a, 0x2a, 0x30),
        perceptual_roughness: 0.4,
        metallic: 0.6,
        ..default()
    });
    let eye = mats.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(2.0, 0.5, 0.3) * 4.0,
        ..default()
    });
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    // centre and size of each block, in metres, the figure facing -x (towards the tower when on the terrace)
    let blocks: [(Vec3, Vec3, u8); 12] = [
        (Vec3::new(0.0, 0.42, -0.11), Vec3::new(0.16, 0.84, 0.15), 0),
        (Vec3::new(0.0, 0.42, 0.11), Vec3::new(0.16, 0.84, 0.15), 0),
        (Vec3::new(0.0, 0.03, -0.11), Vec3::new(0.26, 0.06, 0.16), 1),
        (Vec3::new(0.0, 0.03, 0.11), Vec3::new(0.26, 0.06, 0.16), 1),
        (Vec3::new(0.0, 0.92, 0.0), Vec3::new(0.2, 0.18, 0.36), 1),
        (Vec3::new(0.0, 1.22, 0.0), Vec3::new(0.26, 0.46, 0.44), 0),
        (Vec3::new(0.0, 1.47, 0.0), Vec3::new(0.2, 0.06, 0.5), 1),
        (Vec3::new(0.0, 1.17, -0.3), Vec3::new(0.13, 0.58, 0.12), 0),
        (Vec3::new(0.0, 1.17, 0.3), Vec3::new(0.13, 0.58, 0.12), 0),
        (Vec3::new(0.0, 1.54, 0.0), Vec3::new(0.1, 0.08, 0.1), 1),
        (Vec3::new(0.0, 1.68, 0.0), Vec3::new(0.22, 0.24, 0.2), 0),
        (Vec3::new(-0.11, 1.69, 0.0), Vec3::new(0.02, 0.04, 0.14), 2),
    ];
    let face = Quat::from_rotation_y(facing_tower(feet));
    let root = commands
        .spawn((
            Transform::from_translation(feet).with_rotation(face),
            Visibility::default(),
            Name::new("figure"),
        ))
        .id();
    for (c, s, m) in blocks {
        let mat = [&bone, &dark, &eye][m as usize].clone();
        let mut e = commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(c).with_scale(s),
            ChildOf(root),
        ));
        if m == 2 {
            e.insert(NotShadowCaster);
        }
    }
}

/// The turn about y that points the figure's -x at the middle of the hall.
fn facing_tower(feet: Vec3) -> f32 {
    let to = -Vec2::new(feet.x, feet.z);
    // local -x turned by yaw is (-cos yaw, sin yaw) in (x, z)
    (to.y).atan2(-to.x)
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

/// The game's high tilted camera (src/view.js): turned by HALL.view, 27 m out at a pitch of 0.74, fov 26.
fn game_view(feet: Vec3, turn: f32, d: f32) -> (Transform, f32) {
    let focus = feet + Vec3::Y * 2.1;
    let pitch = 0.74f32;
    let pos = focus
        + Vec3::new(
            turn.sin() * pitch.cos() * d,
            pitch.sin() * d,
            turn.cos() * pitch.cos() * d,
        );
    (
        Transform::from_translation(pos).looking_at(focus, Vec3::Y),
        26f32.to_radians(),
    )
}

/// The fixed cameras of --shots.
fn shot_list(place: Place) -> Vec<(&'static str, Transform, f32)> {
    let feet = figure_at(place);
    let view = hd::HALL.view as f32;
    let mut v = vec![
        ("eye", eye_view(place, feet)),
        ("game", game_view(feet, view, 27.0)),
        ("zoomed", game_view(feet, view, 95.0)),
        ("turned", game_view(feet, view + 1.9, 27.0)),
    ];
    // close: the figure on the floor, from behind and to one side, the hall beyond it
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
    // ref49: like the reference, from high on the near side across to the tower standing on the right, the ring's
    // walkway sweeping through the middle, decks and hulls below, haze beyond
    if place == Place::Hall {
        let a = hd::at() as f32 + 0.75;
        let pos = Vec3::new(a.cos() * 92.0, 30.0, a.sin() * 92.0);
        let look_at = Vec3::new(0.0, 2.0, 0.0);
        let mut tf = Transform::from_translation(pos).looking_at(look_at, Vec3::Y);
        // swing the view so the tower stands right of centre
        tf.rotate_y(0.34);
        v.push(("ref49", (tf, 58f32.to_radians())));
    }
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
    if state.waiting {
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
