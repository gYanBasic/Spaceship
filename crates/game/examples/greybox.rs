//! Grey-box composition studies for the great hall: three layouts (A canyon, B bowl, C cascade) in big blocks only,
//! values instead of materials, lavender distance fog for depth, one key light, a 1.8 m figure at the start.
//!
//!   cargo run -p game --example greybox --release -- --layout A|B|C|D|D2|D3   look round (right mouse + WASD/QE,
//!                                                                               shift fast, 1-4 the fixed views)
//!   cargo run -p game --example greybox --release -- --layout A|B|C|D --shots  the four fixed views to PNGs, exit
//!
//! Shots go to <target>/greybox/shots (CARGO_TARGET_DIR's, else E:/VoxelClash/target/greybox): {L}_wide, {L}_start,
//! {L}_plan, {L}_ref, a 2x2 sheet {L}_sheet, and all_wide (the three wide views side by side, those that exist).

#[path = "greybox/geo.rs"]
mod geo;
#[path = "greybox/launch.rs"]
mod launch;
#[path = "greybox/layouts.rs"]
mod layouts;

use bevy::camera::{RenderTarget, ScalingMode};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::light::{CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use layouts::{Kind, Layout};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const W: u32 = 1920;
const H: u32 = 1080;
const FOG: Color = Color::srgb(0.722, 0.659, 0.847); // #b8a8d8
const FOG_DENSITY: f32 = 0.0016;
const PLAN_Y: f32 = 1500.0;

#[derive(Resource)]
struct Args {
    layout: String,
    shots: bool,
    dir: PathBuf,
}

#[derive(Resource)]
struct Scene(Layout);

#[derive(Component)]
struct Roof;

#[derive(Component)]
struct ViewCam;

#[derive(Resource)]
struct Shooter {
    target: Handle<Image>,
    i: usize,
    frames: u32,
    waiting: bool,
    done: Arc<AtomicBool>,
    finished: bool,
}

fn main() -> AppExit {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let layout = args
        .iter()
        .position(|a| a == "--layout")
        .and_then(|i| args.get(i + 1))
        .cloned()
        .unwrap_or_else(|| "A".into())
        .to_uppercase();
    let shots = args.iter().any(|a| a == "--shots");
    let target = std::env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| "E:/VoxelClash/target/greybox".into());
    let dir = PathBuf::from(target).join("shots");
    let scene = match layout.as_str() {
        "A" => layouts::canyon(),
        "B" => layouts::bowl(),
        "C" => layouts::cascade(),
        "D" => launch::launch_bay(1),
        "D2" => launch::launch_bay(2),
        "D3" => launch::launch_bay(3),
        other => panic!("unknown layout {other}: A, B, C, D, D2 or D3"),
    };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: format!("VoxelClash greybox {layout}"),
            resolution: bevy::window::WindowResolution::new(1280, 720).with_scale_factor_override(1.0),
            ..default()
        }),
        ..default()
    }))
    .insert_resource(ClearColor(FOG))
    .insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.80, 0.76, 0.92),
        brightness: 200.0,
        ..default()
    })
    .insert_resource(Scene(scene))
    .insert_resource(Args { layout, shots, dir })
    .add_systems(Startup, setup);
    if shots {
        app.add_systems(Update, take_shots);
    } else {
        app.add_systems(Update, fly);
    }
    app.run()
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    scene: Res<Scene>,
    args: Res<Args>,
) {
    let l = &scene.0;
    let satin = |c: f32, rough: f32| StandardMaterial {
        base_color: Color::srgb(c, c, c * 1.02),
        perceptual_roughness: rough,
        reflectance: 0.35,
        double_sided: true,
        cull_mode: None,
        ..default()
    };
    for (kind, tris) in &l.parts {
        let mat = match kind {
            Kind::Dom => satin(0.035, 0.42),
            Kind::Wall => satin(0.34, 0.75),
            Kind::Roof => satin(0.28, 0.8),
            Kind::Bore => satin(0.04, 0.5),
            Kind::Floor => satin(0.16, 0.9),
            Kind::Mid => satin(0.16, 0.55),
            Kind::Deck => satin(0.80, 0.55),
            Kind::Vessel => StandardMaterial {
                fog_enabled: false,
                ..satin(0.03, 0.4)
            },
            Kind::Scorch => StandardMaterial {
                fog_enabled: false,
                ..satin(0.008, 0.9)
            },
            Kind::Frame => satin(0.07, 0.6),
            Kind::Glow | Kind::BoreGlow => StandardMaterial {
                base_color: Color::srgb(0.92, 0.88, 1.0),
                emissive: LinearRgba::rgb(9.0, 8.0, 14.0),
                unlit: true,
                double_sided: true,
                cull_mode: None,
                ..default()
            },
        };
        let mut e = commands.spawn((Mesh3d(meshes.add(tris.mesh())), MeshMaterial3d(mats.add(mat))));
        if matches!(kind, Kind::Wall | Kind::Roof | Kind::Floor | Kind::Glow | Kind::BoreGlow | Kind::Frame) {
            e.insert(NotShadowCaster);
        }
        if matches!(kind, Kind::Roof | Kind::Frame | Kind::Bore | Kind::BoreGlow) {
            e.insert(Roof);
        }
    }
    // the figure: 1.8 m, dark, at the start
    commands.spawn((
        Mesh3d(meshes.add(Capsule3d::new(0.3, 1.2))),
        MeshMaterial3d(mats.add(satin(0.02, 0.5))),
        Transform::from_translation(l.start + Vec3::Y * 0.9),
    ));
    // the key light: high and to one side
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.97, 0.93),
            illuminance: 7000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_translation(l.sun).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            minimum_distance: 0.5,
            first_cascade_far_bound: 60.0,
            maximum_distance: 1100.0,
            overlap_proportion: 0.2,
        }
        .build(),
    ));
    let views = views(l);
    let (tf, proj, _) = views[0].1.clone();
    let mut cam = commands.spawn((
        Camera3d::default(),
        proj,
        tf,
        fog(false),
        ViewCam,
        Fly::from(&tf),
    ));
    if args.shots {
        std::fs::create_dir_all(&args.dir).expect("making the shots folder");
        if !l.notes.is_empty() {
            std::fs::write(args.dir.join(format!("{}_graph.txt", args.layout)), &l.notes).ok();
        }
        let target = images.add(Image::new_target_texture(W, H, TextureFormat::Rgba8UnormSrgb, None));
        cam.insert(RenderTarget::Image(target.clone().into()));
        // show what is being rendered in the window too
        commands.spawn(Camera2d);
        commands.spawn((
            ImageNode::new(target.clone()),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
        ));
        commands.insert_resource(Shooter {
            target,
            i: 0,
            frames: 0,
            waiting: false,
            done: Arc::new(AtomicBool::new(false)),
            finished: false,
        });
    }
}

