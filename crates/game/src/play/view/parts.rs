//! Every part of the fight as cubes, in step with the sim (src/view.js `draw`, its first half): a part that joins the
//! fight gets an entity, one that leaves loses it, one whose cubes change is redrawn, and every frame each is moved to
//! where it is between the last two steps. In the mature look the fighter is drawn from its finer body and the robots
//! and the giant from their drawn bodies (crate::voxels::shape); the fighter's and the robots' arms are bent again
//! from narrower shoulders. Also the eyes: each fighter's narrow sensor line, wider when it notices something, and
//! each robot's sickly yellow-green eye, which never holds steady.
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use sim::core::Owner;
use sim::voxels::{Grid, V};
use std::collections::HashMap;

use super::sync::{Frame, Fresh};
use super::{Looks, Seen};
use crate::voxels::{Look, VoxelPart, bend_arm, joined, shape};

/// One drawn part: the sim's own cubes (to draw again when the look changes) and which part it is.
#[derive(Component)]
pub struct Drawn {
    pub key: u32,
    pub owner: Owner,
    pub role: String,
    pub start: usize,
    raw: Grid,
    /// drawn from a finer grid (the mature look's bodies)
    pub fine: bool,
}

/// The drawn parts by key.
#[derive(Resource, Default)]
pub struct Drawing {
    pub by_key: HashMap<u32, Entity>,
    look: Look,
}

fn owner_name(o: Owner) -> &'static str {
    match o {
        Owner::F => "F",
        Owner::M => "M",
        Owner::Z => "Z",
        Owner::D => "D",
    }
}

fn shaped(look: Look, f: &Fresh) -> Grid {
    shape(look, &f.grid, owner_name(f.owner), &f.role, f.start).into_owned()
}

/// The eyes' shared box and colours.
#[derive(Resource)]
pub struct Eyes {
    cube: Handle<Mesh>,
    lit: Handle<StandardMaterial>,
    /// each fighter's eye, by crew index
    fighters: Vec<Entity>,
    /// each robot's eye, with its own material (its colour wavers)
    robots: Vec<(Entity, Handle<StandardMaterial>)>,
}

pub fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(Drawing::default());
    let c = crate::voxels::linear(crate::voxels::EYE_COLOR);
    commands.insert_resource(Eyes {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        lit: mats.add(StandardMaterial {
            base_color: Color::linear_rgb(c[0] * 3.0, c[1] * 3.0, c[2] * 3.0),
            unlit: true,
            ..default()
        }),
        fighters: Vec::new(),
        robots: Vec::new(),
    });
}

/// Parts in and out, new cubes, and every part moved; then the mature look's shoulders.
pub fn sync(
    mut commands: Commands,
    seen: Res<Seen>,
    looks: Res<Looks>,
    mut drawing: ResMut<Drawing>,
    mut q: Query<(&mut Drawn, &mut VoxelPart)>,
    mut tf: Query<&mut Transform, With<Drawn>>,
) {
    let look = looks.0;
    if seen.reset {
        for (_, e) in drawing.by_key.drain() {
            commands.entity(e).despawn();
        }
    }
    // a new look: draw every part again from its own cubes
    if drawing.look != look {
        drawing.look = look;
        for (mut d, mut vp) in &mut q {
            let f = Fresh {
                key: d.key,
                owner: d.owner,
                role: d.role.clone(),
                start: d.start,
                grid: d.raw.clone(),
            };
            let g = shaped(look, &f);
            d.fine = g.s.is_some();
            vp.set(g);
        }
    }
    let at: HashMap<u32, (Vec3, Quat)> = seen.parts.iter().map(|p| (p.key, (p.p, p.q))).collect();
    for f in &seen.fresh {
        let g = shaped(look, f);
        let fine = g.s.is_some();
        if let Some(&e) = drawing.by_key.get(&f.key)
            && let Ok((mut d, mut vp)) = q.get_mut(e)
        {
            d.raw = f.grid.clone();
            d.fine = fine;
            vp.set(g);
            continue;
        }
        let e = commands
            .spawn((
                VoxelPart::new(g),
                Drawn {
                    key: f.key,
                    owner: f.owner,
                    role: f.role.clone(),
                    start: f.start,
                    raw: f.grid.clone(),
                    fine,
                },
                at.get(&f.key).map_or(Transform::IDENTITY, |&(p, q)| {
                    Transform::from_translation(p).with_rotation(q)
                }),
                Visibility::default(),
                Name::new(format!("part {} {}", f.key, f.role)),
            ))
            .id();
        drawing.by_key.insert(f.key, e);
    }
    // parts that left the fight
    let live: std::collections::HashSet<u32> = seen.parts.iter().map(|p| p.key).collect();
    drawing.by_key.retain(|k, e| {
        if live.contains(k) {
            true
        } else {
            commands.entity(*e).despawn();
            false
        }
    });
    for p in &seen.parts {
        if let Some(&e) = drawing.by_key.get(&p.key)
            && let Ok(mut t) = tf.get_mut(e)
        {
            t.translation = p.p;
            t.rotation = p.q;
            // a part of another size class (sim::body) keeps its cubes, scaled
            if let Ok((d, _)) = q.get(e) {
                let (k, f) = (d.raw.k as f32, d.raw.form);
                t.scale = Vec3::new(k * f[0] as f32, k * f[1] as f32, k * f[2] as f32); // and a build's stretch
            }
        }
    }
    if look != Look::Mature {
        return;
    }
    // the mature look draws each shoulder closer in, and bends the arm again from there to the same hand; the robots
    // are the same frame, for every arm still joined at shoulder and elbow
    let fine = |k: Option<u32>| -> Option<Entity> {
        let e = *drawing.by_key.get(&k?)?;
        q.get(e).ok().filter(|(d, _)| d.fine).map(|_| e)
    };
    let bend = |fr: &Frame, check: bool, tf: &mut Query<&mut Transform, With<Drawn>>| {
        let Some(t) = fine(fr.torso) else { return };
        for (n, side) in [(0, 1.0f32), (1, -1.0)] {
            let (Some(u), Some(a)) = (fine(fr.uarm[n]), fine(fr.farm[n])) else {
                continue;
            };
            let Ok([tt, mut uu, mut aa]) = tf.get_many_mut([t, u, a]) else {
                continue;
            };
            if check && !joined(&tt, &uu, &aa, side) {
                continue;
            }
            // an arm of another size than its torso (an oversized part) is drawn as the simulation poses it
            if (uu.scale - tt.scale).abs().max_element() > 1e-3 || (aa.scale - tt.scale).abs().max_element() > 1e-3 {
                continue;
            }
            bend_arm(&tt, &mut uu, &mut aa, side);
        }
    };
    for c in &seen.crew {
        bend(&c.frame, false, &mut tf);
    }
    for z in &seen.mobs {
        bend(&z.frame, true, &mut tf);
    }
}

