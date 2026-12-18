//! Drawing the deep room (src/deepview.js): its solids as boxes, coloured by what they are, with a warm edge along the
//! pit's rim on each lap. A first pass in plain shapes, as in the JS; it takes the hall's lighting. The JS cuts away
//! everything more than 3.4 m above the fighter's ground; the viewer has no fighter, so nothing is cut here yet.

use super::shapes::{Batch, Shapes};
use super::{Mats, PlateMaterial};
use bevy::{light::CascadeShadowConfigBuilder, prelude::*};
use sim::places::deep;
use sim::places::hall::Shape;
use std::collections::BTreeMap;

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

pub fn spawn_deep(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &Mats) {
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
    for (kind, batch) in by_kind {
        let m: Handle<PlateMaterial> = mats.part[&sim::places::hall::Kind::Struct].clone();
        commands.spawn((
            Mesh3d(meshes.add(batch.mesh())),
            MeshMaterial3d(m),
            Name::new(format!("deep {kind}")),
        ));
    }
    commands.spawn((Mesh3d(meshes.add(rim.mesh())), MeshMaterial3d(mats.glow.clone())));
    // the room's reflections, seen from the middle above the pit
    commands.insert_resource(super::env::EnvEye(Some(Vec3::new(0.0, 1.6, 0.0))));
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
    ));
}
