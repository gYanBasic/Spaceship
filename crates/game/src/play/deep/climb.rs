//! Drawing the climbing test place (`--map climb`, sim::climb::place): its solids as plain boxes, coloured by what
//! they are (ledges grey, the noclimb block red, the machine housing blue-grey with a brass pipe bundle), and the
//! ladder as two rails and its rungs, at the spacing the hands and feet hold (sim::climb::RUNG). It stands on the
//! open maps' field, in their light, so the floor itself is not drawn. A first pass in plain shapes, like the deep
//! room's. The getting-up pieces (sim::climb::gear): the lift tube as rings of light, the pulse pad lit, the carrier's
//! corner posts and its cars, moved each frame to where the sim's tick has them.
use bevy::prelude::*;

use super::super::view::{Seen, ViewSet};
use sim::climb::gear::{car_at, cars_of};
use sim::climb::{RUNG, ladder_of, place, top_rung};
use sim::places::Solid;

/// Marks what this module spawned, to take it down when the map changes.
#[derive(Component)]
struct ClimbPart;

/// A carrier's car: its shaft, and its place in the line of n.
#[derive(Component)]
struct CarPart {
    shaft: Solid,
    k: usize,
    n: usize,
}

pub struct ClimbPlugin;

impl Plugin for ClimbPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (follow, cars).chain().in_set(ViewSet::Draw));
    }
}

fn colour(kind: &str) -> u32 {
    match kind {
        "noclimb" => 0x9a3a2e,
        "housing" => 0x4d6573,
        "vent" => 0x33444d,
        "pipe" => 0xb08b3c,
        "tower" => 0x737d7b,
        "step" => 0x8f9a97,
        "deck" => 0x6d7774,
        _ => 0x88928f,
    }
}

fn mat(mats: &mut Assets<StandardMaterial>, hex: u32) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial {
        base_color: Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8),
        perceptual_roughness: 0.7,
        metallic: 0.1,
        ..default()
    })
}

fn glow(mats: &mut Assets<StandardMaterial>, hex: u32, k: f32) -> Handle<StandardMaterial> {
    let c = Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    mats.add(StandardMaterial {
        base_color: c,
        emissive: LinearRgba::from(c) * k,
        ..default()
    })
}

/// The cars where the sim's clock has them.
fn cars(seen: Res<Seen>, mut q: Query<(&CarPart, &mut Transform)>) {
    for (c, mut t) in &mut q {
        let (p, _) = car_at(&c.shaft, c.k, c.n, seen.time);
        t.translation = Vec3::new(p.x as f32, p.y as f32, p.z as f32);
    }
}

