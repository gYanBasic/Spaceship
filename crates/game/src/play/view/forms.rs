//! Small solid shapes for the weapons and effects, built as three.js builds them (src/armsview.js, src/plasma.js):
//! cylinders with smooth sides and flat caps, bars with their corners cut off, an octahedron, a sphere, flat quads and
//! rings. Each returns a mesh in its own frame; `along_z` lays a shape built along y down the z axis, as the JS does
//! with `rotateX(PI / 2)`.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

#[derive(Default)]
pub struct Build {
    pub pos: Vec<[f32; 3]>,
    pub nor: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

impl Build {
    pub fn vert(&mut self, p: Vec3, n: Vec3, uv: [f32; 2]) -> u32 {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        self.uv.push(uv);
        (self.pos.len() - 1) as u32
    }
    /// A flat triangle, with its own normal.
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let i = self.vert(a, n, [0.0, 0.0]);
        self.vert(b, n, [0.0, 0.0]);
        self.vert(c, n, [0.0, 0.0]);
        self.idx.extend([i, i + 1, i + 2]);
    }
    pub fn mesh(self) -> Mesh {
        let mut m = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        if !self.col.is_empty() {
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        }
        m.with_inserted_indices(Indices::U32(self.idx))
    }
}

/// A cylinder along y (three.js CylinderGeometry): radius `top` at +h/2, `bottom` at -h/2, n sides.
pub fn cylinder(top: f32, bottom: f32, h: f32, n: u32) -> Mesh {
    let mut b = Build::default();
    let slope = (bottom - top) / h;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let (s, c) = a.sin_cos();
        let nrm = Vec3::new(s, slope, c).normalize();
        b.vert(Vec3::new(s * top, h / 2.0, c * top), nrm, [i as f32 / n as f32, 0.0]);
        b.vert(
            Vec3::new(s * bottom, -h / 2.0, c * bottom),
            nrm,
            [i as f32 / n as f32, 1.0],
        );
    }
    for i in 0..n {
        let k = i * 2;
        b.idx.extend([k, k + 1, k + 3, k, k + 3, k + 2]);
    }
    for (y, r, up) in [(h / 2.0, top, 1.0f32), (-h / 2.0, bottom, -1.0)] {
        if r <= 0.0 {
            continue;
        }
        let nrm = Vec3::Y * up;
        let mid = b.vert(Vec3::new(0.0, y, 0.0), nrm, [0.5, 0.5]);
        for i in 0..=n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            b.vert(Vec3::new(a.sin() * r, y, a.cos() * r), nrm, [0.5, 0.5]);
        }
        for i in 0..n {
            let (p, q) = (mid + 1 + i, mid + 2 + i);
            if up > 0.0 {
                b.idx.extend([mid, p, q]);
            } else {
                b.idx.extend([mid, q, p]);
            }
        }
    }
    b.mesh()
}

/// Lays a shape built along y down the z axis (three.js `rotateX(PI / 2)`: +y becomes +z).
pub fn along_z(m: Mesh) -> Mesh {
    m.rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
}

/// A box with its corners cut off (src/armsview.js `bar`): w across x, h up y, drawn out along z for l, centred.
pub fn bar(w: f32, h: f32, l: f32, cut: f32) -> Mesh {
    let (x, y) = (w / 2.0, h / 2.0);
    let ring = [
        Vec2::new(-x + cut, -y),
        Vec2::new(x - cut, -y),
        Vec2::new(x, -y + cut),
        Vec2::new(x, y - cut),
        Vec2::new(x - cut, y),
        Vec2::new(-x + cut, y),
        Vec2::new(-x, y - cut),
        Vec2::new(-x, -y + cut),
    ];
    let mut b = Build::default();
    let (z0, z1) = (-l / 2.0, l / 2.0);
    // the sides, flat
    for i in 0..8 {
        let (p, q) = (ring[i], ring[(i + 1) % 8]);
        let n = Vec3::new(q.y - p.y, -(q.x - p.x), 0.0).normalize_or_zero();
        let a = b.vert(Vec3::new(p.x, p.y, z0), n, [0.0, 0.0]);
        b.vert(Vec3::new(q.x, q.y, z0), n, [1.0, 0.0]);
        b.vert(Vec3::new(q.x, q.y, z1), n, [1.0, 1.0]);
        b.vert(Vec3::new(p.x, p.y, z1), n, [0.0, 1.0]);
        b.idx.extend([a, a + 1, a + 2, a, a + 2, a + 3]);
    }
    // the two ends
    for (z, s) in [(z1, 1.0f32), (z0, -1.0)] {
        let n = Vec3::Z * s;
        let mid = b.vert(Vec3::new(0.0, 0.0, z), n, [0.5, 0.5]);
        for p in ring {
            b.vert(Vec3::new(p.x, p.y, z), n, [0.5, 0.5]);
        }
        for i in 0..8u32 {
            let (p, q) = (mid + 1 + i, mid + 1 + (i + 1) % 8);
            if s > 0.0 {
                b.idx.extend([mid, p, q]);
            } else {
                b.idx.extend([mid, q, p]);
            }
        }
    }
    b.mesh()
}

