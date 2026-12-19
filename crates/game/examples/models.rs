//! The voxel models on turntables under real lighting: the fighter in both looks, a small robot in both looks, and
//! the giant in the mature look. The robot's chest is cut every few seconds, so the heat glow shows on its own cubes
//! and on the drawn body over them.
//!
//!   cargo run -p game --example models                  turn them, live
//!   cargo run -p game --example models -- --shots <dir>  save PNGs from fixed views, then exit
//!   cargo run -p game --example models -- --wavs <dir>   write every sound to a WAV file, then exit
use std::path::PathBuf;

use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::CascadeShadowConfigBuilder;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use game::voxels::{HeatClock, Look, VoxelPart, VoxelsPlugin, bend_arm, dress, shape, skin_of};
use sim::voxels::{FighterGrids, Grid, MonsterGrids, V, fighter_grids, monster_grids, robot_grids};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
    };
    if let Some(dir) = arg("--wavs") {
        let files = game::sound::write_wavs(&dir).expect("writing the sounds");
        println!("wrote {} sounds to {}", files.len(), dir.display());
        return;
    }
    let shots = arg("--shots");
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "VoxelClash: models".into(),
            resolution: (1600, 900).into(),
            // saving pictures: stay out of the way, unfocused and behind other windows
            focused: shots.is_none(),
            window_level: if shots.is_some() {
                bevy::window::WindowLevel::AlwaysOnBottom
            } else {
                bevy::window::WindowLevel::Normal
            },
            ..default()
        }),
        ..default()
    }))
    .add_plugins(VoxelsPlugin)
    .insert_resource(ClearColor(Color::srgb(0.16, 0.19, 0.21)))
    .insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.75, 0.85, 0.95),
        brightness: 900.0,
        ..default()
    })
    .add_systems(Startup, setup)
    .add_systems(Update, (spin, reheat));
    if let Some(dir) = shots {
        std::fs::create_dir_all(&dir).expect("making the shots folder");
        app.insert_resource(Shots {
            dir,
            at: 0,
            next: 7.0,
            taken: false,
        });
        app.add_systems(Update, take_shots);
    }
    app.run();
}

/// Turns its children about the vertical, `speed` radians a second from `angle`.
#[derive(Component)]
struct Turntable {
    speed: f32,
    angle: f32,
}

/// The robot whose chest is cut: its own grids, and the two drawn torsos (classic and mature).
#[derive(Resource)]
struct Demo {
    robot: FighterGrids,
    classic_torso: Entity,
    mature_torso: Entity,
    /// when the next cut is made
    next: f64,
}

// ---------------------------------------------------------------- poses, as the simulation places the parts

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

/// A rotation whose +z is `z` and whose +y leans to `up` (src/math.js aimQ).
fn aim(z: Vec3, up: Vec3) -> Quat {
    let z = z.normalize();
    let x = up.cross(z).normalize();
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}

/// The fighter's parts standing at ease, as poseFighter places them (facing +z, +x its left), feet on y = 0.
fn pose_fighter() -> Vec<(&'static str, Transform)> {
    let hip = Vec3::new(0.0, 1.15, 0.0);
    let waist = hip + Vec3::Y * 0.16;
    let neck = waist + Vec3::Y * 0.71;
    let mut out = vec![
        ("pelvis", Transform::from_translation(hip)),
        ("torso", Transform::from_translation(waist)),
        ("head", Transform::from_translation(neck)),
    ];
    for s in [1.0f32, -1.0] {
        let n = if s > 0.0 { "L" } else { "R" };
        let sh = waist + Vec3::new(s * 0.47, 0.56, 0.0);
        let hand = sh + Vec3::new(s * 0.14, -0.96, 0.26);
        let (mid, end) = knee(sh, hand, 0.47, 0.6, Vec3::new(s * 0.9, -0.7, -0.5));
        out.push((
            if s > 0.0 { "uarmL" } else { "uarmR" },
            Transform::from_translation(sh).with_rotation(frame(sh - mid, Vec3::Z)),
        ));
        out.push((
            if s > 0.0 { "farmL" } else { "farmR" },
            Transform::from_translation(mid).with_rotation(frame(mid - end, Vec3::Z)),
        ));
        let hj = hip + Vec3::new(s * 0.15, -0.06, 0.0);
        let ank = Vec3::new(s * 0.19, 0.135, 0.06);
        let (km, ke) = knee(hj, ank, 0.47, 0.5, Vec3::Z);
        let role = |k: &str| -> &'static str { Box::leak(format!("{k}{n}").into_boxed_str()) };
        out.push((
            role("thigh"),
            Transform::from_translation(hj).with_rotation(frame(hj - km, Vec3::Z)),
        ));
        out.push((
            role("shin"),
            Transform::from_translation(km).with_rotation(frame(km - ke, Vec3::Z)),
        ));
        out.push((role("foot"), Transform::from_translation(ke)));
    }
    out
}

