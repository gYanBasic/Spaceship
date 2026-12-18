//! Flying cubes (src/view.js `bits`): molten drops off a cut, broken armour, dust. Each falls (dust drifts and
//! slows), bounces once or twice on the floor and shrinks away. All of them are one mesh, rebuilt every frame, drawn
//! in flat colour; molten drops are brighter than white, so they glow.
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::sync::EventExt;
use super::{Dice, Looks, Seen};
use crate::voxels::{Look, linear};
use sim::voxels::{COLOR, MAT, V};

/// What a cube is: its colour and how it moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hot,
    Chip,
    Rust,
    Dust,
}

struct Bit {
    p: Vec3,
    v: Vec3,
    size: f32,
    life: f32,
    t: f32,
    kind: Kind,
    /// the floor it bounces on
    floor: f32,
}

/// The flying cubes, and the ground new ones bounce on (0, or the fighter's ground in a place with floors at any
/// height).
#[derive(Resource, Default)]
pub struct Bits {
    bits: Vec<Bit>,
    pub ground: f32,
    mesh: Option<Handle<Mesh>>,
}

const MAXB: usize = 900;

impl Bits {
    pub fn spawn(&mut self, p: Vec3, v: Vec3, size: f32, life: f32, kind: Kind) {
        if self.bits.len() < MAXB {
            self.bits.push(Bit {
                p,
                v,
                size,
                life,
                t: 0.0,
                kind,
                floor: self.ground.min(p.y),
            });
        }
    }
    /// Broken armour: violet and pale (or rust), not hot.
    pub fn chips(&mut self, pts: &[Vec3], dir: Vec3, s: f32, rust: bool, dice: &mut Dice) {
        if pts.is_empty() {
            return;
        }
        for _ in 0..pts.len().min(70) {
            let p = pts[((dice.next() * pts.len() as f32) as usize).min(pts.len() - 1)];
            let v =
                dir * (s * (0.3 + dice.next() * 0.7)) + Vec3::new(dice.r(6.0), 1.5 + dice.next() * 4.0, dice.r(6.0));
            let size = V as f32 * (0.6 + dice.next() * 0.5);
            let life = 0.7 + dice.next() * 0.8;
            self.spawn(p, v, size, life, if rust { Kind::Rust } else { Kind::Chip });
        }
    }
    pub fn dust(&mut self, p: Vec3, n: usize, k: f32, dice: &mut Dice) {
        let y = if self.ground.abs() > 0.01 {
            p.y.max(self.ground)
        } else {
            0.0
        };
        for _ in 0..n {
            let a = dice.next() * std::f32::consts::TAU;
            let s = (0.5 + dice.next() * 0.5) * k * 0.5;
            let v = Vec3::new(a.cos() * s, 0.4 + dice.next() * 0.8, a.sin() * s);
            let size = V as f32 * (0.7 + dice.next() * 0.7);
            let life = 0.25 + dice.next() * 0.3;
            let at = Vec3::new(p.x, y + 0.07, p.z);
            if self.bits.len() < MAXB {
                self.bits.push(Bit {
                    p: at,
                    v,
                    size,
                    life,
                    t: 0.0,
                    kind: Kind::Dust,
                    floor: y,
                });
            }
        }
    }
    pub fn clear(&mut self) {
        self.bits.clear();
    }
}

pub fn setup(
    mut commands: Commands,
    mut bits: ResMut<Bits>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = meshes.add(empty());
    bits.mesh = Some(mesh.clone());
    commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            ..default()
        })),
        Transform::IDENTITY,
        NotShadowCaster,
        bevy::camera::visibility::NoFrustumCulling,
        Name::new("flying cubes"),
    ));
}

fn empty() -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 3])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; 3])
    .with_inserted_indices(Indices::U32(vec![0, 0, 0]))
}

/// A cube's eight corners and its twelve triangles.
const CORNERS: [[f32; 3]; 8] = [
    [-0.5, -0.5, -0.5],
    [0.5, -0.5, -0.5],
    [0.5, 0.5, -0.5],
    [-0.5, 0.5, -0.5],
    [-0.5, -0.5, 0.5],
    [0.5, -0.5, 0.5],
    [0.5, 0.5, 0.5],
    [-0.5, 0.5, 0.5],
];
const TRIS: [u32; 36] = [
    0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 3, 7, 6, 3, 6, 2, 0, 4, 7, 0, 7, 3, 1, 2, 6, 1, 6, 5,
];

