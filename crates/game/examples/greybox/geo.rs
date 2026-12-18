//! Grey-box geometry: flat-shaded triangle soups built from lofted rings (sweeps along paths, leaning columns), and a
//! few helpers for shaping them (Catmull-Rom paths, keyed widths, lens sections).

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Mesh, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// A triangle soup; every triangle gets its own flat normal (the materials are double-sided, so winding is free).
#[derive(Default, Clone)]
pub struct Tris(pub Vec<[Vec3; 3]>);

impl Tris {
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3) {
        if (b - a).cross(c - a).length_squared() > 1e-8 {
            self.0.push([a, b, c]);
        }
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    /// Joins rings of equal length into a skin (each ring closed on itself), with flat caps at both ends if asked.
    pub fn loft(&mut self, rings: &[Vec<Vec3>], caps: bool) {
        for w in rings.windows(2) {
            let (r0, r1) = (&w[0], &w[1]);
            let m = r0.len();
            for j in 0..m {
                let k = (j + 1) % m;
                self.quad(r0[j], r0[k], r1[k], r1[j]);
            }
        }
        if caps {
            for r in [rings.first(), rings.last()].into_iter().flatten() {
                let c = r.iter().copied().sum::<Vec3>() / r.len() as f32;
                for j in 0..r.len() {
                    self.tri(c, r[j], r[(j + 1) % r.len()]);
                }
            }
        }
    }

    pub fn mesh(&self) -> Mesh {
        let mut pos = Vec::with_capacity(self.0.len() * 3);
        let mut nrm = Vec::with_capacity(self.0.len() * 3);
        for [a, b, c] in &self.0 {
            let n = (*b - *a).cross(*c - *a).normalize_or_zero();
            for p in [a, b, c] {
                pos.push(p.to_array());
                nrm.push(n.to_array());
            }
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
    }
}

fn catmull(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (p2 - p0) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3)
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

/// Plan points (x, z) at one height.
pub fn at_y(xz: &[(f32, f32)], y: f32) -> Vec<Vec3> {
    xz.iter().map(|&(x, z)| Vec3::new(x, y, z)).collect()
}

/// A value keyed along 0..1, eased between keys.
pub fn key(k: &[(f32, f32)], s: f32) -> f32 {
    if s <= k[0].0 {
        return k[0].1;
    }
    for w in k.windows(2) {
        let ((s0, v0), (s1, v1)) = (w[0], w[1]);
        if s <= s1 {
            let t = ((s - s0) / (s1 - s0)).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            return v0 + (v1 - v0) * t;
        }
    }
    k[k.len() - 1].1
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

/// The point at parameter s (0..1, by length) of a path.
pub fn point_at(path: &[Vec3], s: f32) -> Vec3 {
    let ps = params(path);
    for i in 0..path.len() - 1 {
        if s <= ps[i + 1] {
            let t = (s - ps[i]) / (ps[i + 1] - ps[i]).max(1e-6);
            return path[i].lerp(path[i + 1], t);
        }
    }
    path[path.len() - 1]
}

/// The horizontal "left" of travel at each point of a path (Y × tangent).
pub fn sides(path: &[Vec3]) -> Vec<Vec3> {
    let n = path.len();
    (0..n)
        .map(|i| {
            let d = path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)];
            let d = Vec3::new(d.x, 0.0, d.z).normalize_or_zero();
            Vec3::Y.cross(d).normalize_or_zero()
        })
        .collect()
}

/// Sweeps a cross-section along a path: the section is given per point (by length parameter s) as (u, v), u to the
/// left of travel and v up from the path's height; the section stays upright.
pub fn sweep(t: &mut Tris, path: &[Vec3], caps: bool, sec: impl Fn(f32) -> Vec<Vec2>) {
    let ps = params(path);
    let sd = sides(path);
    let rings: Vec<Vec<Vec3>> = path
        .iter()
        .zip(ps.iter().zip(sd.iter()))
        .map(|(p, (s, side))| {
            sec(*s)
                .into_iter()
                .map(|q| *p + *side * q.x + Vec3::Y * q.y)
                .collect()
        })
        .collect();
    t.loft(&rings, caps);
}

/// A column of horizontal rings: centre and plan section (x, z offsets) by height fraction s, `levels` rings.
pub fn column(
    t: &mut Tris,
    levels: usize,
    centre: impl Fn(f32) -> Vec3,
    sec: impl Fn(f32) -> Vec<Vec2>,
) {
    let rings: Vec<Vec<Vec3>> = (0..=levels)
        .map(|i| {
            let s = i as f32 / levels as f32;
            let c = centre(s);
            sec(s).into_iter().map(|q| c + Vec3::new(q.x, 0.0, q.y)).collect()
        })
        .collect();
    t.loft(&rings, true);
}

/// A lens (pointed both ends) in plan: length along local x, half-widths on its two sides differ (one side fuller),
/// turned by yaw (radians, from +x towards +z).
pub fn lens(len: f32, w_a: f32, w_b: f32, yaw: f32, n: usize) -> Vec<Vec2> {
    let (s, c) = yaw.sin_cos();
    (0..n)
        .map(|k| {
            let a = TAU * k as f32 / n as f32;
            let x = a.cos() * len * 0.5;
            let sn = a.sin();
            let w = if sn >= 0.0 { w_a } else { w_b };
            let z = sn.signum() * sn.abs().powf(1.4) * w;
            Vec2::new(x * c - z * s, x * s + z * c)
        })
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

/// A glowing line: two crossed thin ribbons along the points, so it reads from any side.
pub fn glow_line(t: &mut Tris, pts: &[Vec3], w: f32) {
    for (i, w2) in pts.windows(2).enumerate() {
        let _ = i;
        let d = (w2[1] - w2[0]).normalize_or_zero();
        let a = if d.y.abs() < 0.9 { d.cross(Vec3::Y) } else { d.cross(Vec3::X) }.normalize() * w * 0.5;
        let b = d.cross(a).normalize() * w * 0.5;
        for o in [a, b] {
            t.quad(w2[0] - o, w2[0] + o, w2[1] + o, w2[1] - o);
        }
    }
}
