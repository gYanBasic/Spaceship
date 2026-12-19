//! Triangle building for the bay: a mesh per surface, with flat faces for boxy detail and smooth lofts for the big
//! curved forms, a tone per vertex (the surface's colour times a shade), and a plating coordinate in the first UV.
//! The bay's materials are double-sided, so winding only has to agree with the normals given.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// One mesh being built.
#[derive(Default, Clone)]
pub struct M {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
    /// the colour new vertices take (the surface's colour times a shade)
    pub base: [f32; 4],
    /// a shade multiplier for what is added next
    pub tone: f32,
    /// the plating runs across this direction, in strips this wide
    pub plate: (Vec3, f32),
}

impl M {
    pub fn new(base: [f32; 4]) -> M {
        M { base, tone: 1.0, plate: (Vec3::Y, 2.4), ..default() }
    }
    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }
    /// How many vertices so far (to weather what was added after).
    pub fn verts(&self) -> usize {
        self.pos.len()
    }
    /// Weathers the vertices from `from` on: f(position, normal) gives a shade multiplier and a wear (0 clean, 1
    /// worn), which the plate shader adds to the roughness (soot and grime are dull, clean metal keeps its sheen).
    pub fn weather(&mut self, from: usize, f: impl Fn(Vec3, Vec3) -> (f32, f32)) {
        for i in from..self.pos.len() {
            let (k, wear) = f(Vec3::from(self.pos[i]), Vec3::from(self.nrm[i]));
            let c = &mut self.col[i];
            c[0] *= k;
            c[1] *= k;
            c[2] *= k;
            c[3] = 1.0 - wear.clamp(0.0, 1.0);
        }
    }
    pub fn triangles(&self) -> usize {
        self.idx.len() / 3
    }
    fn colour(&self) -> [f32; 4] {
        [self.base[0] * self.tone, self.base[1] * self.tone, self.base[2] * self.tone, 1.0]
    }
    fn vert(&mut self, p: Vec3, n: Vec3) -> u32 {
        self.pos.push(p.to_array());
        self.nrm.push(n.to_array());
        self.col.push(self.colour());
        self.uv.push([p.dot(self.plate.0) / self.plate.1, 0.15 + 0.35 * n.y]);
        (self.pos.len() - 1) as u32
    }
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3) {
        let n = (b - a).cross(c - a);
        if n.length_squared() < 1e-12 {
            return;
        }
        let n = n.normalize();
        let (i, j, k) = (self.vert(a, n), self.vert(b, n), self.vert(c, n));
        self.idx.extend([i, j, k]);
    }
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        let n = (b - a).cross(c - a) + (c - a).cross(d - a);
        if n.length_squared() < 1e-12 {
            return;
        }
        let n = n.normalize();
        let (i, j, k, l) = (self.vert(a, n), self.vert(b, n), self.vert(c, n), self.vert(d, n));
        self.idx.extend([i, j, k, i, k, l]);
    }
    /// A flat convex polygon.
    pub fn poly(&mut self, pts: &[Vec3]) {
        for i in 1..pts.len().saturating_sub(1) {
            self.tri(pts[0], pts[i], pts[i + 1]);
        }
    }
    /// Joins rings of equal length into a skin (each ring closed on itself when `closed`), smooth across the rings
    /// and round them, or flat faced.
    pub fn loft(&mut self, rings: &[Vec<Vec3>], closed: bool, smooth: bool) {
        if rings.len() < 2 {
            return;
        }
        let m = rings[0].len();
        let span = if closed { m } else { m - 1 };
        if !smooth {
            for w in rings.windows(2) {
                for j in 0..span {
                    let k = (j + 1) % m;
                    self.quad(w[0][j], w[0][k], w[1][k], w[1][j]);
                }
            }
            return;
        }
        // shared vertices, normals summed from the faces round them
        let mut acc = vec![Vec3::ZERO; rings.len() * m];
        for (r, w) in rings.windows(2).enumerate() {
            for j in 0..span {
                let k = (j + 1) % m;
                let n = (w[0][k] - w[0][j]).cross(w[1][j] - w[0][j]) + (w[1][k] - w[0][k]).cross(w[1][j] - w[0][k]);
                for (rr, jj) in [(r, j), (r, k), (r + 1, j), (r + 1, k)] {
                    acc[rr * m + jj] += n;
                }
            }
        }
        let base = self.pos.len() as u32;
        for (r, ring) in rings.iter().enumerate() {
            for (j, p) in ring.iter().enumerate() {
                let n = acc[r * m + j].normalize_or(Vec3::Y);
                self.vert(*p, n);
            }
        }
        for r in 0..rings.len() - 1 {
            for j in 0..span {
                let k = (j + 1) % m;
                let (a, b, c, d) = (
                    base + (r * m + j) as u32,
                    base + (r * m + k) as u32,
                    base + ((r + 1) * m + k) as u32,
                    base + ((r + 1) * m + j) as u32,
                );
                // the face's own winding against its summed normal
                let (pa, pb, pc) = (rings[r][j], rings[r][k], rings[r + 1][k]);
                let geo = (pb - pa).cross(pc - pa);
                let nn = acc[r * m + j];
                if geo.dot(nn) >= 0.0 {
                    self.idx.extend([a, b, c, a, c, d]);
                } else {
                    self.idx.extend([a, c, b, a, d, c]);
                }
            }
        }
    }
    /// A flat cap over a ring.
    pub fn cap(&mut self, ring: &[Vec3]) {
        let c = ring.iter().copied().sum::<Vec3>() / ring.len() as f32;
        for j in 0..ring.len() {
            self.tri(c, ring[j], ring[(j + 1) % ring.len()]);
        }
    }
    /// A box: centre and three half axes.
    pub fn cuboid(&mut self, c: Vec3, x: Vec3, y: Vec3, z: Vec3) {
        for (n, u, v) in [(x, y, z), (y, z, x), (z, x, y)] {
            for s in [1.0f32, -1.0] {
                let f = c + n * s;
                let (u, v) = (u * s, v);
                self.quad(f - u - v, f + u - v, f + u + v, f - u + v);
            }
        }
    }
    /// An upright box: centre of its foot, a direction in plan for its x, half sizes across and its height.
    pub fn block(&mut self, foot: Vec3, along: Vec3, hx: f32, hz: f32, h: f32) {
        let a = flat(along);
        let b = a.cross(Vec3::Y);
        self.cuboid(foot + Vec3::Y * (h * 0.5), a * hx, Vec3::Y * (h * 0.5), b * hz);
    }
    /// A quad wound to face `out`.
    pub fn face(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, out: Vec3) {
        if ((b - a).cross(c - a) + (c - a).cross(d - a)).dot(out) >= 0.0 {
            self.quad(a, b, c, d);
        } else {
            self.quad(a, d, c, b);
        }
    }
    /// A plate: four top corners (roughly level), `t` thick, every face closed.
    pub fn slab(&mut self, top: [Vec3; 4], t: f32) {
        let bot = top.map(|p| p - Vec3::Y * t);
        let mid = (top[0] + top[1] + top[2] + top[3]) * 0.25;
        self.face(top[0], top[1], top[2], top[3], Vec3::Y);
        self.face(bot[0], bot[1], bot[2], bot[3], -Vec3::Y);
        for k in 0..4 {
            let j = (k + 1) % 4;
            let out = flat((top[k] + top[j]) * 0.5 - mid);
            self.face(top[k], top[j], bot[j], bot[k], out);
        }
    }
    /// A square-section beam from a to b, its width along `side` (as far as it is across the beam).
    pub fn beam(&mut self, a: Vec3, b: Vec3, side: Vec3, w: f32, h: f32) {
        let z = (b - a) * 0.5;
        if z.length_squared() < 1e-8 {
            return;
        }
        let x = side.reject_from(z).normalize_or(any_across(z)) * w;
        let y = z.cross(x).normalize() * h;
        self.cuboid((a + b) * 0.5, x, y, z);
    }
    /// A round body along an axis from `base`: radius by s (0..1), n sides, `levels` rings, capped.
    pub fn spindle(&mut self, base: Vec3, a: Vec3, len: f32, levels: usize, n: usize, r: impl Fn(f32) -> f32) {
        let (u, w) = basis(a);
        let rings: Vec<Vec<Vec3>> = (0..=levels)
            .map(|i| {
                let s = i as f32 / levels as f32;
                circle(base + a * (s * len), u, w, r(s).max(0.02), n)
            })
            .collect();
        self.loft(&rings, true, true);
        self.cap(&rings[0]);
        self.cap(&rings[levels]);
    }
    /// A ring (annular prism) round the axis from c0 to c1, sharp edged.
    pub fn annulus(&mut self, c0: Vec3, c1: Vec3, ro: f32, ri: f32, n: usize) {
        let (u, w) = basis((c1 - c0).normalize());
        let a = circle(c0, u, w, ro, n);
        let b = circle(c1, u, w, ro, n);
        let c = circle(c1, u, w, ri, n);
        let d = circle(c0, u, w, ri, n);
        self.loft(&[a.clone(), b.clone()], true, true);
        self.loft(&[c.clone(), d.clone()], true, true);
        self.loft(&[b, c], true, false);
        self.loft(&[d, a], true, false);
    }
    /// A tube bent into a ring: centre, the ring's axis, its radius and the tube's.
    pub fn torus(&mut self, c: Vec3, axis: Vec3, big: f32, small: f32, n: usize, m: usize) {
        let (u, w) = basis(axis);
        let rings: Vec<Vec<Vec3>> = (0..=n)
            .map(|i| {
                let a = TAU * i as f32 / n as f32;
                let rad = u * a.cos() + w * a.sin();
                circle(c + rad * big, rad, axis, small, m)
            })
            .collect();
        self.loft(&rings, true, true);
    }
    /// Sweeps a cross-section along a path: the section per point (by length parameter s) as (u, v), u to the left
    /// of travel and v up from the path; the section stays upright.
    pub fn sweep(&mut self, path: &[Vec3], caps: bool, smooth: bool, sec: impl Fn(f32) -> Vec<Vec2>) {
        let rings = sweep_rings(path, sec);
        self.loft(&rings, true, smooth);
        if caps {
            self.cap(&rings[0]);
            self.cap(&rings[rings.len() - 1]);
        }
    }
    /// A glowing line: two crossed thin ribbons along the points, so it reads from any side.
    pub fn glow_line(&mut self, pts: &[Vec3], w: f32) {
        for w2 in pts.windows(2) {
            let d = (w2[1] - w2[0]).normalize_or_zero();
            let a = any_across(d) * w * 0.5;
            let b = d.cross(a).normalize_or_zero() * w * 0.5;
            for o in [a, b] {
                self.quad(w2[0] - o, w2[0] + o, w2[1] + o, w2[1] - o);
            }
        }
    }
    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.idx))
    }
    /// The triangles, for casting sight lines.
    pub fn tris(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        self.idx.chunks(3).map(|t| [0, 1, 2].map(|k| Vec3::from_array(self.pos[t[k] as usize])))
    }
}

