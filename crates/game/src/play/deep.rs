//! The deep room as played (src/deepview.js on top of the places renderer): everything more than 3.4 m above the
//! fighter's ground is cut away, so the laps above never hide the lap you are on.
//!
//! The places renderer (crate::hall::deep) draws the room whole, with no cut. Until it offers one, this module takes
//! its meshes away and draws the same solids itself, in the same colours and materials, cut at the fighter's ground
//! plus 3.4 m: slabs standing through the cut (the wall) are shortened to it, sloping ramp pieces above it are left
//! out whole. The cut follows the fighter's ground as it walks down.
//! STAND-IN until crate::hall::deep offers a cut height: the hiding of its meshes in `take_over`.
use bevy::prelude::*;
use sim::places::deep;

use super::Start;
use super::view::{Seen, ViewSet};
use crate::hall::shapes::{Batch, Shapes};
use crate::hall::{PlateMaterial, make_mats, srgb};
use sim::places::hall::{Kind, Shape};

/// Metres above the fighter's ground where the room is cut away.
const CUT: f32 = 3.4;

pub struct DeepPlugin;

impl Plugin for DeepPlugin {
    fn build(&self, app: &mut App) {
        let on = app.world().get_resource::<Start>().is_some_and(|s| s.0.map == "deep");
        if !on {
            return;
        }
        app.add_systems(PostStartup, take_over)
            .add_systems(Update, cut.in_set(ViewSet::Draw));
    }
}

/// The room as this module draws it: its two meshes, and the height it was last cut at.
#[derive(Resource)]
struct Room {
    solids: Entity,
    rim: Entity,
    at: f32,
}

/// Marks the cut room's own meshes.
#[derive(Component)]
struct CutRoom;

/// A top-level mesh with no name: the places renderer's rim along the pit.
type Loose = (
    With<Mesh3d>,
    With<MeshMaterial3d<StandardMaterial>>,
    Without<Name>,
    Without<ChildOf>,
    Without<CutRoom>,
);

/// Takes away the room as the places renderer drew it (its meshes are named "deep <kind>", and the rim along the pit
/// is the one unnamed mesh it adds), and makes the cut room's own.
#[allow(clippy::too_many_arguments)]
fn take_over(
    mut commands: Commands,
    named: Query<(Entity, &Name), With<Mesh3d>>,
    loose: Query<Entity, Loose>,
    mut plates: ResMut<Assets<PlateMaterial>>,
    mut std: ResMut<Assets<StandardMaterial>>,
) {
    for (e, n) in &named {
        if n.as_str().starts_with("deep ") {
            commands.entity(e).despawn();
        }
    }
    for e in &loose {
        commands.entity(e).despawn();
    }
    let mats = make_mats(&mut plates, &mut std);
    let solids = commands
        .spawn((
            MeshMaterial3d(mats.part[&Kind::Struct].clone()),
            Transform::IDENTITY,
            Visibility::default(),
            CutRoom,
            Name::new("deep room, cut"),
        ))
        .id();
    let rim = commands
        .spawn((
            MeshMaterial3d(mats.glow.clone()),
            Transform::IDENTITY,
            Visibility::default(),
            CutRoom,
            Name::new("deep rim, cut"),
        ))
        .id();
    commands.insert_resource(Room {
        solids,
        rim,
        at: f32::NAN,
    });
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

fn lin(hex: u32, k: f32) -> [f32; 4] {
    let c = srgb(hex);
    [c.red * k, c.green * k, c.blue * k, 1.0]
}

/// Builds the room again when the fighter's ground has moved the cut.
fn cut(mut commands: Commands, seen: Res<Seen>, room: Option<ResMut<Room>>, mut meshes: ResMut<Assets<Mesh>>) {
    let Some(mut room) = room else { return };
    let Some(f) = seen.mine() else { return };
    let at = f.gy as f32 + CUT;
    if (at - room.at).abs() < 0.15 {
        return;
    }
    room.at = at;
    let shapes = Shapes::new();
    let cube = shapes.get(Shape::Box);
    let mut body = Batch::default();
    let mut rim = Batch::default();
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    for s in &deep::solids() {
        let i = *counts.entry(s.kind).and_modify(|n| *n += 1).or_insert(0);
        let q = Quat::from_xyzw(s.q[0] as f32, s.q[1] as f32, s.q[2] as f32, s.q[3] as f32);
        let mut c = Vec3::new(s.c[0] as f32, s.c[1] as f32, s.c[2] as f32);
        let mut h = Vec3::new(s.h[0] as f32, s.h[1] as f32, s.h[2] as f32);
        let level = s.kind != "ramp";
        if level {
            // upright slabs: shortened to the cut, or left out when they start above it
            let (lo, hi) = (c.y - h.y, c.y + h.y);
            if lo >= at {
                continue;
            }
            let hi = hi.min(at);
            c.y = (lo + hi) / 2.0;
            h.y = (hi - lo) / 2.0;
        } else if c.y > at {
            continue;
        }
        let (col, edge) = look(s.kind);
        // each lap of the ramp a shade apart, so the eye can count storeys; every eighth piece a darker band
        let lap = if s.kind == "ramp" {
            1.0 - (-s.c[1] / 6.0).floor() as f32 * 0.06
        } else {
            1.0
        };
        body.piece(
            cube,
            c,
            h,
            q,
            lin(
                if s.kind == "ramp" && i.is_multiple_of(8) {
                    edge
                } else {
                    col
                },
                lap,
            ),
        );
        // a warm edge along the pit's rim on each lap: where the drop is
        if s.kind == "ramp" || (s.kind == "floor" && s.h[2] < 10.0) {
            let p = c + q * Vec3::new(0.0, h.y + 0.02, h.z - 0.12);
            if p.y < at {
                rim.piece(cube, p, Vec3::new(h.x, 0.025, 0.08), q, lin(0xbfa048, 1.6));
            }
        }
    }
    if !body.is_empty() {
        commands.entity(room.solids).insert(Mesh3d(meshes.add(body.mesh())));
    }
    if !rim.is_empty() {
        commands.entity(room.rim).insert(Mesh3d(meshes.add(rim.mesh())));
    }
}