fn rgb(hex: u32, gain: f32) -> [f32; 4] {
    let c = linear(hex);
    [c[0] * gain, c[1] * gain, c[2] * gain, 1.0]
}

/// Moves the cubes and rebuilds their mesh.
pub fn draw(mut bits: ResMut<Bits>, seen: Res<Seen>, looks: Res<Looks>, mut meshes: ResMut<Assets<Mesh>>) {
    let bits = &mut *bits;
    if seen.reset {
        bits.bits.clear();
    }
    let dt = seen.dt;
    // the ground new cubes bounce on: in a place with floors at any height, the fighter's
    bits.ground = if seen.map == "deep" || seen.map == "hall" {
        seen.mine().map_or(0.0, |f| f.gy as f32)
    } else {
        0.0
    };
    // the giant's broken armour, and a robot's
    let chip = [rgb(0x6f5fb0, 1.0), rgb(0xb9bec6, 1.0), rgb(0x54478c, 1.0)];
    let chip_m = [MAT::G_ARMOR, MAT::G_VIOLET, MAT::G_STEEL_D].map(|m| rgb(COLOR[m as usize], 1.0));
    let rusty = [rgb(0x8c4c35, 1.0), rgb(0x2b2422, 1.0), rgb(0x5e3328, 1.0)];
    let hot = [rgb(0xfffaf8, 3.0), rgb(0xff2a1a, 1.8), rgb(0xb80d08, 1.0)];
    let dust = rgb(0xa7bdb6, 1.0);
    let mut pos = Vec::with_capacity(bits.bits.len() * 8);
    let mut col = Vec::with_capacity(bits.bits.len() * 8);
    let mut idx = Vec::with_capacity(bits.bits.len() * 36);
    bits.bits.retain_mut(|b| {
        b.t += dt;
        b.t <= b.life
    });
    for b in &mut bits.bits {
        let u = b.t / b.life;
        if b.kind != Kind::Dust {
            b.v.y -= 13.0 * dt;
        } else {
            b.v *= (-dt * 5.0).exp();
        }
        b.p += b.v * dt;
        if b.p.y < b.floor + b.size / 2.0 {
            b.p.y = b.floor + b.size / 2.0;
            b.v.y *= -0.35;
            b.v.x *= 0.6;
            b.v.z *= 0.6;
        }
        let s = b.size * if u > 0.6 { (1.0 - u) / 0.4 } else { 1.0 };
        let pick = ((b.size * 1e5) as u32 % 3) as usize;
        let c = match b.kind {
            Kind::Dust => dust,
            Kind::Chip => {
                if looks.0 == Look::Mature {
                    chip_m[pick]
                } else {
                    chip[pick]
                }
            }
            Kind::Rust => rusty[pick],
            Kind::Hot => {
                hot[if u < 0.18 {
                    0
                } else if u < 0.55 {
                    1
                } else {
                    2
                }]
            }
        };
        let base = pos.len() as u32;
        for k in CORNERS {
            pos.push([b.p.x + k[0] * s, b.p.y + k[1] * s, b.p.z + k[2] * s]);
            col.push(c);
        }
        idx.extend(TRIS.iter().map(|i| base + i));
    }
    let Some(h) = &bits.mesh else { return };
    let Some(mut m) = meshes.get_mut(h) else { return };
    if pos.is_empty() {
        *m = empty();
        return;
    }
    let n = pos.len();
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n]);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_indices(Indices::U32(idx));
}

/// The events that throw cubes about which the weapons' view reports (chips of broken armour).
pub fn chips_of(e: &sim::Event) -> Option<(Vec<Vec3>, Vec3, f32, bool)> {
    if e.kind != "chips" {
        return None;
    }
    Some((e.pts("pts"), e.p("dir"), e.n("s"), e.flag("rust").unwrap_or(false)))
}