/// The fighters' eyes and the robots' eyes.
pub fn eyes(
    mut commands: Commands,
    seen: Res<Seen>,
    drawing: Res<Drawing>,
    mut eyes: ResMut<Eyes>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    parts: Query<(&Transform, &Drawn), Without<EyeOf>>,
    mut put: Query<(&mut Transform, &mut Visibility), With<EyeOf>>,
) {
    let eyes = &mut *eyes;
    let head = |k: Option<u32>| -> Option<(Transform, bool)> {
        let e = *drawing.by_key.get(&k?)?;
        parts.get(e).ok().map(|(t, d)| (*t, d.fine))
    };
    let v = V as f32;
    for (n, c) in seen.crew.iter().enumerate() {
        while eyes.fighters.len() <= n {
            let e = commands
                .spawn((
                    Mesh3d(eyes.cube.clone()),
                    MeshMaterial3d(eyes.lit.clone()),
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    NotShadowCaster,
                    EyeOf,
                ))
                .id();
            eyes.fighters.push(e);
        }
        let Ok((mut t, mut vis)) = put.get_mut(eyes.fighters[n]) else {
            continue;
        };
        let Some((h, fine)) = head(c.frame.head) else {
            *vis = Visibility::Hidden;
            continue;
        };
        *vis = Visibility::Inherited;
        let alert = c.alert;
        t.rotation = h.rotation;
        let k = h.scale.x; // a head of another size class (sim::body)
        if fine {
            // the finer head: a narrow sensor line across the visor, a little wider when it notices something
            t.scale = Vec3::new(if alert { 0.12 } else { 0.09 }, if alert { 0.02 } else { 0.014 }, 0.02) * k;
            t.translation = h.rotation * Vec3::new(0.0, 0.235, 0.122) * k + h.translation;
        } else {
            t.scale = Vec3::new(
                v * if alert { 3.2 } else { 1.1 },
                v * if alert { 0.75 } else { 0.5 },
                v * 0.5,
            ) * k;
            t.translation = h.rotation * Vec3::new(0.0, v * 3.5, v * 2.85) * k + h.translation;
        }
    }
    for n in seen.crew.len()..eyes.fighters.len() {
        if let Ok((_, mut vis)) = put.get_mut(eyes.fighters[n]) {
            *vis = Visibility::Hidden;
        }
    }
    // each robot's one eye: sickly yellow-green, and it never holds steady
    let on = crate::voxels::linear(0xd8ff3a);
    let off = crate::voxels::linear(0x3b4214);
    let mut i = 0;
    for z in &seen.mobs {
        if !z.alive {
            continue;
        }
        let Some((h, fine)) = head(z.frame.head) else { continue };
        if eyes.robots.len() <= i {
            let m = mats.add(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                ..default()
            });
            let e = commands
                .spawn((
                    Mesh3d(eyes.cube.clone()),
                    MeshMaterial3d(m.clone()),
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    NotShadowCaster,
                    EyeOf,
                ))
                .id();
            eyes.robots.push((e, m));
        }
        let (e, m) = eyes.robots[i].clone();
        i += 1;
        if let Ok((mut t, mut vis)) = put.get_mut(e) {
            *vis = Visibility::Inherited;
            t.rotation = h.rotation;
            if fine {
                // the finer head: what is left of the sensor line, at one end of the cracked visor
                t.scale = Vec3::new(0.05, 0.016, 0.02);
                t.translation = h.rotation * Vec3::new(0.035, 0.235, 0.122) + h.translation;
            } else {
                t.scale = Vec3::new(v * 1.25, v * 0.95, v * 0.5);
                t.translation = h.rotation * Vec3::new(v * 0.6, v * 3.5, v * 2.85) + h.translation;
            }
        }
        let k = z.eye.clamp(0.0, 1.0);
        let gain = 1.0 + 2.0 * k;
        if let Some(mut mat) = mats.get_mut(&m) {
            mat.base_color = Color::linear_rgb(
                (off[0] + (on[0] - off[0]) * k) * gain,
                (off[1] + (on[1] - off[1]) * k) * gain,
                (off[2] + (on[2] - off[2]) * k) * gain,
            );
        }
    }
    for (e, _) in eyes.robots.iter().skip(i) {
        if let Ok((_, mut vis)) = put.get_mut(*e) {
            *vis = Visibility::Hidden;
        }
    }
}

/// Marks an eye.
#[derive(Component)]
pub struct EyeOf;