/// The fighter's (or a robot's) parts with their places; in the mature look the shoulders drawn closer in.
fn fighter_parts(g: &FighterGrids, look: Look, owner: &str) -> Vec<(String, Grid, Transform)> {
    let pose = pose_fighter();
    let mut tr: std::collections::HashMap<&str, Transform> = pose.iter().copied().collect();
    if look == Look::Mature {
        let t = tr["torso"];
        for (side, n) in [(1.0, "L"), (-1.0, "R")] {
            let (mut u, mut a) = (tr[format!("uarm{n}").as_str()], tr[format!("farm{n}").as_str()]);
            bend_arm(&t, &mut u, &mut a, side);
            tr.insert(if n == "L" { "uarmL" } else { "uarmR" }, u);
            tr.insert(if n == "L" { "farmL" } else { "farmR" }, a);
        }
    }
    g.parts()
        .into_iter()
        .map(|(role, grid)| {
            (
                role.to_string(),
                shape(look, grid, owner, role, grid.count).into_owned(),
                tr[role],
            )
        })
        .collect()
}

/// The giant standing, as makeMonster and limbPose place it at rest (facing +z), feet on y = 0.
fn giant_parts(g: &MonsterGrids) -> Vec<(String, Grid, Transform)> {
    const K: f32 = 2.0;
    let root = Vec3::new(0.0, 1.72 * K, 0.0);
    let dressed = |role: &str, grid: &Grid| shape(Look::Mature, grid, "M", role, grid.count).into_owned();
    let mut out = vec![
        (
            "body".to_string(),
            dressed("body", &g.body),
            Transform::from_translation(root),
        ),
        (
            "head".to_string(),
            dressed("head", &g.head),
            Transform::from_translation(root + Vec3::new(0.0, 1.12 * K, 0.3 * K))
                .with_rotation(Quat::from_rotation_x(0.22)),
        ),
    ];
    let len = |grid: &Grid| grid.nz as f32 * V as f32;
    let mut chain = |key: &str, grids: &Vec<Grid>, anchor: Vec3, aims: Vec<(Vec3, Vec3)>| {
        let mut at = root + anchor;
        for (i, (grid, (dir, up))) in grids.iter().zip(aims).enumerate() {
            let role = format!("{key}{i}");
            out.push((
                role.clone(),
                dressed(&role, grid),
                Transform::from_translation(at).with_rotation(aim(dir, up)),
            ));
            at += dir.normalize() * len(grid);
        }
    };
    for (s, legs, arms, wings, l) in [
        (1.0f32, &g.leg_l, &g.arm_l, &g.wing_l, "L"),
        (-1.0, &g.leg_r, &g.arm_r, &g.wing_r, "R"),
    ] {
        // legs: the knee forward, the foot flat
        let base = root + Vec3::new(s * 0.36, -0.06, 0.0) * K;
        let (mid, end) = knee(
            base,
            Vec3::new(s * 0.86, 0.36, 0.25),
            len(&legs[0]),
            len(&legs[1]),
            Vec3::new(s * 0.16, 0.1, 1.0),
        );
        chain(
            &format!("leg{l}"),
            legs,
            base - root,
            vec![(mid - base, Vec3::Z), (end - mid, Vec3::Z), (Vec3::Z, Vec3::Y)],
        );
        // arms: the claws held low in front
        let base = root + Vec3::new(s * 0.52, 0.86, 0.24) * K;
        let tip = Vec3::new(
            (s * 0.62).sin() * 0.95 * K,
            root.y + 0.18 * K,
            (0.62f32).cos() * 0.95 * K,
        );
        let pole = Vec3::new(s * 0.6, -0.4, -0.7).normalize();
        let (mid, end) = knee(base, tip, len(&arms[0]), len(&arms[1]), pole);
        chain(
            &format!("arm{l}"),
            arms,
            base - root,
            vec![(mid - base, pole), (end - mid, -pole)],
        );
        // wings folded
        let d = |x: f32, y: f32, z: f32| Vec3::new(x, y, z).normalize();
        chain(
            &format!("wing{l}"),
            wings,
            Vec3::new(s * 0.24, 0.92, -0.12) * K,
            vec![
                (d(s * 0.42, 0.62, -0.62), d(0.0, 0.75, 0.6)),
                (d(s * 0.1, -0.95, -0.34), d(s * 0.5, 0.6, -0.6)),
            ],
        );
    }
    // the tail sweeps back and down to the floor
    let mut yaw = std::f32::consts::PI;
    let mut y = root.y - 0.02 * K;
    let mut aims = Vec::new();
    for (i, seg) in g.tail.iter().enumerate() {
        let i = i as f32;
        yaw += (-i * 0.7).sin() * 0.13;
        let goal = (2.7 - i * 0.4).max(0.8) + (-i * 0.5).sin() * 0.04;
        let dir = Vec3::new(yaw.sin(), ((goal - y) / len(seg)).clamp(-0.9, 0.9), yaw.cos()).normalize();
        y += dir.y * len(seg);
        aims.push((dir, Vec3::Y));
    }
    chain("tail", &g.tail, Vec3::new(0.0, -0.02, -0.3) * K, aims);
    out
}

