//! How the mallet, the gun, their light and the killing blows look (src/armsview.js). Steel is solid; laser light is
//! heat: red with a white core. Cyan is the shield only. Each fighter carries its own weapons and its own shots; the
//! arcs of killing cuts belong to the whole field. The lightning charges are drawn in play::charges.
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::VecDeque;

use super::plasma::{FireMaterial, FireU, Fx, Gain, lit};
use super::view::forms::{self, aim_q, along_z, bar, cylinder};
use super::view::{Bits, Cam, Dice, EventExt, Seen, ViewSet};
use crate::voxels::linear;

mod charges;
mod ablate;
mod pinch;
mod whip;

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
    /// the pinch's coil windings
    pub const COPPER: u32 = 0xb8743e;
    pub const COPPER2: u32 = 0x7a4626;
}

pub struct ArmsPlugin;

impl Plugin for ArmsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Kits>()
            .init_resource::<Field>()
            .init_resource::<CutterLasers>()
            .add_systems(Startup, setup)
            .add_systems(Update, react.in_set(ViewSet::React))
            .add_systems(Update, (draw, field, cutter_lasers).in_set(ViewSet::Draw))
            .add_plugins((charges::ChargesPlugin, whip::WhipPlugin, pinch::PinchPlugin, ablate::AblatePlugin));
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
        (c::COPPER, 0.35, 0.9),
        (c::COPPER2, 0.45, 0.8),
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
    };
    commands.insert_resource(shop);
}

/// A laser part: the laser colour lit from within, `k` times as bright (its own material, as the JS changes each one's
/// glow on its own).
/// The pinch's light: pale electric blue, the colour of current (cyan is the shield's alone).
const PINCH: u32 = 0x8fb6ff;
fn pinch_light(mats: &mut Assets<StandardMaterial>, k: f32) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial {
        base_color: lit(PINCH, 0.6),
        emissive: lit(PINCH, k).into(),
        perceptual_roughness: 0.4,
        ..default()
    })
}
/// The laser's diode light (violet: cyan is the shield's), its sapphire lens, and the red its fins glow with heat.
const DIODE: u32 = 0x9a8cff;
const LENS: u32 = 0x4a7dff;
const FIN_HOT: u32 = 0xff3a1a;
fn laser_light(mats: &mut Assets<StandardMaterial>, hex: u32, k: f32) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial {
        base_color: lit(hex, 1.0),
        emissive: lit(hex, k).into(),
        perceptual_roughness: 0.3,
        ..default()
    })
}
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

/// The cutters' lasers (sim::cutter), one pooled line per cutter that aims or fires. Aiming: a thin faint red line,
/// the tell. Firing: the beam, a white core in a red shell, flickering, with sparks spitting from the lens.
#[derive(Resource, Default)]
struct CutterLasers {
    /// each line: the aim line, the beam's core, its shell
    lines: Vec<[Entity; 3]>,
    aim: Option<Handle<StandardMaterial>>,
}

/// How thick a cutter's lines are (m): the aim line, and the beam (its core and shell are fractions of it, as the
/// fighter's are).
const CUT_AIM_R: f32 = 0.012;
const CUT_BEAM_R: f32 = 0.08;