// ------------------------------------------------------------------------------------------------- helpers

pub fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z).normalize_or_zero()
}

pub fn any_across(a: Vec3) -> Vec3 {
    if a.y.abs() < 0.9 * a.length() { a.cross(Vec3::Y) } else { a.cross(Vec3::X) }.normalize_or(Vec3::X)
}

pub fn basis(a: Vec3) -> (Vec3, Vec3) {
    let u = any_across(a);
    (u, a.cross(u).normalize())
}

pub fn circle(c: Vec3, u: Vec3, w: Vec3, r: f32, n: usize) -> Vec<Vec3> {
    (0..n)
        .map(|j| {
            let f = TAU * j as f32 / n as f32;
            c + (u * f.cos() + w * f.sin()) * r
        })
        .collect()
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// The recipe's hash, as f32.
pub fn hash(i: u32) -> f32 {
    sim::places::bay::hash(i) as f32
}

fn catmull(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1) + (p2 - p0) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3)
}

/// A smooth path through the control points, `per` samples per span.
pub fn spline(c: &[Vec3], per: usize) -> Vec<Vec3> {
    let n = c.len();
    let mut out = Vec::new();
    for i in 0..n - 1 {
        let p0 = c[i.saturating_sub(1)];
        let p3 = c[(i + 2).min(n - 1)];
        for s in 0..per {
            out.push(catmull(p0, c[i], c[i + 1], p3, s as f32 / per as f32));
        }
    }
    out.push(c[n - 1]);
    out
}