fn fog(plan: bool) -> DistanceFog {
    DistanceFog {
        color: FOG,
        directional_light_color: Color::srgba(1.0, 0.97, 0.95, 0.35),
        directional_light_exponent: 14.0,
        falloff: if plan {
            FogFalloff::Linear {
                start: PLAN_Y - 210.0,
                end: PLAN_Y + 220.0,
            }
        } else {
            FogFalloff::ExponentialSquared { density: FOG_DENSITY }
        },
    }
}

/// The four fixed views: name, camera, projection, whether it is the plan.
fn views(l: &Layout) -> Vec<(&'static str, (Transform, Projection, bool))> {
    let persp = |fov_deg: f32| {
        Projection::Perspective(PerspectiveProjection {
            fov: fov_deg.to_radians(),
            near: 0.3,
            far: 5000.0,
            ..default()
        })
    };
    let fwd = {
        let d = l.start_to - l.start;
        Vec3::new(d.x, 0.0, d.z).normalize()
    };
    let right = fwd.cross(Vec3::Y);
    let eye = l.start_eye.unwrap_or(l.start - fwd * 4.0 + right * 1.0 + Vec3::Y * 1.6);
    let (pc, up, ph) = l.plan;
    // a debug view instead of the four: GREYBOX_EYE="ex,ey,ez,tx,ty,tz"
    if let Ok(e) = std::env::var("GREYBOX_EYE") {
        let v: Vec<f32> = e.split(',').map(|x| x.trim().parse().unwrap()).collect();
        let (a, b) = (Vec3::new(v[0], v[1], v[2]), Vec3::new(v[3], v[4], v[5]));
        return vec![("debug", (Transform::from_translation(a).looking_at(b, Vec3::Y), persp(58.0), false))];
    }
    vec![
        (
            "wide",
            (Transform::from_translation(l.wide.0).looking_at(l.wide.1, Vec3::Y), persp(68.0), false),
        ),
        ("start", (Transform::from_translation(eye).looking_at(l.start_to, Vec3::Y), persp(58.0), false)),
        (
            "plan",
            (
                Transform::from_translation(Vec3::new(pc.x, PLAN_Y, pc.z)).looking_at(pc, up),
                Projection::Orthographic(OrthographicProjection {
                    near: 0.0,
                    far: PLAN_Y * 2.0,
                    scaling_mode: ScalingMode::FixedVertical { viewport_height: ph },
                    ..OrthographicProjection::default_3d()
                }),
                true,
            ),
        ),
        ("ref", (Transform::from_translation(l.refv.0).looking_at(l.refv.1, Vec3::Y), persp(l.ref_fov), false)),
    ]
}