// ---------------------------------------------------------------- the scene

fn body(commands: &mut Commands, at: Vec3, angle: f32, parts: Vec<(String, Grid, Transform)>) -> Vec<(String, Entity)> {
    let root = commands
        .spawn((
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(angle)),
            Visibility::default(),
            Turntable { speed: 0.35, angle },
        ))
        .id();
    parts
        .into_iter()
        .map(|(role, grid, t)| {
            let e = commands.spawn((VoxelPart::new(grid), t, Visibility::default())).id();
            commands.entity(root).add_child(e);
            (role, e)
        })
        .collect()
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    // the floor: a dark satin disc
    commands.spawn((
        Mesh3d(meshes.add(Circle::new(14.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.26, 0.31, 0.32),
            perceptual_roughness: 0.38,
            metallic: 0.2,
            ..default()
        })),
        Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    ));
    // the sun from the upper left, a cool fill from behind
    commands.spawn((
        DirectionalLight {
            illuminance: 9000.0,
            shadow_maps_enabled: true,
            color: Color::srgb(1.0, 0.95, 0.86),
            ..default()
        },
        Transform::from_xyz(-6.0, 10.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            maximum_distance: 30.0,
            first_cascade_far_bound: 8.0,
            ..default()
        }
        .build(),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 2500.0,
            color: Color::srgb(0.7, 0.8, 1.0),
            ..default()
        },
        Transform::from_xyz(5.0, 4.0, -8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        Hdr,
        Tonemapping::TonyMcMapface,
        Bloom::NATURAL,
        Transform::from_xyz(0.0, 3.2, 10.5).looking_at(Vec3::new(0.0, 1.7, -2.0), Vec3::Y),
    ));

    // front row: fighter classic and mature, robot classic and mature; behind: the giant
    let f = fighter_grids();
    body(
        &mut commands,
        Vec3::new(-2.7, 0.0, 0.0),
        0.5,
        fighter_parts(&f, Look::Classic, "F"),
    );
    body(
        &mut commands,
        Vec3::new(-0.9, 0.0, 0.0),
        0.5,
        fighter_parts(&f, Look::Mature, "F"),
    );
    let robot = robot_grids(1.0);
    let classic = body(
        &mut commands,
        Vec3::new(0.9, 0.0, 0.0),
        0.5,
        fighter_parts(&robot, Look::Classic, "Z"),
    );
    let mature = body(
        &mut commands,
        Vec3::new(2.7, 0.0, 0.0),
        0.5,
        fighter_parts(&robot, Look::Mature, "Z"),
    );
    body(
        &mut commands,
        Vec3::new(0.0, 0.0, -6.5),
        0.6,
        giant_parts(&monster_grids()),
    );
    let torso = |v: &Vec<(String, Entity)>| v.iter().find(|(r, _)| r == "torso").unwrap().1;
    commands.insert_resource(Demo {
        robot,
        classic_torso: torso(&classic),
        mature_torso: torso(&mature),
        next: 1.0,
    });
}

fn spin(time: Res<Time>, shots: Option<Res<Shots>>, mut q: Query<(&mut Transform, &mut Turntable)>) {
    if shots.is_some() {
        return; // the shots set their own angles
    }
    for (mut t, mut tt) in &mut q {
        tt.angle += tt.speed * time.delta_secs();
        t.rotation = Quat::from_rotation_y(tt.angle);
    }
}