#[allow(clippy::too_many_arguments)]
fn cutter_lasers(
    mut commands: Commands,
    seen: Res<Seen>,
    shop: Res<Shop>,
    gain: Res<Gain>,
    mut pool: ResMut<CutterLasers>,
    mut fx: ResMut<Fx>,
    mut dice: ResMut<Dice>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut tf: Query<(&mut Transform, &mut Visibility)>,
) {
    let g = gain.0;
    let aim_mat = pool
        .aim
        .get_or_insert_with(|| {
            mats.add(StandardMaterial {
                base_color: lit(c::LASER, 1.6 * g).with_alpha(0.45),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                ..default()
            })
        })
        .clone();
    let lasers: Vec<_> = seen.mobs.iter().filter_map(|z| z.laser).collect();
    while pool.lines.len() < lasers.len() {
        let mut one = |mat: Handle<StandardMaterial>| {
            commands
                .spawn((
                    Mesh3d(shop.bolt_core.clone()),
                    MeshMaterial3d(mat),
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    NotShadowCaster,
                    NoFrustumCulling,
                ))
                .id()
        };
        let line = [one(aim_mat.clone()), one(shop.bolt_core_mat.clone()), one(shop.bolt_shell_mat.clone())];
        pool.lines.push(line);
    }
    let (dt, now) = (seen.dt, seen.time as f32);
    for (i, line) in pool.lines.iter().enumerate() {
        let l = lasers.get(i);
        // which of the three show, and how thick each is
        let on = [l.is_some_and(|l| !l.firing), l.is_some_and(|l| l.firing), l.is_some_and(|l| l.firing)];
        for (k, &e) in line.iter().enumerate() {
            let Ok((mut t, mut v)) = tf.get_mut(e) else { continue };
            let want = if on[k] { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
            let Some(l) = l.filter(|_| on[k]) else { continue };
            let dir = l.b - l.a;
            let len = dir.length().max(0.01);
            let w = 1.0 + 0.12 * (now * 70.0 + i as f32).sin();
            let r = match k {
                0 => CUT_AIM_R * l.show,
                1 => CUT_BEAM_R * 0.55 * w,
                _ => CUT_BEAM_R * 1.15 * w,
            };
            t.translation = l.a + dir * 0.5;
            t.rotation = forms::face(dir);
            t.scale = Vec3::new(r, r, len);
        }
        if let Some(l) = l.filter(|l| l.firing)
            && dice.next() < dt * 30.0
        {
            let o = Vec3::new(dice.r(1.0), dice.r(1.0), dice.r(1.0)).normalize_or(Vec3::Y) * 0.4;
            fx.spark(l.a + o * 0.3, o * 4.0, Some(c::LASER), &mut dice);
        }
    }
}

/// One fighter's weapons and shots.
struct Kit {
    mallet: Entity,
    head: Entity,
    glow: Entity,
    /// the pinch's bank cells, and the light round its coil faces
    bank: [Handle<StandardMaterial>; 5],
    faces: Handle<StandardMaterial>,
    gun: Entity,
    /// the laser's diode cells, its heat sink's fins and its lens
    cells: [Handle<StandardMaterial>; 5],
    fins: Handle<StandardMaterial>,
    lens: Handle<StandardMaterial>,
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
    // the magnetic pinch (the mallet rebuilt, design doc "The magnetic pinch"): a long dark haft with a capacitor
    // bank on it, five cells that light as it charges; the head a drum of copper coil in a steel frame, a flat coil
    // face at each end ringed with light that comes up as the bank fills
    let h = sim::arms::arm("mallet").head.unwrap_or(0.72) as f32;
    let glow_m = glow_mat(mats, 1.6 * g);
    let bank = [0, 1, 2, 3, 4].map(|_| pinch_light(mats, 0.2));
    let faces = pinch_light(mats, 0.2);
    let (mut head, mut glow) = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
    let x_axis = |m: Mesh| lie(along_z(m));
    let mallet = commands
        .spawn((Transform::IDENTITY, Visibility::Hidden, Name::new("pinch")))
        .with_children(|m| {
            part(m, meshes, shop, along_z(cylinder(0.034, 0.04, 1.62, 6)), c::INK, v(0.0, 0.0, -0.16));
            // the grips, bound dark
            for z in [-0.84, -0.4] {
                part(m, meshes, shop, along_z(cylinder(0.048, 0.048, 0.22, 6)), c::INK2, v(0.0, 0.0, z));
            }
            part(m, meshes, shop, along_z(cylinder(0.06, 0.05, 0.09, 6)), c::DARK, v(0.0, 0.0, -1.0));
            // the capacitor bank, between the hands and the head, its cells facing up the haft's side
            part(m, meshes, shop, bar(0.13, 0.13, 0.42, 0.025), c::STEEL, v(0.0, 0.0, 0.08));
            for (i, l) in bank.iter().enumerate() {
                m.spawn((
                    Mesh3d(meshes.add(bar(0.024, 0.14, 0.055, 0.0))),
                    MeshMaterial3d(l.clone()),
                    Transform::from_xyz(0.067, 0.0, -0.08 + i as f32 * 0.075),
                ));
                m.spawn((
                    Mesh3d(meshes.add(bar(0.024, 0.14, 0.055, 0.0))),
                    MeshMaterial3d(l.clone()),
                    Transform::from_xyz(-0.067, 0.0, -0.08 + i as f32 * 0.075),
                ));
            }
            head = m
                .spawn((Transform::from_xyz(0.0, 0.0, h), Visibility::Inherited))
                .with_children(|hd| {
                    // a wide flat disc, as an electromagnetic forming coil is: a pancake of copper turns. Its rim
                    // shows the windings as ridged bands; each face is the flat spiral itself, copper turns with dark
                    // insulation between, round a hub that lights with the bank. A steel frame of blocks holds it.
                    const R: f32 = 0.31;
                    const DEEP: f32 = 0.2;
                    part(hd, meshes, shop, x_axis(cylinder(0.1, 0.1, DEEP + 0.06, 12)), c::DARK, Vec3::ZERO);
                    let turns = 8;
                    for i in 0..turns {
                        let x = -DEEP / 2.0 + (i as f32 + 0.5) * DEEP / turns as f32;
                        let (r, col) = if i % 2 == 0 { (R, c::COPPER) } else { (R - 0.008, c::COPPER2) };
                        part(hd, meshes, shop, x_axis(cylinder(r, r, DEEP / turns as f32, 24)), col, v(x, 0.0, 0.0));
                    }
                    for s in [-1.0f32, 1.0] {
                        // the spiral: rings from the rim in, copper and dark by turns, each a hair proud of the last
                        let rings = [R - 0.01, 0.27, 0.245, 0.215, 0.19, 0.16, 0.135, 0.105, 0.08];
                        for (k, r) in rings.iter().enumerate() {
                            let col = if k == 0 { c::INK2 } else if k % 2 == 1 { c::COPPER } else { c::INK };
                            part(
                                hd,
                                meshes,
                                shop,
                                x_axis(cylinder(*r, *r, 0.01, 24)),
                                col,
                                v(s * (DEEP / 2.0 + 0.006 + k as f32 * 0.0025), 0.0, 0.0),
                            );
                        }
                        // the hub: a steel boss with the light in it
                        part(hd, meshes, shop, x_axis(cylinder(0.06, 0.065, 0.03, 12)), c::STEEL, v(s * (DEEP / 2.0 + 0.04), 0.0, 0.0));
                        hd.spawn((
                            Mesh3d(meshes.add(x_axis(cylinder(0.04, 0.04, 0.012, 12)))),
                            MeshMaterial3d(faces.clone()),
                            Transform::from_xyz(s * (DEEP / 2.0 + 0.056), 0.0, 0.0),
                        ));
                    }
                    // the frame: steel blocks round the rim, wider than the coil, a slot of light in each; none where
                    // the haft comes in
                    for k in 0..8 {
                        let a = k as f32 * std::f32::consts::TAU / 8.0;
                        if (a - std::f32::consts::PI).abs() < 0.1 {
                            continue;
                        }
                        let q = Quat::from_rotation_x(-a - std::f32::consts::FRAC_PI_2);
                        let out = Vec3::new(0.0, a.sin(), a.cos());
                        hd.spawn((
                            Mesh3d(meshes.add(bar(DEEP + 0.08, 0.07, 0.1, 0.015))),
                            MeshMaterial3d(shop.mats[&c::STEEL].clone()),
                            Transform::from_translation(out * (R + 0.02)).with_rotation(q),
                        ));
                        hd.spawn((
                            Mesh3d(meshes.add(bar(DEEP - 0.02, 0.012, 0.03, 0.0))),
                            MeshMaterial3d(faces.clone()),
                            Transform::from_translation(out * (R + 0.056)).with_rotation(q),
                        ));
                    }
                    glow = hd
                        .spawn((
                            Mesh3d(meshes.add(x_axis(cylinder(0.33, 0.33, 0.24, 24)))),
                            MeshMaterial3d(glow_m.clone()),
                            Transform::IDENTITY,
                            Visibility::Hidden,
                        ))
                        .id();
                })
                .id();
        })
        .id();
    // the ablation laser (the gun rebuilt, design doc "The ablation laser"; art 07-laser-b): a cannon worn over the
    // right forearm, the hand inside it. Along it, back to front: the cuff at the elbow, the heat sink's fins on top
    // (they glow red with the heat), the diode stack (a dark prism, two rows of violet cells that load up), the pulse
    // former (a steel slab on the outer side with a white strip), then the optics: a barrel with a sapphire lens.
    let cells = [0, 1, 2, 3, 4].map(|_| laser_light(mats, DIODE, 0.6 * g));
    let fins = mats.add(StandardMaterial {
        base_color: Color::srgb_u8(0x2a, 0x26, 0x2c),
        perceptual_roughness: 0.5,
        metallic: 0.6,
        ..default()
    });
    let lens = laser_light(mats, LENS, 1.0 * g);
    let strip = laser_light(mats, 0xfff8f0, 2.2 * g);
    let gun = commands
        .spawn((Transform::IDENTITY, Visibility::Hidden, Name::new("laser")))
        .with_children(|gg| {
            // the casing round the forearm, its dark underside, the cuff at the elbow
            part(gg, meshes, shop, bar(0.3, 0.3, 0.78, 0.06), c::BONE, v(0.0, 0.0, -0.2));
            part(gg, meshes, shop, bar(0.26, 0.08, 0.7, 0.03), c::INK2, v(0.0, -0.16, -0.2));
            part(gg, meshes, shop, bar(0.34, 0.34, 0.07, 0.06), c::DARK, v(0.0, 0.0, -0.6));
            part(gg, meshes, shop, along_z(cylinder(0.2, 0.2, 0.05, 10)), c::COPPER, v(0.0, 0.0, -0.5));
            part(gg, meshes, shop, along_z(cylinder(0.2, 0.2, 0.03, 10)), c::COPPER2, v(0.0, 0.0, -0.455));
            part(gg, meshes, shop, along_z(cylinder(0.19, 0.19, 0.05, 10)), c::COPPER, v(0.0, 0.0, 0.17));
            // the inner side (towards the body): a dark panel
            part(gg, meshes, shop, bar(0.04, 0.2, 0.5, 0.02), c::INK2, v(0.165, 0.0, -0.2));
            // the pulse former: a slab on the outer side, a white strip down it
            part(gg, meshes, shop, bar(0.07, 0.24, 0.44, 0.02), c::STEEL, v(-0.185, 0.0, -0.12));
            gg.spawn((
                Mesh3d(meshes.add(bar(0.012, 0.035, 0.3, 0.0))),
                MeshMaterial3d(strip.clone()),
                Transform::from_xyz(-0.224, 0.03, -0.12),
            ));
            for y in [-0.08, -0.05] {
                part(gg, meshes, shop, bar(0.01, 0.012, 0.3, 0.0), c::INK, v(-0.222, y, -0.12));
            }
            // the diode stack: a dark prism on top, two rows of cells
            part(gg, meshes, shop, bar(0.13, 0.11, 0.46, 0.02), c::DARK, v(0.0, 0.2, -0.05));
            for n in 0..5 {
                for x in [-0.032, 0.032] {
                    gg.spawn((
                        Mesh3d(meshes.add(bar(0.04, 0.02, 0.065, 0.0))),
                        MeshMaterial3d(cells[n].clone()),
                        Transform::from_xyz(x, 0.258, -0.24 + 0.095 * n as f32),
                    ));
                }
            }
            // the heat sink: fins on top behind the stack
            for k in 0..5 {
                gg.spawn((
                    Mesh3d(meshes.add(bar(0.014, 0.15, 0.22, 0.0))),
                    MeshMaterial3d(fins.clone()),
                    Transform::from_xyz(-0.08 + 0.04 * k as f32, 0.2, -0.45),
                ));
            }
            part(gg, meshes, shop, bar(0.2, 0.04, 0.24, 0.01), c::INK, v(0.0, 0.14, -0.45));
            // the optics: a barrel in two bands, a hood, the lens
            part(gg, meshes, shop, along_z(cylinder(0.15, 0.15, 0.28, 12)), c::BONE2, v(0.0, 0.0, 0.36));
            for z in [0.25, 0.46] {
                part(gg, meshes, shop, along_z(cylinder(0.165, 0.165, 0.04, 12)), c::INK, v(0.0, 0.0, z));
            }
            part(gg, meshes, shop, along_z(cylinder(0.125, 0.15, 0.07, 12)), c::DARK, v(0.0, 0.0, 0.53));
            gg.spawn((
                Mesh3d(meshes.add(along_z(cylinder(0.105, 0.105, 0.02, 16)))),
                MeshMaterial3d(lens.clone()),
                Transform::from_xyz(0.0, 0.0, 0.565),
            ));
        })
        .id();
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
        bank,
        faces,
        gun,
        cells,
        fins,
        lens,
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
            for e in [k.mallet, k.gun, k.ball, k.beam, k.smear] {
                show(&mut tf, e, false);
            }
            for &e in &k.bolts {
                show(&mut tf, e, false);
            }
            continue;
        };
        let (p, q) = (f.wp, f.wq);
        let d = q * Vec3::Z;
        let (mv, gv) = (f.arm == "mallet", f.arm == "gun");
        show(&mut tf, k.mallet, mv);
        show(&mut tf, k.gun, gv);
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
            // the bank: its cells light one by one as it charges; full, they and the coil faces burn and flicker
            let bank = seen.bank.get(i).copied().unwrap_or(1.0);
            let full = bank >= 1.0;
            let flick = 0.85 + 0.15 * (now as f32 * 31.0).sin();
            for (n, cell) in k.bank.iter().enumerate() {
                let lit_k = if full {
                    3.2 * flick
                } else if bank * 5.0 > n as f32 + 1.0 {
                    1.6
                } else if bank * 5.0 > n as f32 {
                    0.3 + 1.3 * (bank * 5.0 - n as f32)
                } else {
                    0.08
                };
                if let Some(mut m) = mats.get_mut(cell) {
                    m.emissive = lit(PINCH, lit_k * g).into();
                }
            }
            if let Some(mut m) = mats.get_mut(&k.faces) {
                m.emissive = lit(PINCH, if full { 5.0 * flick } else { 0.15 + 0.6 * bank } * g).into();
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
            // the diode cells light one by one as a pulse loads, and sit dim while it is shut off by heat; the fins
            // glow red as the heat rises, flickering while it vents; the lens brightens with the load
            let heat = seen.laser_heat.get(i).copied().unwrap_or(0.0);
            let hot = seen.laser_hot.get(i).copied().unwrap_or(false);
            let flick = 0.8 + 0.2 * (now as f32 * 37.0).sin();
            for (n, cell) in k.cells.iter().enumerate() {
                let l = if hot {
                    0.04
                } else if f.mode == "charge" {
                    let lf = f.load as f32 * 5.0;
                    if lf > n as f32 + 1.0 {
                        if f.load >= 1.0 { 3.4 * flick } else { 2.6 }
                    } else if lf > n as f32 {
                        0.5 + 2.0 * (lf - n as f32)
                    } else {
                        0.25
                    }
                } else {
                    0.7
                };
                if let Some(mut m) = mats.get_mut(cell) {
                    m.emissive = lit(DIODE, l * g).into();
                }
            }
            if let Some(mut m) = mats.get_mut(&k.fins) {
                let h = heat.clamp(0.0, 1.0).powf(1.6) * if hot { 7.0 * flick } else { 5.0 };
                m.emissive = lit(FIN_HOT, h * g).into();
            }
            if let Some(mut m) = mats.get_mut(&k.lens) {
                let l = if hot { 0.15 } else { 1.0 + 4.0 * load };
                m.emissive = lit(LENS, l * g).into();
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
                fx.spark(mz + o, o * -4.0, Some(DIODE), &mut dice);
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
    }
}

// ---------------------------------------------------------------- arcs, and the events

struct Arc {
    e: Entity,
    mat: Handle<FireMaterial>,
    t: f32,
    life: f32,
}

/// What burns in the field for a moment: the arcs of killing cuts.
#[derive(Resource, Default)]
struct Field {
    arcs: Vec<Arc>,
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

/// Arcs: made, grown, burnt out.
fn field(
    mut commands: Commands,
    seen: Res<Seen>,
    gain: Res<Gain>,
    mut field: ResMut<Field>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fires: ResMut<Assets<FireMaterial>>,
) {
    let field = &mut *field;
    let (dt, now, g) = (seen.dt, seen.time as f32, gain.0);
    if seen.reset {
        for a in field.arcs.drain(..) {
            commands.entity(a.e).despawn();
        }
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