#[allow(clippy::too_many_arguments)]
fn take_shots(
    mut commands: Commands,
    mut st: ResMut<Shooter>,
    scene: Res<Scene>,
    args: Res<Args>,
    mut cam: Query<(&mut Transform, &mut Projection, &mut DistanceFog), With<ViewCam>>,
    mut roof: Query<&mut Visibility, With<Roof>>,
    mut exit: MessageWriter<AppExit>,
) {
    if st.finished {
        return;
    }
    // the extra seeds of D only show the wide view and the plan
    let partial = args.layout.len() > 1;
    let views: Vec<_> = views(&scene.0)
        .into_iter()
        .filter(|(n, _)| !partial || *n == "wide" || *n == "plan")
        .collect();
    if st.i >= views.len() {
        if std::env::var("GREYBOX_EYE").is_err() {
            if !partial {
                sheets(&args.dir, &args.layout);
            }
            if args.layout.starts_with('D') {
                seeds(&args.dir);
            }
        }
        exit.write(AppExit::Success);
        st.finished = true;
        return;
    }
    let (name, (tf, proj, plan)) = views[st.i].clone();
    if st.waiting {
        if st.done.swap(false, Ordering::SeqCst) {
            st.waiting = false;
            st.i += 1;
            st.frames = 0;
        }
        return;
    }
    let Ok((mut ctf, mut cproj, mut cfog)) = cam.single_mut() else {
        return;
    };
    *ctf = tf;
    *cproj = proj;
    *cfog = fog(plan);
    for mut v in &mut roof {
        *v = if plan { Visibility::Hidden } else { Visibility::Inherited };
    }
    st.frames += 1;
    // the first view waits for the pipelines and the shadow cascades; later ones only settle
    let wait = if st.i == 0 { 90 } else { 12 };
    if st.frames >= wait {
        let path = args.dir.join(format!("{}_{}.png", args.layout, name));
        println!("shot {}", path.display());
        let flag = st.done.clone();
        commands
            .spawn(Screenshot::image(st.target.clone()))
            .observe(save_to_disk(path))
            .observe(move |_: On<ScreenshotCaptured>| flag.store(true, Ordering::SeqCst));
        st.waiting = true;
    }
}

/// D's seeds side by side: the three plans over the three wide views.
fn seeds(dir: &std::path::Path) {
    use image::{RgbaImage, imageops};
    let (hw, hh) = (W / 2, H / 2);
    let mut all = RgbaImage::from_pixel(hw * 3, hh * 2, image::Rgba([20, 20, 24, 255]));
    for (k, l) in ["D", "D2", "D3"].iter().enumerate() {
        for (row, view) in ["plan", "wide"].iter().enumerate() {
            if let Ok(img) = image::open(dir.join(format!("{l}_{view}.png"))) {
                let img = imageops::resize(&img.to_rgba8(), hw, hh, imageops::FilterType::Triangle);
                imageops::replace(&mut all, &img, (k as u32 * hw) as i64, (row as u32 * hh) as i64);
            }
        }
    }
    let p = dir.join("D_seeds.png");
    all.save(&p).expect("saving D_seeds");
    println!("sheet {}", p.display());
}