/// Cumulative length along a path, normalised to 0..1.
pub fn params(path: &[Vec3]) -> Vec<f32> {
    let mut acc = vec![0.0];
    for w in path.windows(2) {
        acc.push(acc.last().unwrap() + w[0].distance(w[1]));
    }
    let total = acc.last().copied().unwrap_or(1.0).max(1e-6);
    acc.iter().map(|a| a / total).collect()
}

pub fn length(path: &[Vec3]) -> f32 {
    path.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// The point at parameter s (0..1, by length) of a path, and the direction there.
pub fn point_at(path: &[Vec3], s: f32) -> (Vec3, Vec3) {
    let ps = params(path);
    for i in 0..path.len() - 1 {
        if s <= ps[i + 1] {
            let t = (s - ps[i]) / (ps[i + 1] - ps[i]).max(1e-6);
            return (path[i].lerp(path[i + 1], t), (path[i + 1] - path[i]).normalize_or(Vec3::X));
        }
    }
    let n = path.len();
    (path[n - 1], (path[n - 1] - path[n - 2]).normalize_or(Vec3::X))
}

/// The horizontal "left" of travel at each point of a path (Y × tangent).
pub fn sides(path: &[Vec3]) -> Vec<Vec3> {
    let n = path.len();
    (0..n)
        .map(|i| {
            let d = flat(path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)]);
            Vec3::Y.cross(d).normalize_or(Vec3::X)
        })
        .collect()
}