/// Cuts across the robot's chest: a band of its cubes heated now, drawn on its own cubes and on the drawn body.
fn cut_robot(demo: &mut Demo, at: f64, parts: &mut Query<&mut VoxelPart>) {
    let g = &mut demo.robot.torso;
    for i in 0..g.mat.len() {
        let y = (i / g.nx) % g.ny;
        if g.mat[i] != 0 && (y == 4 || y == 5) {
            g.heat[i] = at as f32;
        }
    }
    if let Ok(mut p) = parts.get_mut(demo.classic_torso) {
        p.set(g.clone());
    }
    if let (Ok(mut p), Some(d)) = (parts.get_mut(demo.mature_torso), skin_of(g, "Z", "torso")) {
        p.set(dress(g, d));
    }
}

fn reheat(clock: Res<HeatClock>, shots: Option<Res<Shots>>, mut demo: ResMut<Demo>, mut parts: Query<&mut VoxelPart>) {
    if shots.is_some() || clock.now < demo.next {
        return;
    }
    demo.next = clock.now + 3.5;
    let now = clock.now;
    cut_robot(&mut demo, now, &mut parts);
}

// ---------------------------------------------------------------- shots

#[derive(Resource)]
struct Shots {
    dir: PathBuf,
    /// which shot is next
    at: usize,
    /// when it is taken (seconds of app time); the first waits for the shaders
    next: f64,
    /// set up and waiting for the capture
    taken: bool,
}

/// (name, camera, where it looks, the turntables' angle)
fn shot_list() -> Vec<(&'static str, Vec3, Vec3, f32)> {
    vec![
        (
            "lineup-front",
            Vec3::new(0.0, 3.2, 10.5),
            Vec3::new(0.0, 1.7, -2.0),
            0.5,
        ),
        ("lineup-back", Vec3::new(0.0, 3.2, 10.5), Vec3::new(0.0, 1.7, -2.0), 3.6),
        ("fighters", Vec3::new(-1.8, 1.6, 4.6), Vec3::new(-1.8, 1.05, 0.0), 0.35),
        ("robots", Vec3::new(1.8, 1.6, 4.6), Vec3::new(1.8, 1.05, 0.0), 0.35),
        ("giant", Vec3::new(4.0, 4.6, 5.5), Vec3::new(0.0, 3.0, -6.5), 0.25),
        (
            "giant-side",
            Vec3::new(-9.5, 4.4, -1.5),
            Vec3::new(0.0, 3.0, -6.5),
            -0.9,
        ),
        ("robots-cut", Vec3::new(1.8, 1.9, 2.6), Vec3::new(1.8, 1.45, 0.0), 0.15),
        // the mature fighter alone, seen from the giant's side so nothing stands behind it (references for concept art)
        ("hero", Vec3::new(-0.7, 1.5, -4.2), Vec3::new(-0.9, 1.05, 0.0), 3.55),
        ("hero-side", Vec3::new(-1.7, 1.5, -4.1), Vec3::new(-0.9, 1.05, 0.0), 4.2),
    ]
}

#[allow(clippy::too_many_arguments)]
fn take_shots(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut shots: ResMut<Shots>,
    mut demo: ResMut<Demo>,
    mut parts: Query<&mut VoxelPart>,
    mut cam: Query<&mut Transform, (With<Camera3d>, Without<Turntable>)>,
    mut tables: Query<(&mut Transform, &Turntable)>,
    clock: Res<HeatClock>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs_f64();
    let list = shot_list();
    if shots.at >= list.len() {
        if now > shots.next {
            exit.write(AppExit::Success);
        }
        return;
    }
    let (name, eye, target, angle) = list[shots.at];
    if !shots.taken && now > shots.next - 1.0 {
        // set the view up a second before, and cut the robot so its chest glows red when the shot is taken
        for mut t in &mut cam {
            *t = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
        for (mut t, tt) in &mut tables {
            t.rotation = Quat::from_rotation_y(angle + tt.angle - 0.5);
        }
        let at = clock.now + 1.0 - 0.4;
        cut_robot(&mut demo, at, &mut parts);
        shots.taken = true;
    }
    if shots.taken && now > shots.next {
        let path = shots.dir.join(format!("{name}.png"));
        println!("shot {}", path.display());
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        shots.at += 1;
        shots.taken = false;
        shots.next = now + 2.0;
    }
}
