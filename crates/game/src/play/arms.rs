//! How the mallet, the gun, the mine launcher, their light and the killing blows look (src/armsview.js). Steel is
//! solid; laser light is heat: red with a white core. Cyan is the shield only. Each fighter carries its own weapons
//! and its own shots; the blasts of mines and the arcs of killing cuts belong to the whole field.
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use sim::mines::MINE;
use std::collections::VecDeque;

use super::plasma::{FireMaterial, FireU, Fx, Gain, lit};
use super::view::forms::{self, aim_q, along_z, bar, cylinder};
use super::view::{Bits, Cam, Dice, EventExt, Seen, ViewSet};
use crate::voxels::linear;

/// The weapons' colours (sRGB).
mod c {
    pub const STEEL: u32 = 0xc3cbd6;
    pub const DARK: u32 = 0x77808f;
    pub const INK: u32 = 0x20222e;
    pub const INK2: u32 = 0x343848;
    pub const BONE: u32 = 0xf3e9d2;
    pub const BONE2: u32 = 0xcdbf9f;
    pub const LASER: u32 = 0xff2a1a;
    pub const CORE: u32 = 0xfffaf8;
    pub const SHIELD: u32 = 0x49d8f5;
    pub const ICE: u32 = 0xf2ffff;
}

pub struct ArmsPlugin;

impl Plugin for ArmsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Kits>()
            .init_resource::<Field>()
            .add_systems(Startup, setup)
            .add_systems(Update, react.in_set(ViewSet::React))
            .add_systems(Update, (draw, field).in_set(ViewSet::Draw));
    }
}

/// The materials and meshes shared by every kit.
#[derive(Resource)]
struct Shop {
    mats: std::collections::HashMap<u32, Handle<StandardMaterial>>,
    bolt_core: Handle<Mesh>,
    bolt_core_mat: Handle<StandardMaterial>,
    bolt_shell_mat: Handle<StandardMaterial>,
    ball: Handle<Mesh>,
    sphere: Handle<Mesh>,
    ring: Handle<Mesh>,
}

fn setup(
    mut commands: Commands,
    gain: Res<Gain>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let g = gain.0;
    let mut m = std::collections::HashMap::new();
    for (hex, rough, metal) in [
        (c::STEEL, 0.28, 0.85),
        (c::DARK, 0.4, 0.6),
        (c::INK, 0.5, 0.3),
        (c::INK2, 0.45, 0.35),
        (c::BONE, 0.55, 0.05),
        (c::BONE2, 0.6, 0.05),
    ] {
        m.insert(
            hex,
            mats.add(StandardMaterial {
                base_color: Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8),
                perceptual_roughness: rough,
                metallic: metal,
                ..default()
            }),
        );
    }
    let shop = Shop {
        mats: m,
        bolt_core: meshes.add(along_z(cylinder(1.0, 1.0, 1.0, 8))),
        bolt_core_mat: mats.add(StandardMaterial {
            base_color: lit(c::CORE, 4.0 * g),
            unlit: true,
            ..default()
        }),
        bolt_shell_mat: mats.add(StandardMaterial {
            base_color: lit(c::LASER, 2.2 * g).with_alpha(0.55),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        ball: meshes.add(forms::ball(1)),
        sphere: meshes.add(forms::ball(3)),
        ring: meshes.add(forms::ring(0.92, 1.0, 64)),
    };
    commands.insert_resource(shop);
}

/// A laser part: the laser colour lit from within, `k` times as bright (its own material, as the JS changes each one's
/// glow on its own).
fn glow_mat(mats: &mut Assets<StandardMaterial>, k: f32) -> Handle<StandardMaterial> {
    mats.add(laser(c::LASER, k))
}
fn laser(hex: u32, k: f32) -> StandardMaterial {
    let l = linear(hex);
    StandardMaterial {
        base_color: Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8),
        emissive: LinearRgba::new(l[0] * k, l[1] * k, l[2] * k, 0.0),
        perceptual_roughness: 0.4,
        ..default()
    }
}

/// One fighter's weapons and shots.
struct Kit {
    mallet: Entity,
    head: Entity,
    glow: Entity,
    gun: Entity,
    cells: [Handle<StandardMaterial>; 3],
    launcher: Entity,
    lip: Handle<StandardMaterial>,
    mines: Vec<(Entity, Entity, Handle<StandardMaterial>)>,
    bolts: Vec<Entity>,
    beam: Entity,
    core: Entity,
    shell: Entity,
    ball: Entity,
    smear: Entity,
    smear_mesh: Handle<Mesh>,
    trail: VecDeque<(Vec3, Vec3, f64)>,
    roll: f32,
}

#[derive(Resource, Default)]
struct Kits(Vec<Kit>);

/// One solid part of a weapon: its mesh, its colour (sRGB, one of the shop's) and where it sits.
fn part(
    c: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    shop: &Shop,
    mesh: Mesh,
    colour: u32,
    at: Vec3,
) -> Entity {
    c.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(shop.mats[&colour].clone()),
        Transform::from_translation(at),
    ))
    .id()
}