/// An octahedron of radius r, flat faces.
pub fn octahedron(r: f32) -> Mesh {
    let mut b = Build::default();
    let v = [
        Vec3::X * r,
        -Vec3::X * r,
        Vec3::Y * r,
        -Vec3::Y * r,
        Vec3::Z * r,
        -Vec3::Z * r,
    ];
    for x in [0usize, 1] {
        for y in [2usize, 3] {
            for z in [4usize, 5] {
                let (a, bb, c) = (v[x], v[y], v[z]);
                // wind so the normal points out
                if (bb - a).cross(c - a).dot(a + bb + c) > 0.0 {
                    b.tri(a, bb, c);
                } else {
                    b.tri(a, c, bb);
                }
            }
        }
    }
    b.mesh()
}

/// A round sphere of radius 1.
pub fn ball(detail: u32) -> Mesh {
    Sphere::new(1.0)
        .mesh()
        .ico(detail)
        .unwrap_or_else(|_| Sphere::new(1.0).mesh().uv(16, 12))
}

/// A flat quad in the x y plane, 1 by 1, centred, uv from 0 to 1 (v up), facing +z.
pub fn quad() -> Mesh {
    let mut b = Build::default();
    for (x, y) in [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        b.vert(Vec3::new(x, y, 0.0), Vec3::Z, [x + 0.5, y + 0.5]);
    }
    b.idx.extend([0, 1, 2, 0, 2, 3]);
    b.mesh()
}

/// A flat ring in the x y plane, from radius `inner` to `outer`, facing +z.
pub fn ring(inner: f32, outer: f32, n: u32) -> Mesh {
    let mut b = Build::default();
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let (s, c) = a.sin_cos();
        b.vert(Vec3::new(c * inner, s * inner, 0.0), Vec3::Z, [0.0, 0.0]);
        b.vert(Vec3::new(c * outer, s * outer, 0.0), Vec3::Z, [1.0, 0.0]);
    }
    for i in 0..n {
        let k = i * 2;
        b.idx.extend([k, k + 1, k + 3, k, k + 3, k + 2]);
    }
    b.mesh()
}

/// An empty mesh to fill in later (one degenerate triangle, so it is never without its attributes).
pub fn empty(colours: bool) -> Mesh {
    let mut b = Build::default();
    for _ in 0..3 {
        b.vert(Vec3::ZERO, Vec3::Y, [0.0, 0.0]);
        if colours {
            b.col.push([0.0; 4]);
        }
    }
    b.idx.extend([0, 1, 2]);
    b.mesh()
}

/// The turn that points +z along `z`, with +y leaning to `up` (src/math.js `aimQ`).
pub fn aim_q(z: Vec3, up: Vec3) -> Quat {
    let mut x = up.cross(z);
    if x.length_squared() < 1e-6 {
        x = Vec3::new(0.2, 0.3, 1.0).cross(z);
    }
    let x = x.normalize();
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z)).normalize()
}

/// The least turn from +z to `n` (three.js `setFromUnitVectors(Z, n)`).
pub fn face(n: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::Z, n.normalize_or(Vec3::Z))
}
