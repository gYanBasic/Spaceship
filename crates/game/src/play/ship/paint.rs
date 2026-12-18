//! Small drawing helpers shared by the ship's views (ship, conduits, overlay): colours as three.js reads them (a hex
//! colour is sRGB, the maths is in linear light), and meshes built from boxes and flat quads with a colour per corner.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// A colour in linear light.
pub type Rgb = [f32; 3];

/// A '#rrggbb' colour in linear light, as `new THREE.Color('#rrggbb')` reads it.
pub fn hex(s: &str) -> Rgb {
    let n = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0xff00ff);
    crate::voxels::linear(n)
}
/// A 0xrrggbb colour in linear light.
pub fn hexn(n: u32) -> Rgb {
    crate::voxels::linear(n)
}
pub fn mul(a: Rgb, b: Rgb) -> Rgb {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}
pub fn scale(a: Rgb, k: f32) -> Rgb {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
pub fn color(c: Rgb) -> Color {
    Color::linear_rgb(c[0], c[1], c[2])
}

/// The small fixed dice of shipview.js: the same numbers for the same seed, so a room looks the same every time.
pub struct Dice(f64);
impl Dice {
    /// shipview.js `dice`: the seed taken as it is
    pub fn ship(seed: f64) -> Dice {
        Dice(seed * 9301.0 + 49297.0)
    }
    /// conduitview.js `dice`: the seed folded once first
    pub fn conduit(seed: f64) -> Dice {
        Dice((seed * 9301.0 + 49297.0) % 233280.0)
    }
    pub fn next(&mut self) -> f64 {
        self.0 = (self.0 * 9301.0 + 49297.0) % 233280.0;
        self.0 / 233280.0
    }
}

/// JS Math.round (halves round up).
pub fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// A box from (x0, y0, z0) to (x1, y1, z1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bx {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    pub z0: f64,
    pub z1: f64,
}

/// Triangles with a normal and a colour per corner, ready to become a mesh.
#[derive(Default, Clone)]
pub struct MeshBuf {
    pub pos: Vec<[f32; 3]>,
    pub nor: Vec<[f32; 3]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

impl MeshBuf {
    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }
    /// One flat face: four corners in turn round it, wound so its front looks along n.
    pub fn face(&mut self, c: [Vec3; 4], n: Vec3, col: [Rgb; 4], a: f32) {
        let base = self.pos.len() as u32;
        let front = (c[1] - c[0]).cross(c[2] - c[0]).dot(n) >= 0.0;
        for k in 0..4 {
            self.pos.push(c[k].to_array());
            self.nor.push(n.to_array());
            self.col.push([col[k][0], col[k][1], col[k][2], a]);
        }
        if front {
            self.idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        } else {
            self.idx.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
    /// A flat quad facing up at height y, one colour.
    pub fn quad(&mut self, x0: f64, z0: f64, x1: f64, z1: f64, y: f64, c: Rgb) {
        let (x0, z0, x1, z1, y) = (x0 as f32, z0 as f32, x1 as f32, z1 as f32, y as f32);
        self.face(
            [
                Vec3::new(x0, y, z0),
                Vec3::new(x0, y, z1),
                Vec3::new(x1, y, z1),
                Vec3::new(x1, y, z0),
            ],
            Vec3::Y,
            [c; 4],
            1.0,
        );
    }
    /// An axis-aligned box in one colour; its top face darker by `top` (a cut-down wall shows its cut face).
    pub fn cube(&mut self, b: &Bx, c: Rgb, top: f32) {
        self.cube_alpha(b, c, top, 1.0);
    }
    pub fn cube_alpha(&mut self, b: &Bx, c: Rgb, top: f32, a: f32) {
        let (x0, x1, y0, y1, z0, z1) = (
            b.x0 as f32,
            b.x1 as f32,
            b.y0 as f32,
            b.y1 as f32,
            b.z0 as f32,
            b.z1 as f32,
        );
        let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let t = scale(c, top);
        self.face(
            [v(x0, y1, z0), v(x0, y1, z1), v(x1, y1, z1), v(x1, y1, z0)],
            Vec3::Y,
            [t; 4],
            a,
        );
        self.face(
            [v(x0, y0, z0), v(x1, y0, z0), v(x1, y0, z1), v(x0, y0, z1)],
            Vec3::NEG_Y,
            [c; 4],
            a,
        );
        self.face(
            [v(x1, y0, z0), v(x1, y1, z0), v(x1, y1, z1), v(x1, y0, z1)],
            Vec3::X,
            [c; 4],
            a,
        );
        self.face(
            [v(x0, y0, z0), v(x0, y0, z1), v(x0, y1, z1), v(x0, y1, z0)],
            Vec3::NEG_X,
            [c; 4],
            a,
        );
        self.face(
            [v(x0, y0, z1), v(x1, y0, z1), v(x1, y1, z1), v(x0, y1, z1)],
            Vec3::Z,
            [c; 4],
            a,
        );
        self.face(
            [v(x0, y0, z0), v(x0, y1, z0), v(x1, y1, z0), v(x1, y0, z0)],
            Vec3::NEG_Z,
            [c; 4],
            a,
        );
    }
    /// The mesh (an empty one holds a single degenerate triangle, so it can still be drawn and later replaced).
    pub fn mesh(mut self) -> Mesh {
        if self.idx.is_empty() {
            self.pos = vec![[0.0; 3]; 3];
            self.nor = vec![[0.0, 1.0, 0.0]; 3];
            self.col = vec![[0.0; 4]; 3];
            self.idx = vec![0, 1, 2];
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// A unit cube centred on the origin, lit all over: shared by every small moving box (glints, cleats, sparks, dust).
pub fn unit_cube() -> Mesh {
    let mut m = MeshBuf::default();
    m.cube(
        &Bx {
            x0: -0.5,
            x1: 0.5,
            y0: -0.5,
            y1: 0.5,
            z0: -0.5,
            z1: 0.5,
        },
        [1.0; 3],
        1.0,
    );
    m.mesh()
}