/// The 2x2 sheet of this layout (wide, start / plan, ref) at half size, and the three wide views side by side.
fn sheets(dir: &std::path::Path, layout: &str) {
    use image::{RgbaImage, imageops};
    let (hw, hh) = (W / 2, H / 2);
    let half = |p: PathBuf| -> Option<RgbaImage> {
        let img = image::open(&p).ok()?.to_rgba8();
        Some(imageops::resize(&img, hw, hh, imageops::FilterType::Triangle))
    };
    let mut sheet = RgbaImage::from_pixel(W, H, image::Rgba([20, 20, 24, 255]));
    for (k, name) in ["wide", "start", "plan", "ref"].iter().enumerate() {
        if let Some(img) = half(dir.join(format!("{layout}_{name}.png"))) {
            let (x, y) = ((k as u32 % 2) * hw, (k as u32 / 2) * hh);
            imageops::replace(&mut sheet, &img, x as i64, y as i64);
        }
    }
    let p = dir.join(format!("{layout}_sheet.png"));
    sheet.save(&p).expect("saving the sheet");
    println!("sheet {}", p.display());
    let mut all = RgbaImage::from_pixel(hw * 3, hh, image::Rgba([20, 20, 24, 255]));
    for (k, l) in ["A", "B", "C"].iter().enumerate() {
        if let Some(img) = half(dir.join(format!("{l}_wide.png"))) {
            imageops::replace(&mut all, &img, (k as u32 * hw) as i64, 0);
        }
    }
    let p = dir.join("all_wide.png");
    all.save(&p).expect("saving all_wide");
    println!("sheet {}", p.display());
}

/// A free camera for looking round: right mouse to turn, WASD to move, Q/E down/up, shift faster, 1-4 jump to the
/// fixed views.
#[derive(Component)]
struct Fly {
    yaw: f32,
    pitch: f32,
}

impl Fly {
    fn from(tf: &Transform) -> Self {
        let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
        Fly { yaw, pitch }
    }
}

#[allow(clippy::type_complexity)]
fn fly(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scene: Res<Scene>,
    mut cam: Query<(&mut Transform, &mut Projection, &mut DistanceFog, &mut Fly), With<ViewCam>>,
    mut roof: Query<&mut Visibility, With<Roof>>,
) {
    let Ok((mut tf, mut proj, mut f, mut fly)) = cam.single_mut() else {
        return;
    };
    let views = views(&scene.0);
    for (k, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4].iter().enumerate() {
        if keys.just_pressed(*key) {
            let (_, (t, p, plan)) = views[k].clone();
            *tf = t;
            *proj = p;
            *f = fog(plan);
            *fly = Fly::from(&t);
            for mut v in &mut roof {
                *v = if plan { Visibility::Hidden } else { Visibility::Inherited };
            }
        }
    }
    if buttons.pressed(MouseButton::Right) {
        fly.yaw -= motion.delta.x * 0.003;
        fly.pitch = (fly.pitch - motion.delta.y * 0.003).clamp(-1.55, 1.55);
        tf.rotation = Quat::from_euler(EulerRot::YXZ, fly.yaw, fly.pitch, 0.0);
    }
    let mut d = Vec3::ZERO;
    let (fw, rt) = (*tf.forward(), *tf.right());
    for (k, v) in [
        (KeyCode::KeyW, fw),
        (KeyCode::KeyS, -fw),
        (KeyCode::KeyD, rt),
        (KeyCode::KeyA, -rt),
        (KeyCode::KeyE, Vec3::Y),
        (KeyCode::KeyQ, -Vec3::Y),
    ] {
        if keys.pressed(k) {
            d += v;
        }
    }
    let speed = if keys.pressed(KeyCode::ShiftLeft) { 120.0 } else { 20.0 };
    tf.translation += d.normalize_or_zero() * speed * time.delta_secs();
}