pub fn sweep_rings(path: &[Vec3], sec: impl Fn(f32) -> Vec<Vec2>) -> Vec<Vec<Vec3>> {
    let ps = params(path);
    let sd = sides(path);
    path.iter()
        .zip(ps.iter().zip(sd.iter()))
        .map(|(p, (s, side))| sec(*s).into_iter().map(|q| *p + *side * q.x + Vec3::Y * q.y).collect())
        .collect()
}

/// An uneven ellipse in plan: radii rx, rz, wobbled by a few low harmonics so no two sides match.
pub fn blob(rx: f32, rz: f32, wobble: &[(f32, f32, f32)], yaw: f32, n: usize) -> Vec<Vec2> {
    let (s, c) = yaw.sin_cos();
    (0..n)
        .map(|k| {
            let a = TAU * k as f32 / n as f32;
            let f = 1.0 + wobble.iter().map(|(h, amp, ph)| amp * (h * a + ph).sin()).sum::<f32>();
            let (x, z) = (a.cos() * rx * f, a.sin() * rz * f);
            Vec2::new(x * c - z * s, x * s + z * c)
        })
        .collect()
}

#[cfg(test)]
impl M {
    /// The longest edge of any triangle, and its two ends (for finding stray long strips).
    pub fn longest(&self) -> (f32, Vec3, Vec3) {
        let mut best = (0.0, Vec3::ZERO, Vec3::ZERO);
        for t in self.idx.chunks(3) {
            for k in 0..3 {
                let (a, b) = (Vec3::from(self.pos[t[k] as usize]), Vec3::from(self.pos[t[(k + 1) % 3] as usize]));
                if a.distance(b) > best.0 {
                    best = (a.distance(b), a, b);
                }
            }
        }
        best
    }
}