/// Builds the place when the game is in it, and takes it down when it leaves.
fn follow(
    mut commands: Commands,
    seen: Res<Seen>,
    built: Query<Entity, With<ClimbPart>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let here = seen.map == "climb";
    let has = !built.is_empty();
    if here == has {
        return;
    }
    if !here {
        for e in &built {
            commands.entity(e).try_despawn();
        }
        return;
    }
    let mut cube = |commands: &mut Commands, c: Vec3, h: Vec3, q: Quat, m: Handle<StandardMaterial>| {
        commands
            .spawn((
                Mesh3d(meshes.add(Cuboid::new(h.x * 2.0, h.y * 2.0, h.z * 2.0))),
                MeshMaterial3d(m),
                Transform::from_translation(c).with_rotation(q),
                ClimbPart,
                Name::new("climb place"),
            ))
            .id()
    };
    let v = |a: [f64; 3]| Vec3::new(a[0] as f32, a[1] as f32, a[2] as f32);
    let rail = mat(&mut mats, 0xd9b23c);
    for s in place::solids() {
        let q = Quat::from_xyzw(s.q[0] as f32, s.q[1] as f32, s.q[2] as f32, s.q[3] as f32);
        match s.kind {
            "floor" => {} // the field is the floor
            "ladder" => {
                // two rails and the rungs, standing where the solid is
                let l = ladder_of(&s);
                let w = v(l.w.to_array());
                let mid = v(l.mid.to_array());
                let (half, thick) = (l.half as f32, l.thick as f32);
                let tall = (l.top - l.foot) as f32;
                for side in [-1.0f32, 1.0] {
                    let c = mid + w * side * (half - 0.03);
                    cube(
                        &mut commands,
                        c,
                        Vec3::new(0.03, tall / 2.0, 0.03),
                        Quat::from_rotation_arc(Vec3::X, w),
                        rail.clone(),
                    );
                }
                for k in 1..=top_rung(l.foot, l.top) {
                    let c = Vec3::new(mid.x, (l.foot + k as f64 * RUNG) as f32, mid.z);
                    cube(
                        &mut commands,
                        c,
                        Vec3::new(half, 0.022, thick * 0.6),
                        Quat::from_rotation_arc(Vec3::X, w),
                        rail.clone(),
                    );
                }
                // stood off a wall behind it: brackets from the rails back into the wall
                let solids = place::solids();
                let behind = [1.0f64, -1.0].into_iter().find(|&b| {
                    let p = l.mid.add_scaled(l.a, b * (l.thick + 0.25));
                    solids.iter().any(|o| {
                        let r = (p - sim::math::V3::from_array(o.c))
                            .apply_quaternion(sim::math::Q4::from_array(o.q).invert());
                        o.kind != "ladder" && (0..3).all(|i| r.to_array()[i].abs() < o.h[i])
                    })
                });
                if let Some(b) = behind {
                    let a = v(l.a.to_array()) * b as f32;
                    let mut y = l.foot + 0.6;
                    while y < l.top - 0.2 {
                        for side in [-1.0f32, 1.0] {
                            let c = Vec3::new(mid.x, y as f32, mid.z) + w * side * (half - 0.03) + a * (thick + 0.15);
                            cube(
                                &mut commands,
                                c,
                                Vec3::new(0.025, 0.03, 0.15),
                                Quat::from_rotation_arc(Vec3::X, w),
                                rail.clone(),
                            );
                        }
                        y += 1.6;
                    }
                }
            }
            "lift" => {
                // a ring of light every 0.8 m up the tube, on four dark corner posts
                let (c, h) = (v(s.c), v(s.h));
                let post = mat(&mut mats, 0x2b3236);
                let ring = glow(&mut mats, 0x8fe3ff, 6.0);
                for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let at = c + q * Vec3::new(x * h.x, 0.0, z * h.z);
                    cube(&mut commands, at, Vec3::new(0.05, h.y, 0.05), q, post.clone());
                }
                let mut y = -h.y + 0.4;
                while y < h.y {
                    for (o, half) in [
                        (Vec3::new(0.0, y, -h.z), Vec3::new(h.x, 0.025, 0.025)),
                        (Vec3::new(0.0, y, h.z), Vec3::new(h.x, 0.025, 0.025)),
                        (Vec3::new(-h.x, y, 0.0), Vec3::new(0.025, 0.025, h.z)),
                        (Vec3::new(h.x, y, 0.0), Vec3::new(0.025, 0.025, h.z)),
                    ] {
                        cube(&mut commands, c + q * o, half, q, ring.clone());
                    }
                    y += 0.8;
                }
            }
            "carrier" => {
                let (c, h) = (v(s.c), v(s.h));
                let post = mat(&mut mats, 0x2b3236);
                for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let at = c + q * Vec3::new(x * h.x, 0.0, z * h.z);
                    cube(&mut commands, at, Vec3::new(0.06, h.y, 0.06), q, post.clone());
                }
                let car = mat(&mut mats, 0x6f7f86);
                let (n, _) = cars_of(&s);
                for k in 0..n {
                    let (p, half) = car_at(&s, k, n, seen.time);
                    let e = cube(&mut commands, v(p.to_array()), v(half.to_array()), q, car.clone());
                    commands
                        .entity(e)
                        .insert((CarPart { shaft: s.clone(), k, n }, Name::new("carrier car")));
                }
            }
            "pulse" => {
                let m = glow(&mut mats, 0xffb347, 3.0);
                cube(&mut commands, v(s.c), v(s.h), q, m);
            }
            kind => {
                let m = mat(&mut mats, colour(kind));
                cube(&mut commands, v(s.c), v(s.h), q, m);
            }
        }
    }
}
