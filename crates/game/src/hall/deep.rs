//! Drawing the deep room (src/deepview.js): its solids as boxes, coloured by what they are, with a warm edge along the
//! pit's rim on each lap. A first pass in plain shapes, as in the JS; it takes the hall's lighting.
//!
//! The JS cuts away everything more than 3.4 m above the fighter's ground with a clipping plane, so the laps above
//! never hide the lap you are on. Here the room has its own materials, which cut themselves away above the height in
//! `Cut` (in the main pass, the prepass and the shadows, so what is cut leaves no trace): the game sets it from the
//! fighter (play::deep); the viewer, with no fighter, leaves it unset and the room whole. Unlike three.js's default,
//! what is cut away casts no shadow either, so the laps above do not darken the lap you are on.

use super::shapes::{Batch, Shapes};
use super::{PlacePart, PlateMaterial};
use bevy::{light::CascadeShadowConfigBuilder, material::OpaqueRendererMethod, pbr::ExtendedMaterial, prelude::*};
use sim::places::deep;
use sim::places::hall::Shape;
use std::collections::BTreeMap;

/// Where the deep room is cut away: everything above this height (src/deepview.js's clipping plane). None: whole.
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub struct Cut(pub Option<f32>);

/// The height a whole room is "cut" at: above anything in it (finite, so the material keeps its pipelines).
const WHOLE: f32 = 1.0e6;

/// Marks the deep room's meshes (its solids and its rim).
#[derive(Component)]
pub struct DeepRoom;

/// The deep room's own materials, which the cut is applied to, and the height they were last cut at.
#[derive(Resource)]
pub struct DeepMats {
    body: Handle<PlateMaterial>,
    rim: Handle<PlateMaterial>,
    at: f32,
}

/// Colours of each kind: the piece and its edge (src/deepview.js LOOK).
fn look(kind: &str) -> (u32, u32) {
    match kind {
        "ramp" => (0x6c7774, 0x4b5553),
        "wall" => (0x3a4544, 0x2b3534),
        "stone" => (0x9aa59f, 0xbfa048),
        _ => (0x7d8a86, 0x5c6865),
    }
}

fn lin(hex: u32) -> [f32; 4] {
    let c = super::srgb(hex);
    [c.red, c.green, c.blue, 1.0]
}

/// The room's two materials: the solids, satin as the hall's structure, and the rim's light, its own colour brighter
/// than white (drawn forward, as the hall's lights). Both double-sided, as the JS's: where the room is cut, you look
/// into the pieces. Both masked, so the cut runs in their prepass and shadows too.
fn materials(plates: &mut Assets<PlateMaterial>) -> (Handle<PlateMaterial>, Handle<PlateMaterial>) {
    let (rough, metal, refl) = super::surf(sim::places::hall::Kind::Struct);
    let cut = |base: StandardMaterial, mode: u32| ExtendedMaterial {
        base: StandardMaterial {
            double_sided: true,
            cull_mode: None,
            alpha_mode: AlphaMode::Mask(0.5),
            ..base
        },
        extension: super::Plate {
            settings: super::PlateSettings {
                mode,
                strength: 1.0,
                cut: WHOLE,
                _b: 0.0,
            },
            cuts: true,
        },
    };
    let body = plates.add(cut(
        StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: rough,
            metallic: metal,
            reflectance: 0.5 * refl,
            opaque_render_method: OpaqueRendererMethod::Deferred,
            ..default()
        },
        0,
    ));
    let lift = super::look::LIFT;
    let rim = plates.add(cut(
        StandardMaterial {
            base_color: Color::linear_rgb(lift, lift, lift),
            unlit: true,
            opaque_render_method: OpaqueRendererMethod::Forward,
            ..default()
        },
        2,
    ));
    (body, rim)
}

/// Builds the deep room; returns where its reflections are seen from.
pub fn spawn_deep(commands: &mut Commands, meshes: &mut Assets<Mesh>, plates: &mut Assets<PlateMaterial>) -> Vec3 {
    let shapes = Shapes::new();
    let cube = shapes.get(Shape::Box);
    let solids = deep::solids();
    let mut by_kind: BTreeMap<&str, Batch> = BTreeMap::new();
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut rim = Batch::default();
    for s in &solids {
        let i = *counts.entry(s.kind).and_modify(|n| *n += 1).or_insert(0);
        let (c, edge) = look(s.kind);
        // each lap of the ramp a shade apart, so the eye can count storeys; every eighth piece a darker band
        let lap = if s.kind == "ramp" {
            1.0 - (-s.c[1] / 6.0).floor() as f32 * 0.06
        } else {
            1.0
        };
        let mut col = lin(if s.kind == "ramp" && i.is_multiple_of(8) {
            edge
        } else {
            c
        });
        for ch in &mut col[..3] {
            *ch *= lap;
        }
        let q = Quat::from_xyzw(s.q[0] as f32, s.q[1] as f32, s.q[2] as f32, s.q[3] as f32);
        let centre = Vec3::new(s.c[0] as f32, s.c[1] as f32, s.c[2] as f32);
        let h = Vec3::new(s.h[0] as f32, s.h[1] as f32, s.h[2] as f32);
        by_kind.entry(s.kind).or_default().piece(cube, centre, h, q, col);
        // a warm edge along the pit's rim: a piece's local +z points at the pit, so the rim sits on its top face there
        if s.kind == "ramp" || (s.kind == "floor" && s.h[2] < 10.0) {
            let p = centre + q * Vec3::new(0.0, h.y + 0.02, h.z - 0.12);
            let warm = super::srgb(0xbfa048);
            rim.piece(
                cube,
                p,
                Vec3::new(h.x, 0.025, 0.08),
                q,
                [warm.red * 1.6, warm.green * 1.6, warm.blue * 1.6, 1.0],
            );
        }
    }
    let (body, rim_mat) = materials(plates);
    for (kind, batch) in by_kind {
        commands.spawn((
            Mesh3d(meshes.add(batch.mesh())),
            MeshMaterial3d(body.clone()),
            Name::new(format!("deep {kind}")),
            DeepRoom,
            PlacePart,
        ));
    }
    commands.spawn((
        Mesh3d(meshes.add(rim.mesh())),
        MeshMaterial3d(rim_mat.clone()),
        Name::new("deep rim"),
        DeepRoom,
        PlacePart,
    ));
    commands.insert_resource(DeepMats {
        body,
        rim: rim_mat,
        at: WHOLE,
    });
    commands.spawn((
        DirectionalLight {
            illuminance: 2600.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-17.0, 26.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            minimum_distance: 0.5,
            first_cascade_far_bound: 15.0,
            maximum_distance: 120.0,
            overlap_proportion: 0.2,
        }
        .build(),
        PlacePart,
    ));
    // the room's reflections, seen from the middle above the pit
    Vec3::new(0.0, 1.6, 0.0)
}

/// Moves the deep room's cut to the height asked for in `Cut`.
pub fn apply_cut(cut: Res<Cut>, mats: Option<ResMut<DeepMats>>, mut plates: ResMut<Assets<PlateMaterial>>) {
    let Some(mut mats) = mats else { return };
    let at = cut.0.unwrap_or(WHOLE);
    if at == mats.at {
        return;
    }
    mats.at = at;
    for h in [&mats.body, &mats.rim] {
        if let Some(mut m) = plates.get_mut(h) {
            m.extension.settings.cut = at;
        }
    }
}