fn lie(m: Mesh) -> Mesh {
    m.rotated_by(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
}

fn new_kit(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    shop: &Shop,
    g: f32,
) -> Kit {
    let v = Vec3::new;
    // mallet: a long dark haft and one big eight-sided steel head, bound in bone
    let h = sim::arms::arm("mallet").head.unwrap_or(0.72) as f32;
    let glow_m = glow_mat(mats, 1.6 * g);
    let (mut head, mut glow) = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
    let mallet = commands
        .spawn((Transform::IDENTITY, Visibility::Hidden, Name::new("mallet")))
        .with_children(|m| {
            part(
                m,
                meshes,
                shop,
                along_z(cylinder(0.036, 0.042, 1.62, 6)),
                c::INK,
                v(0.0, 0.0, -0.16),
            );
            for z in [-0.84, -0.4] {
                part(
                    m,
                    meshes,
                    shop,
                    along_z(cylinder(0.052, 0.052, 0.24, 6)),
                    c::BONE2,
                    v(0.0, 0.0, z),
                );
            }
            part(
                m,
                meshes,
                shop,
                along_z(cylinder(0.062, 0.05, 0.09, 6)),
                c::DARK,
                v(0.0, 0.0, -1.0),
            );
            head = m
                .spawn((Transform::from_xyz(0.0, 0.0, h), Visibility::Inherited))
                .with_children(|hd| {
                    part(hd, meshes, shop, lie(bar(0.4, 0.4, 0.5, 0.11)), c::DARK, Vec3::ZERO);
                    for s in [-1.0, 1.0] {
                        part(
                            hd,
                            meshes,
                            shop,
                            lie(bar(0.48, 0.48, 0.12, 0.13)),
                            c::STEEL,
                            v(s * 0.3, 0.0, 0.0),
                        );
                        part(
                            hd,
                            meshes,
                            shop,
                            lie(bar(0.43, 0.43, 0.05, 0.12)),
                            c::BONE,
                            v(s * 0.215, 0.0, 0.0),
                        );
                    }
                    part(hd, meshes, shop, bar(0.15, 0.15, 0.56, 0.04), c::INK2, Vec3::ZERO);
                    glow = hd
                        .spawn((
                            Mesh3d(meshes.add(lie(bar(0.425, 0.425, 0.09, 0.115)))),
                            MeshMaterial3d(glow_m.clone()),
                            Transform::IDENTITY,
                            Visibility::Hidden,
                        ))
                        .id();
                })
                .id();
        })
        .id();
    // gun: heavy stock, boxed body, a long barrel in a cage with the light showing through
    let cells = [0, 1, 2].map(|_| glow_mat(mats, 1.0 * g));
    let gun = commands
        .spawn((
            Transform::IDENTITY.with_scale(v(1.75, 1.6, 1.22)),
            Visibility::Hidden,
            Name::new("gun"),
        ))
        .with_children(|gg| {
            part(
                gg,
                meshes,
                shop,
                bar(0.17, 0.24, 0.66, 0.05),
                c::BONE,
                v(0.0, 0.02, -0.02),
            );
            part(
                gg,
                meshes,
                shop,
                bar(0.19, 0.12, 0.5, 0.03),
                c::INK,
                v(0.0, -0.09, 0.02),
            );
            part(
                gg,
                meshes,
                shop,
                bar(0.11, 0.2, 0.3, 0.03),
                c::INK2,
                v(0.0, -0.04, -0.48),
            );
            part(
                gg,
                meshes,
                shop,
                bar(0.13, 0.25, 0.07, 0.03),
                c::BONE2,
                v(0.0, -0.04, -0.64),
            );
            part(gg, meshes, shop, bar(0.07, 0.07, 0.5, 0.02), c::INK, v(0.0, 0.2, 0.0));
            part(
                gg,
                meshes,
                shop,
                bar(0.09, 0.1, 0.18, 0.03),
                c::DARK,
                v(0.0, 0.25, 0.06),
            );
            part(
                gg,
                meshes,
                shop,
                along_z(cylinder(0.048, 0.048, 0.62, 8)),
                c::STEEL,
                v(0.0, 0.02, 0.6),
            );
            for z in [0.4, 0.56, 0.72] {
                part(
                    gg,
                    meshes,
                    shop,
                    along_z(cylinder(0.1, 0.1, 0.06, 8)),
                    c::INK2,
                    v(0.0, 0.02, z),
                );
            }
            part(
                gg,
                meshes,
                shop,
                along_z(cylinder(0.12, 0.085, 0.14, 8)),
                c::DARK,
                v(0.0, 0.02, 0.9),
            );
            part(
                gg,
                meshes,
                shop,
                bar(0.06, 0.2, 0.08, 0.02),
                c::INK,
                v(0.0, -0.2, -0.36),
            );
            part(gg, meshes, shop, bar(0.06, 0.2, 0.08, 0.02), c::INK, v(0.0, -0.17, 0.2));
            for (i, z) in [-0.17, -0.03, 0.11].into_iter().enumerate() {
                gg.spawn((
                    Mesh3d(meshes.add(bar(0.185, 0.1, 0.09, 0.03))),
                    MeshMaterial3d(cells[i].clone()),
                    Transform::from_xyz(0.0, 0.05, z),
                ));
            }
        })
        .id();
    // mine launcher: a stubby wide barrel over a revolving drum of mines, bone stock
    let lip = glow_mat(mats, 0.6 * g);
    let launcher = commands
        .spawn((
            Transform::IDENTITY.with_scale(v(1.3, 1.3, 1.25)),
            Visibility::Hidden,
            Name::new("launcher"),
        ))
        .with_children(|l| {
            part(l, meshes, shop, bar(0.16, 0.2, 0.5, 0.05), c::BONE, v(0.0, 0.0, -0.18));
            part(
                l,
                meshes,
                shop,
                bar(0.11, 0.2, 0.08, 0.03),
                c::BONE2,
                v(0.0, -0.03, -0.46),
            );
            part(
                l,
                meshes,
                shop,
                bar(0.06, 0.18, 0.08, 0.02),
                c::INK,
                v(0.0, -0.17, -0.2),
            );
            part(
                l,
                meshes,
                shop,
                along_z(cylinder(0.15, 0.15, 0.22, 6)),
                c::INK2,
                v(0.0, 0.02, 0.06),
            );
            for i in 0..6 {
                let a = i as f32 / 6.0 * std::f32::consts::TAU;
                let at = v(a.cos() * 0.1, 0.02 + a.sin() * 0.1, 0.06);
                part(l, meshes, shop, along_z(cylinder(0.045, 0.045, 0.23, 6)), c::DARK, at);
            }
            part(
                l,
                meshes,
                shop,
                along_z(cylinder(0.105, 0.115, 0.5, 8)),
                c::STEEL,
                v(0.0, 0.06, 0.4),
            );
            part(
                l,
                meshes,
                shop,
                along_z(cylinder(0.125, 0.125, 0.07, 8)),
                c::INK,
                v(0.0, 0.06, 0.62),
            );
            l.spawn((
                Mesh3d(meshes.add(along_z(cylinder(0.127, 0.127, 0.025, 8)))),
                MeshMaterial3d(lip.clone()),
                Transform::from_xyz(0.0, 0.06, 0.58),
            ));
        })
        .id();
    // a sticky mine: a dark puck on four claws, bone band, one light that blinks faster as it is about to go
    let mut mines = Vec::new();
    for _ in 0..12 {
        let lm = glow_mat(mats, 1.6 * g);
        let mut light = Entity::PLACEHOLDER;
        let e = commands
            .spawn((Transform::IDENTITY, Visibility::Hidden, Name::new("mine")))
            .with_children(|mm| {
                part(
                    mm,
                    meshes,
                    shop,
                    along_z(cylinder(0.11, 0.12, 0.07, 8)),
                    c::INK2,
                    v(0.0, 0.0, 0.035),
                );
                part(
                    mm,
                    meshes,
                    shop,
                    along_z(cylinder(0.122, 0.122, 0.025, 8)),
                    c::BONE2,
                    v(0.0, 0.0, 0.03),
                );
                part(
                    mm,
                    meshes,
                    shop,
                    along_z(cylinder(0.05, 0.06, 0.03, 8)),
                    c::DARK,
                    v(0.0, 0.0, 0.08),
                );
                for i in 0..4 {
                    let a = i as f32 / 4.0 * std::f32::consts::TAU + 0.78;
                    mm.spawn((
                        Mesh3d(meshes.add(bar(0.025, 0.025, 0.09, 0.005))),
                        MeshMaterial3d(shop.mats[&c::INK].clone()),
                        Transform::from_xyz(a.cos() * 0.12, a.sin() * 0.12, 0.0).with_rotation(Quat::from_euler(
                            EulerRot::XYZ,
                            a.sin() * 0.9,
                            -a.cos() * 0.9,
                            0.0,
                        )),
                    ));
                }
                light = mm
                    .spawn((
                        Mesh3d(meshes.add(along_z(cylinder(0.03, 0.03, 0.03, 6)))),
                        MeshMaterial3d(lm.clone()),
                        Transform::from_xyz(0.0, 0.0, 0.1),
                    ))
                    .id();
            })
            .id();
        mines.push((e, light, lm));
    }
    // laser light: a hard white core in a flat red shell
    let mut bolts = Vec::new();
    for _ in 0..16 {
        let e = commands
            .spawn((
                Transform::IDENTITY,
                Visibility::Hidden,
                NoFrustumCulling,
                Name::new("bolt"),
            ))
            .with_children(|b| {
                b.spawn((
                    Mesh3d(shop.bolt_core.clone()),
                    MeshMaterial3d(shop.bolt_core_mat.clone()),
                    Transform::from_scale(v(0.05, 0.05, 1.0)),
                    NotShadowCaster,
                    NoFrustumCulling,
                ));
                b.spawn((
                    Mesh3d(shop.bolt_core.clone()),
                    MeshMaterial3d(shop.bolt_shell_mat.clone()),
                    Transform::from_scale(v(0.1, 0.1, 1.12)),
                    NotShadowCaster,
                    NoFrustumCulling,
                ));
            })
            .id();
        bolts.push(e);
    }
    let mut core = Entity::PLACEHOLDER;
    let mut shell = Entity::PLACEHOLDER;
    let beam = commands
        .spawn((
            Transform::IDENTITY,
            Visibility::Hidden,
            NoFrustumCulling,
            Name::new("beam"),
        ))
        .with_children(|b| {
            core = b
                .spawn((
                    Mesh3d(shop.bolt_core.clone()),
                    MeshMaterial3d(shop.bolt_core_mat.clone()),
                    Transform::IDENTITY,
                    NotShadowCaster,
                    NoFrustumCulling,
                ))
                .id();
            shell = b
                .spawn((
                    Mesh3d(shop.bolt_core.clone()),
                    MeshMaterial3d(shop.bolt_shell_mat.clone()),
                    Transform::IDENTITY,
                    NotShadowCaster,
                    NoFrustumCulling,
                ))
                .id();
        })
        .id();
    let ball = commands
        .spawn((
            Mesh3d(shop.ball.clone()),
            MeshMaterial3d(shop.bolt_core_mat.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
        ))
        .id();
    // a pale smear behind the mallet head
    let smear_mesh = meshes.add(forms::empty(false));
    let smear = commands
        .spawn((
            Mesh3d(smear_mesh.clone()),
            MeshMaterial3d(mats.add(StandardMaterial {
                base_color: lit(0xfffaf0, 1.2 * g).with_alpha(0.42),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                double_sided: true,
                cull_mode: None,
                ..default()
            })),
            Transform::IDENTITY,
            NotShadowCaster,
            NoFrustumCulling,
        ))
        .id();
    Kit {
        mallet,
        head,
        glow,
        gun,
        cells,
        launcher,
        lip,
        mines,
        bolts,
        beam,
        core,
        shell,
        ball,
        smear,
        smear_mesh,
        trail: VecDeque::new(),
        roll: 0.0,
    }
}

const N: usize = 26;

/// Each fighter's weapons and shots, as if it were the only one.
#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    seen: Res<Seen>,
    shop: Res<Shop>,
    gain: Res<Gain>,
    mut kits: ResMut<Kits>,
    mut fx: ResMut<Fx>,
    mut dice: ResMut<Dice>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut tf: Query<(&mut Transform, &mut Visibility)>,
) {
    let g = gain.0;
    let (dt, now) = (seen.dt, seen.time);
    while kits.0.len() < seen.crew.len() {
        let k = new_kit(&mut commands, &mut meshes, &mut mats, &shop, g);
        kits.0.push(k);
    }
    let show = |tf: &mut Query<(&mut Transform, &mut Visibility)>, e: Entity, on: bool| {
        if let Ok((_, mut v)) = tf.get_mut(e) {
            let want = if on { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
    };
    let put = |tf: &mut Query<(&mut Transform, &mut Visibility)>, e: Entity, p: Vec3, q: Quat| {
        if let Ok((mut t, _)) = tf.get_mut(e) {
            t.translation = p;
            t.rotation = q;
        }
    };
    for (i, k) in kits.0.iter_mut().enumerate() {
        if seen.reset {
            k.trail.clear();
        }
        let Some(f) = seen.crew.get(i) else {
            for e in [k.mallet, k.gun, k.launcher, k.ball, k.beam, k.smear] {
                show(&mut tf, e, false);
            }
            for &(e, _, _) in &k.mines {
                show(&mut tf, e, false);
            }
            for &e in &k.bolts {
                show(&mut tf, e, false);
            }
            continue;
        };
        let (p, q) = (f.wp, f.wq);
        let d = q * Vec3::Z;
        let (mv, gv, lv) = (f.arm == "mallet", f.arm == "gun", f.arm == "mines");
        show(&mut tf, k.mallet, mv);
        show(&mut tf, k.gun, gv);
        show(&mut tf, k.launcher, lv);
        if lv {
            put(&mut tf, k.launcher, p, aim_q(d, Vec3::Y));
            if let Some(mut m) = mats.get_mut(&k.lip) {
                *m = laser(c::LASER, if f.mode == "fire" { 1.6 } else { 0.6 } * g);
            }
        }
        if mv {
            // the striking face leads the way the head is travelling
            let flat = if ["windup", "swing", "charge", "recover"].contains(&f.mode) && !f.over {
                1.0
            } else {
                0.0
            };
            k.roll += (flat - k.roll) * (dt * 14.0).min(1.0);
            let yaw = |a: f64| Vec3::new(a.sin() as f32, 0.0, a.cos() as f32);
            let up = if d.y.abs() > 0.98 {
                yaw(f.facing + std::f64::consts::PI)
            } else {
                Vec3::Y
            };
            put(&mut tf, k.mallet, p, aim_q(d, up));
            if let Ok((mut t, _)) = tf.get_mut(k.head) {
                t.rotation = Quat::from_rotation_z((1.0 - k.roll) * std::f32::consts::FRAC_PI_2);
            }
            let load = if ["charge", "swing", "leap"].contains(&f.mode) {
                f.load as f32
            } else {
                0.0
            };
            let on = if load >= 1.0 {
                0.75 + 0.25 * (now as f32 * 40.0).sin()
            } else {
                load
            };
            show(&mut tf, k.glow, on > 0.02);
            if let Ok((mut t, _)) = tf.get_mut(k.glow) {
                t.scale = Vec3::new(0.4 + on * 1.5, 1.01 + on * 0.05, 1.01 + on * 0.05);
            }
        }
        if dt > 0.0 {
            if mv && f.striking {
                k.trail.push_front((p + d * 0.45, p + d * 0.98, now));
            }
            while k.trail.len() > N || k.trail.back().is_some_and(|s| now - s.2 > 0.13) {
                k.trail.pop_back();
            }
        }
        if let Some(mut m) = meshes.get_mut(&k.smear_mesh) {
            if k.trail.len() < 2 {
                *m = forms::empty(false);
            } else {
                let mut b = forms::Build::default();
                for s in &k.trail {
                    let kk = ((now - s.2) / 0.13) as f32;
                    let mid = s.0.lerp(s.1, 0.5);
                    b.vert(s.0.lerp(mid, kk), Vec3::Y, [0.0, 0.0]);
                    b.vert(s.1.lerp(mid, kk), Vec3::Y, [0.0, 0.0]);
                }
                for i in 0..(k.trail.len() - 1) as u32 {
                    b.idx
                        .extend([i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2]);
                }
                *m = b.mesh();
            }
        }
        let load = if f.mode == "charge" && gv { f.load as f32 } else { 0.0 };
        let beam = f.beam;
        if gv {
            put(&mut tf, k.gun, p, aim_q(d, Vec3::Y));
            for (n, cell) in k.cells.iter().enumerate() {
                let l = if beam.is_some() || f.mode != "charge" {
                    1.0
                } else if f.load * 3.0 > n as f64 {
                    if f.load >= 1.0 {
                        0.7 + 0.3 * (now as f32 * 45.0).sin()
                    } else {
                        1.0
                    }
                } else {
                    0.12
                };
                if let Some(mut m) = mats.get_mut(cell) {
                    *m = if l < 0.3 {
                        laser(c::INK2, l * 0.3 * g)
                    } else {
                        laser(c::LASER, l * g)
                    };
                }
            }
        }
        let muzzle = sim::arms::arm("gun").muzzle.unwrap_or(1.2) as f32;
        let mz = p + d * muzzle;
        let ball_on = load > 0.03 || beam.is_some();
        show(&mut tf, k.ball, ball_on);
        if ball_on {
            let s = match beam {
                Some((_, r)) => r * 1.25,
                None => {
                    0.04 + load * 0.13
                        + if load >= 1.0 {
                            (now as f32 * 50.0).sin() * 0.02
                        } else {
                            0.0
                        }
                }
            };
            if let Ok((mut t, _)) = tf.get_mut(k.ball) {
                t.translation = mz;
                t.scale = Vec3::splat(s);
            }
            if load > 0.0 && dice.next() < dt * 40.0 {
                let o = Vec3::new(dice.r(1.0), dice.r(1.0), dice.r(1.0)).normalize_or(Vec3::Y) * 0.7;
                fx.spark(mz + o, o * -4.0, Some(c::LASER), &mut dice);
            }
        }
        show(&mut tf, k.beam, beam.is_some());
        if let Some((b, r)) = beam {
            let dir = b - mz;
            let l = dir.length();
            let w = 1.0 + 0.1 * (now as f32 * 70.0).sin();
            put(&mut tf, k.beam, mz + dir * 0.5, forms::face(dir));
            let r = r * (f.t as f32 / 0.06).min(1.0);
            if let Ok((mut t, _)) = tf.get_mut(k.core) {
                t.scale = Vec3::new(r * 0.55 * w, r * 0.55 * w, l);
            }
            if let Ok((mut t, _)) = tf.get_mut(k.shell) {
                t.scale = Vec3::new(r * 1.15 * w, r * 1.15 * w, l);
            }
        }
        // this fighter's bolts
        let mut mine_bolts = seen.bolts.iter().filter(|b| b.by == f.i);
        for &e in &k.bolts {
            let Some(b) = mine_bolts.next() else {
                show(&mut tf, e, false);
                continue;
            };
            show(&mut tf, e, true);
            let dir = b.v.normalize_or(Vec3::Z);
            let len = (b.t * 42.0 + 0.15).min(1.15);
            if let Ok((mut t, _)) = tf.get_mut(e) {
                t.translation = b.p - dir * len / 2.0;
                t.rotation = forms::face(dir);
                t.scale = Vec3::new(1.0, 1.0, len);
            }
        }
        // this fighter's mines
        let mut mine_list = seen.mines.iter().filter(|m| m.by == f.i);
        for (e, light, lm) in &k.mines {
            let Some(m) = mine_list.next() else {
                show(&mut tf, *e, false);
                continue;
            };
            show(&mut tf, *e, true);
            let q = match m.n {
                Some(n) => forms::face(n),
                None => Quat::from_euler(EulerRot::XYZ, m.t * 9.0, m.t * 4.0, 0.0),
            };
            put(&mut tf, *e, m.p, q);
            let left = m.fuse.max(0.0);
            let on = !m.stuck || (now as f32 * (9.0 + (MINE::FUSE as f32 - left) * 34.0)).sin() > 0.0;
            let white = on && left < 0.4 && m.stuck;
            if let Some(mut mat) = mats.get_mut(lm) {
                *mat = laser(if white { c::CORE } else { c::LASER }, if on { 1.6 * g } else { 0.0 });
            }
            if let Ok((mut t, _)) = tf.get_mut(*light) {
                t.scale = Vec3::splat(if on { 1.3 } else { 0.8 });
            }
        }
    }
}

// ---------------------------------------------------------------- blasts and arcs, and the events

struct Blast {
    t: f32,
    p: Vec3,
    fire: Entity,
    fire_mat: Handle<FireMaterial>,
    ring: Entity,
    ring_mat: Handle<StandardMaterial>,
    shell: Entity,
    shell_mat: Handle<StandardMaterial>,
}

struct Arc {
    e: Entity,
    mat: Handle<FireMaterial>,
    t: f32,
    life: f32,
}

/// What burns in the field for a moment: mines going off, and the arcs of killing cuts.
#[derive(Resource, Default)]
struct Field {
    blasts: Vec<Blast>,
    arcs: Vec<Arc>,
    want_blasts: Vec<Vec3>,
    want_arcs: Vec<(Mesh, f32)>,
}

/// The cut itself: a blade of fire swept across the whole plane.
fn arc_mesh(p: Vec3, e: Vec3, side: Vec3, r_far: f32, way: f32) -> Mesh {
    let (n, span) = (40, 1.35f32);
    let mut b = forms::Build::default();
    for i in 0..=n {
        for r in [1.1f32, r_far] {
            let u = i as f32 / n as f32;
            let th = (u * 2.0 - 1.0) * span * way;
            let reach = if r > 2.0 {
                r * (1.0 - 0.35 * (u * 2.0 - 1.0).abs().powi(2))
            } else {
                r
            };
            let v = p + e * th.cos() * reach + side * th.sin() * reach;
            b.vert(v, Vec3::Y, [u, if r > 2.0 { 1.0 } else { 0.0 }]);
        }
    }
    for i in 0..n as u32 {
        b.idx
            .extend([i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2]);
    }
    b.mesh()
}

/// The weapons' events (the JS `Arms.react`).
fn react(
    seen: Res<Seen>,
    mut fx: ResMut<Fx>,
    mut field: ResMut<Field>,
    mut cam: ResMut<Cam>,
    mut bits: ResMut<Bits>,
    mut dice: ResMut<Dice>,
) {
    let dice = &mut *dice;
    let kick = |cam: &mut Cam, k: f32| cam.shake = cam.shake.max(k);
    for e in &seen.events {
        let p = e.p("p");
        match e.kind {
            "shot" => {
                let dd = e.p("d");
                fx.ring(p, dd, 0.34, c::LASER);
                for _ in 0..5 {
                    let v = dd * 8.0 + Vec3::new(dice.r(6.0), dice.r(6.0) + 1.0, dice.r(6.0));
                    fx.spark(p, v, Some(c::LASER), dice);
                }
                kick(&mut cam, 0.05);
            }
            "beam" => kick(&mut cam, 0.2),
            "burn" => {
                let n = e.p("n");
                for i in 0..5 {
                    let v = n * 6.0 + Vec3::new(dice.r(13.0), dice.r(11.0) + 3.0, dice.r(13.0));
                    fx.spark(p, v, if i % 2 == 1 { Some(c::LASER) } else { None }, dice);
                }
                fx.puff(p, 0.4, 0.14, dice);
                kick(&mut cam, 0.07);
            }
            "scorch" => {
                let n = e.p("n");
                let ground = e.flag("ground").unwrap_or(false);
                fx.puff(p, if ground { 0.3 } else { 0.42 }, 0.16, dice);
                fx.ring(p, n, 0.4, c::LASER);
                for i in 0..8u32 {
                    let v = n * 5.0 + Vec3::new(dice.r(10.0), dice.r(9.0) + 3.0, dice.r(10.0));
                    fx.spark(p, v, if i.is_multiple_of(3) { Some(c::LASER) } else { None }, dice);
                }
                kick(&mut cam, 0.06);
            }
            "pound" => {
                let (dir, power) = (e.p("dir"), e.n("power"));
                fx.ring(p, dir, 0.7 + power * 0.7, 0xfffaf0);
                if power > 1.6 {
                    fx.ring(p, dir, 1.0 + power, c::LASER);
                }
                bits.dust(p, 14, 6.0, dice);
                kick(&mut cam, 0.2 + power * 0.12);
            }
            "solid" => {
                let n = e.p("n");
                fx.ring(p, n, 1.7, c::ICE);
                fx.ring(p, n, 1.1, c::SHIELD);
                for _ in 0..18 {
                    let v = n * 7.0 + Vec3::new(dice.r(13.0), dice.r(11.0) + 2.0, dice.r(13.0));
                    fx.spark(p, v, Some(c::SHIELD), dice);
                }
                kick(&mut cam, 0.2);
            }
            "broken" => {
                for _ in 0..10 {
                    let v = Vec3::new(dice.r(9.0), dice.r(7.0) + 3.0, dice.r(9.0));
                    fx.spark(p, v, Some(c::SHIELD), dice);
                }
                kick(&mut cam, 0.14);
            }
            "chips" => {
                if let Some((pts, dir, s, rust)) = super::view::bits::chips_of(e) {
                    bits.chips(&pts, dir, s, rust, dice);
                }
            }
            "equip" => fx.ring(p, Vec3::Y, 0.8, 0xf3e9d2),
            "lob" => {
                fx.ring(p, e.p("d"), 0.4, 0xfffaf0);
                fx.puff(p, 0.35, 0.2, dice);
                kick(&mut cam, 0.06);
            }
            "stick" => {
                let n = e.p("n");
                fx.ring(p, n, 0.3, c::LASER);
                for _ in 0..4 {
                    let v = n * 3.0 + Vec3::new(dice.r(4.0), dice.r(4.0) + 1.0, dice.r(4.0));
                    fx.spark(p, v, Some(c::LASER), dice);
                }
            }
            "trigger" => fx.ring(p, Vec3::Y, 0.6, c::LASER),
            "blast" => {
                // white-hot in the middle, red outside, and a pale shockwave running out along the ground and
                // through the air at the speed the physics uses
                field.want_blasts.push(p);
                for i in 0..34 {
                    let v = Vec3::new(dice.r(2.0), dice.r(2.0) + 0.45, dice.r(2.0)).normalize_or(Vec3::Y)
                        * (7.0 + dice.next() * 12.0);
                    let tint = [c::CORE, c::LASER, 0xb80d08][i % 3];
                    fx.spark(p, v, Some(tint), dice);
                }
                if p.y < 1.2 {
                    bits.dust(Vec3::new(p.x, 0.0, p.z), 26, 10.0, dice);
                }
                let near = (1.0 - cam.focus.distance(p) / 14.0).max(0.0);
                kick(&mut cam, 0.25 + 0.35 * near);
            }
            "zdie" => {
                // a robot's end, the same three ways as the giant's, smaller
                kick(&mut cam, 0.14);
                let (at, dir) = (e.p("at"), e.p("dir"));
                match e.text("kind").unwrap_or("") {
                    "cut" => {
                        let way = e.num("way").unwrap_or(1.0) as f32;
                        field
                            .want_arcs
                            .push((arc_mesh(p, e.p("e"), e.p("side"), e.n("R"), way), 0.3));
                    }
                    "blunt" => {
                        fx.ring(at, dir, 1.1, 0xfffaf0);
                        bits.dust(at, 18, 6.0, dice);
                    }
                    _ => {
                        fx.ring(at, dir, 0.45, c::LASER);
                        fx.ring(at + dir * 0.5, dir, 0.3, c::CORE);
                        for _ in 0..14 {
                            let v = dir * (9.0 + dice.next() * 8.0)
                                + Vec3::new(dice.r(6.0), dice.r(6.0) + 2.0, dice.r(6.0));
                            fx.spark(at, v, None, dice);
                        }
                    }
                }
            }
            "finish" => {
                kick(&mut cam, 0.6);
                let big = e.n("R");
                match e.text("kind").unwrap_or("") {
                    "cut" => {
                        let way = e.num("way").or(e.num("dir")).unwrap_or(1.0) as f32;
                        field
                            .want_arcs
                            .push((arc_mesh(p, e.p("e"), e.p("side"), big, way), 0.42));
                    }
                    "blunt" => {
                        let dir = e.p("dir");
                        for i in 0..3 {
                            fx.ring(
                                p,
                                if i > 0 { Vec3::Y } else { dir },
                                big * (1.4 + i as f32 * 0.9),
                                0xfffaf0,
                            );
                        }
                        bits.dust(p, 60, 14.0, dice);
                    }
                    "pierce" => {
                        let dir = e.p("dir");
                        for i in 0..4 {
                            let colour = if i % 2 == 1 { c::CORE } else { c::LASER };
                            fx.ring(p + dir * (i as f32 * 0.8), dir, 0.9 + i as f32 * 0.45, colour);
                        }
                        for _ in 0..50 {
                            let v = dir * (12.0 + dice.next() * 12.0)
                                + Vec3::new(dice.r(9.0), dice.r(9.0) + 2.0, dice.r(9.0));
                            fx.spark(p + dir * 2.0, v, None, dice);
                        }
                        fx.puff(p, 1.5, 0.3, dice);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// Blasts and arcs: made, grown, burnt out.
#[allow(clippy::too_many_arguments)]
fn field(
    mut commands: Commands,
    seen: Res<Seen>,
    shop: Res<Shop>,
    gain: Res<Gain>,
    mut field: ResMut<Field>,
    mut dice: ResMut<Dice>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fires: ResMut<Assets<FireMaterial>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut tf: Query<(&mut Transform, &mut Visibility)>,
) {
    let field = &mut *field;
    let (dt, now, g) = (seen.dt, seen.time as f32, gain.0);
    let place = seen.map == "deep" || seen.map == "hall";
    if seen.reset {
        for b in field.blasts.drain(..) {
            for e in [b.fire, b.ring, b.shell] {
                commands.entity(e).despawn();
            }
        }
        for a in field.arcs.drain(..) {
            commands.entity(a.e).despawn();
        }
    }
    for p in std::mem::take(&mut field.want_blasts) {
        let fire_mat = fires.add(FireMaterial {
            u: FireU {
                kind: 3,
                seed: dice.next() * 40.0,
                gain: g,
                c: p.extend(0.3),
                ..default()
            },
        });
        let fire = commands
            .spawn((
                Mesh3d(shop.sphere.clone()),
                MeshMaterial3d(fire_mat.clone()),
                Transform::from_translation(p).with_scale(Vec3::splat(0.3)),
                NotShadowCaster,
                NoFrustumCulling,
            ))
            .id();
        let pale = |op: f32| StandardMaterial {
            base_color: lit(0xfffaf0, 1.4 * g).with_alpha(op),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            ..default()
        };
        let shell_mat = mats.add(pale(0.1));
        let shell = commands
            .spawn((
                Mesh3d(shop.ball.clone()),
                MeshMaterial3d(shell_mat.clone()),
                Transform::from_translation(p).with_scale(Vec3::splat(0.05)),
                NotShadowCaster,
                NoFrustumCulling,
            ))
            .id();
        let ring_mat = mats.add(pale(0.85));
        let y = if place { p.y } else { p.y.min(0.06) + 0.02 };
        let ring = commands
            .spawn((
                Mesh3d(shop.ring.clone()),
                MeshMaterial3d(ring_mat.clone()),
                Transform::from_xyz(p.x, y, p.z)
                    .with_rotation(forms::face(Vec3::Y))
                    .with_scale(Vec3::splat(0.05)),
                NotShadowCaster,
                NoFrustumCulling,
            ))
            .id();
        field.blasts.push(Blast {
            t: 0.0,
            p,
            fire,
            fire_mat,
            ring,
            ring_mat,
            shell,
            shell_mat,
        });
    }
    for (mesh, life) in std::mem::take(&mut field.want_arcs) {
        let mat = fires.add(FireMaterial {
            u: FireU {
                kind: 4,
                gain: g,
                ..default()
            },
        });
        let e = commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mat.clone()),
                Transform::IDENTITY,
                NotShadowCaster,
                NoFrustumCulling,
            ))
            .id();
        field.arcs.push(Arc { e, mat, t: 0.0, life });
    }
    let (big, wave) = (MINE::R as f32, MINE::WAVE as f32);
    field.blasts.retain_mut(|b| {
        b.t += dt;
        let t = b.t;
        if t > 0.6 {
            for e in [b.fire, b.ring, b.shell] {
                commands.entity(e).despawn();
            }
            return false;
        }
        let r = (t * wave).min(big);
        let s = 0.3 + 0.62 * (t / 0.1).min(1.0).sqrt() + t * 0.4;
        if let Ok((mut tr, mut v)) = tf.get_mut(b.fire) {
            tr.scale = Vec3::splat(s);
            *v = if t < 0.45 {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        if let Some(mut m) = fires.get_mut(&b.fire_mat) {
            m.u.k = (t / 0.45).min(1.0);
            m.u.t = now;
            m.u.c = b.p.extend(s);
        }
        if let Ok((mut tr, _)) = tf.get_mut(b.ring) {
            tr.scale = Vec3::splat(r.max(0.05));
        }
        if let Some(mut m) = mats.get_mut(&b.ring_mat) {
            let op = (0.85 * (1.0 - (t - big / wave).max(0.0) * 3.0)).max(0.0);
            m.base_color = m.base_color.with_alpha(op);
        }
        if let Ok((mut tr, _)) = tf.get_mut(b.shell) {
            tr.scale = Vec3::splat(r.max(0.05));
        }
        if let Some(mut m) = mats.get_mut(&b.shell_mat) {
            let op = if r < big { 0.1 * (1.0 - r / big) } else { 0.0 };
            m.base_color = m.base_color.with_alpha(op);
        }
        true
    });
    field.arcs.retain_mut(|x| {
        x.t += dt;
        let k = x.t / x.life;
        if k >= 1.0 {
            commands.entity(x.e).despawn();
            return false;
        }
        if let Some(mut m) = fires.get_mut(&x.mat) {
            m.u.k = k;
            m.u.t = now;
        }
        true
    });
}
