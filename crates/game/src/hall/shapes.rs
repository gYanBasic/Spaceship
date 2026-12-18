//! The hall's shapes as plain triangle lists (src/hallview.js SHAPES and the lathes): each stretched shape one unit
//! across, centred; turned forms swept round the upright axis. Smooth sides, sharp top and bottom edges. A `Batch`
//! gathers many placed pieces into one mesh, with tone as vertex colour and the plating coordinate in the first UV.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::prelude::*;
use sim::places::hall::{Lathe, Piece, Shape};
use std::f32::consts::PI;

/// A shape one unit across: positions, normals, triangles.
#[derive(Clone, Default)]
pub struct Geo {
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    pub idx: Vec<u32>,
}

impl Geo {
    fn vert(&mut self, p: Vec3, n: Vec3) -> u32 {
        self.pos.push(p);
        self.nrm.push(n);
        (self.pos.len() - 1) as u32
    }
    /// a triangle, turned so its front faces the way its vertices' normals point
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        let (pa, pb, pc) = (self.pos[a as usize], self.pos[b as usize], self.pos[c as usize]);
        let n = self.nrm[a as usize] + self.nrm[b as usize] + self.nrm[c as usize];
        if (pb - pa).cross(pc - pa).dot(n) >= 0.0 {
            self.idx.extend([a, b, c]);
        } else {
            self.idx.extend([a, c, b]);
        }
    }
    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }
    /// a flat polygon (convex, in order) with one normal
    fn flat(&mut self, pts: &[Vec3], n: Vec3) {
        let ids: Vec<u32> = pts.iter().map(|p| self.vert(*p, n)).collect();
        for i in 1..ids.len() - 1 {
            self.tri(ids[0], ids[i], ids[i + 1]);
        }
    }
}

/// The unit box.
fn cube() -> Geo {
    let mut g = Geo::default();
    for axis in 0..3 {
        for s in [-1.0f32, 1.0] {
            let mut n = Vec3::ZERO;
            n[axis] = s;
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let corner = |a: f32, b: f32| {
                let mut p = n * 0.5;
                p[u] = a * 0.5;
                p[v] = b * 0.5;
                p
            };
            g.flat(
                &[
                    corner(-1.0, -1.0),
                    corner(1.0, -1.0),
                    corner(1.0, 1.0),
                    corner(-1.0, 1.0),
                ],
                n,
            );
        }
    }
    g
}

/// A round column or point, its axis up: radius at the top and bottom, smooth sides, flat caps.
fn column(top: f32, bottom: f32, seg: usize) -> Geo {
    let mut g = Geo::default();
    // the side's slope: normals lean up as the top narrows
    let slope = (bottom - top) / 1.0;
    let ring = |a: f32, r: f32, y: f32| Vec3::new(a.cos() * r, y, a.sin() * r);
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    for i in 0..=seg {
        let a = i as f32 / seg as f32 * 2.0 * PI;
        let n = Vec3::new(a.cos(), slope, a.sin()).normalize();
        lo.push(g.vert(ring(a, bottom, -0.5), n));
        hi.push(g.vert(ring(a, top, 0.5), n));
    }
    for i in 0..seg {
        g.quad(lo[i], lo[i + 1], hi[i + 1], hi[i]);
    }
    for (r, y, n) in [(top, 0.5, Vec3::Y), (bottom, -0.5, Vec3::NEG_Y)] {
        if r > 0.0 {
            let pts: Vec<Vec3> = (0..seg).map(|i| ring(i as f32 / seg as f32 * 2.0 * PI, r, y)).collect();
            g.flat(&pts, n);
        }
    }
    g
}

fn quad_curve(p0: Vec2, k: Vec2, p1: Vec2, n: usize, out: &mut Vec<Vec2>) {
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        out.push(p0 * u * u + k * 2.0 * u * t + p1 * t * t);
    }
}

fn cubic_curve(p0: Vec2, a: Vec2, b: Vec2, p1: Vec2, n: usize, out: &mut Vec<Vec2>) {
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        out.push(p0 * u * u * u + a * 3.0 * u * u * t + b * 3.0 * u * t * t + p1 * t * t * t);
    }
}

/// A hull seen from above: two curves meeting in a point at each end. Outline in (x, z).
fn lens_outline(n: usize) -> Vec<Vec2> {
    let mut o = vec![Vec2::new(-0.5, 0.0)];
    quad_curve(
        Vec2::new(-0.5, 0.0),
        Vec2::new(0.0, 1.0),
        Vec2::new(0.5, 0.0),
        n,
        &mut o,
    );
    quad_curve(
        Vec2::new(0.5, 0.0),
        Vec2::new(0.0, -1.0),
        Vec2::new(-0.5, 0.0),
        n,
        &mut o,
    );
    o.pop();
    o
}

/// One point at +x, a round stern.
fn drop_outline(n: usize) -> Vec<Vec2> {
    let mut o = vec![Vec2::new(0.5, 0.0)];
    cubic_curve(
        Vec2::new(0.5, 0.0),
        Vec2::new(0.15, 0.667),
        Vec2::new(-0.5, 0.667),
        Vec2::new(-0.5, 0.0),
        n,
        &mut o,
    );
    cubic_curve(
        Vec2::new(-0.5, 0.0),
        Vec2::new(-0.5, -0.667),
        Vec2::new(0.15, -0.667),
        Vec2::new(0.5, 0.0),
        n,
        &mut o,
    );
    o.pop();
    o
}

/// A flat outline in x (length) and z (width), one unit across, pulled up into a prism one unit tall; its sides are
/// smooth where they turn gently and creased where they turn sharply (the points), its top and bottom edges sharp.
/// taper: how wide the bottom is against the top (a keel narrows to an edge).
fn prism(outline: &[Vec2], taper: f32) -> Geo {
    let mut g = Geo::default();
    let n = outline.len();
    // the shape's outline is drawn in (x, y) and laid flat with y going to -z, as three.js's rotateX(-PI/2) does
    let top: Vec<Vec3> = outline.iter().map(|p| Vec3::new(p.x, 0.5, -p.y)).collect();
    let bot: Vec<Vec3> = outline
        .iter()
        .map(|p| Vec3::new(p.x * taper, -0.5, -p.y * taper))
        .collect();
    // each side face's normal, pointing out of the outline
    let centre = top.iter().copied().sum::<Vec3>() / n as f32;
    let face: Vec<Vec3> = (0..n)
        .map(|i| {
            let j = (i + 1) % n;
            let f = (top[j] - top[i]).cross(bot[i] - top[i]).normalize_or_zero();
            if f.dot(top[i] - Vec3::new(centre.x, top[i].y, centre.z)) < 0.0 {
                -f
            } else {
                f
            }
        })
        .collect();
    const CREASE: f32 = 0.6;
    for i in 0..n {
        let j = (i + 1) % n;
        // the normal at each end of this face: shared with the neighbour when the turn is gentle
        let at = |k: usize, other: usize| {
            let (a, b) = (face[k], face[other]);
            if a.angle_between(b) < CREASE {
                (a + b).normalize()
            } else {
                a
            }
        };
        let ni = at(i, (i + n - 1) % n);
        let nj = at(i, j);
        let a = g.vert(top[i], ni);
        let b = g.vert(top[j], nj);
        let c = g.vert(bot[j], nj);
        let d = g.vert(bot[i], ni);
        g.quad(a, b, c, d);
    }
    g.flat(&top, Vec3::Y);
    let mut b2 = bot.clone();
    b2.reverse();
    g.flat(&b2, Vec3::NEG_Y);
    g
}

/// A block narrowing to an edge at +x: the convex hull of a square end and an upright edge.
fn prow() -> Geo {
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let (a, b, c, d) = (
        p(-0.5, -0.5, -0.5),
        p(-0.5, -0.5, 0.5),
        p(-0.5, 0.5, -0.5),
        p(-0.5, 0.5, 0.5),
    );
    let (e, f) = (p(0.5, -0.5, 0.0), p(0.5, 0.5, 0.0));
    let mut g = Geo::default();
    let normal = |pts: &[Vec3]| {
        let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalize();
        let mid = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
        if n.dot(mid) < 0.0 { -n } else { n }
    };
    for face in [
        vec![a, b, d, c],
        vec![a, c, f, e],
        vec![b, d, f, e],
        vec![c, d, f],
        vec![a, b, e],
    ] {
        let n = normal(&face);
        g.flat(&face, n);
    }
    g
}

/// A thin upright blade: the lens stood on edge, its outline in x and y, its thickness in z (a quarter turn about x).
fn fin(n: usize) -> Geo {
    let mut g = prism(&lens_outline(n), 1.0);
    let turn = |v: Vec3| Vec3::new(v.x, -v.z, v.y);
    for p in &mut g.pos {
        *p = turn(*p);
    }
    for n in &mut g.nrm {
        *n = turn(*n);
    }
    g
}

/// Every stretched shape, one unit across, at three levels of detail: the curved ones are drawn with fewer points
/// when the piece is small, as nobody sees the difference and the hall has many thousand small pieces.
pub struct Shapes {
    geos: Vec<(Shape, Geo)>,
    mid: Vec<(Shape, Geo)>,
    low: Vec<(Shape, Geo)>,
    /// a thin rod needs fewer sides than a great column
    rod: Geo,
}

impl Default for Shapes {
    fn default() -> Self {
        Self::new()
    }
}

impl Shapes {
    pub fn new() -> Self {
        let set = |n: usize, round: usize| {
            vec![
                (Shape::Box, cube()),
                (Shape::Cyl, column(0.5, 0.5, round)),
                (Shape::Cone, column(0.0, 0.5, round)),
                (Shape::Lens, prism(&lens_outline(n), 1.0)),
                (Shape::Drop, prism(&drop_outline(n), 1.0)),
                (Shape::Keel, prism(&lens_outline(n), 0.3)),
                (Shape::Prow, prow()),
                (Shape::Fin, fin(n)),
                (Shape::Tile, cube()),
            ]
        };
        Shapes {
            geos: set(28, 32),
            mid: set(14, 20),
            low: set(7, 12),
            rod: column(0.5, 0.5, 10),
        }
    }
    pub fn get(&self, s: Shape) -> &Geo {
        &self.geos.iter().find(|(k, _)| *k == s).unwrap().1
    }
    /// the shape drawn finely enough for a piece of this size (its largest width in metres)
    pub fn sized(&self, s: Shape, size: f32) -> &Geo {
        let set = if size < 7.0 {
            &self.low
        } else if size < 30.0 {
            &self.mid
        } else {
            &self.geos
        };
        &set.iter().find(|(k, _)| *k == s).unwrap().1
    }
}

/// How a batch measures its plating (src/hallview.js PLATE): stretched shapes in their own metres, strips along the
/// length of a top and bands round a side; turned forms by the arc round the axis, worked out in the shader.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Plating {
    Part,
    Whole,
}

/// Many pieces gathered into one mesh.
#[derive(Default)]
pub struct Batch {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

fn quat(q: [f64; 4]) -> Quat {
    Quat::from_xyzw(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32)
}

fn v3(v: [f64; 3]) -> Vec3 {
    Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

impl Batch {
    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }
    pub fn triangles(&self) -> usize {
        self.idx.len() / 3
    }

    /// One shape at centre c, half sizes h, turned by q, in colour col.
    pub fn piece(&mut self, geo: &Geo, c: Vec3, h: Vec3, q: Quat, col: [f32; 4]) {
        let base = self.pos.len() as u32;
        let scale = h * 2.0;
        for (p, n) in geo.pos.iter().zip(&geo.nrm) {
            let lp = *p * scale;
            self.pos.push((c + q * lp).to_array());
            // normals of a stretched shape: through the inverse scale
            let wn = (q * (*n / scale.max(Vec3::splat(1e-6)))).normalize_or_zero();
            self.nrm.push(wn.to_array());
            self.col.push(col);
            // the plating: strips along the length of a top (across z), bands round a side (along y)
            let pg = if n.y.abs() > 0.7 { lp.z / 1.1 } else { lp.y / 0.6 };
            self.uv.push([pg, p.y]);
        }
        self.idx.extend(geo.idx.iter().map(|i| i + base));
    }

    /// A floor plate: a thin box whose top edges are bevelled by a couple of centimetres whatever its size, so every
    /// plate's edge catches the light. Its underside is never seen and is left out.
    pub fn tile(&mut self, c: Vec3, h: Vec3, q: Quat, col: [f32; 4]) {
        let b = 0.02f32.min(h.x * 0.4).min(h.z * 0.4).min(h.y * 1.2);
        let mut g = Geo::default();
        let (x0, z0, y0, y1) = (h.x - b, h.z - b, h.y - b, -h.y);
        g.flat(
            &[
                Vec3::new(-x0, h.y, -z0),
                Vec3::new(x0, h.y, -z0),
                Vec3::new(x0, h.y, z0),
                Vec3::new(-x0, h.y, z0),
            ],
            Vec3::Y,
        );
        for (dir, ex, ez) in [
            (Vec3::X, Vec3::Z, h.z),
            (Vec3::NEG_X, Vec3::Z, h.z),
            (Vec3::Z, Vec3::X, h.x),
            (Vec3::NEG_Z, Vec3::X, h.x),
        ] {
            let out = dir * dir.abs().dot(h);
            let inn = dir * (dir.abs().dot(h) - b);
            let e_in = ex * (ez - b);
            let e_out = ex * ez;
            g.flat(
                &[
                    inn - e_in + Vec3::Y * h.y,
                    inn + e_in + Vec3::Y * h.y,
                    out + e_out + Vec3::Y * y0,
                    out - e_out + Vec3::Y * y0,
                ],
                (dir + Vec3::Y).normalize(),
            );
            g.flat(
                &[
                    out - e_out + Vec3::Y * y0,
                    out + e_out + Vec3::Y * y0,
                    out + e_out + Vec3::Y * y1,
                    out - e_out + Vec3::Y * y1,
                ],
                dir,
            );
        }
        let base = self.pos.len() as u32;
        // a faint gradient along the plate, and its bevelled edges darker, so each plate reads on its own
        for (p, n) in g.pos.iter().zip(&g.nrm) {
            self.pos.push((c + q * *p).to_array());
            self.nrm.push((q * *n).to_array());
            let k = (1.0 + 0.06 * p.x / h.x.max(1e-6)) * if p.y < h.y - 1e-6 { 0.72 } else { 1.0 };
            self.col.push([col[0] * k, col[1] * k, col[2] * k, col[3]]);
            self.uv.push([0.0, p.y / h.y.max(1e-6) * 0.5]);
        }
        self.idx.extend(g.idx.iter().map(|i| i + base));
    }

    pub fn add_piece(&mut self, shapes: &Shapes, b: &Piece, col: [f32; 4]) {
        if b.shape == Shape::Tile {
            self.tile(v3(b.c), v3(b.h), quat(b.q), col);
            return;
        }
        let thin = b.shape == Shape::Cyl && b.h[0].max(b.h[2]) < 0.2;
        let size = 2.0 * b.h[0].max(b.h[2]).max(if b.shape == Shape::Fin { b.h[1] } else { 0.0 }) as f32;
        let geo = if thin { &shapes.rod } else { shapes.sized(b.shape, size) };
        self.piece(geo, v3(b.c), v3(b.h), quat(b.q), col);
    }

    /// A cross-section turned round an upright axis (three.js LatheGeometry: x = r sin(phi), z = r cos(phi)), its
    /// normals smooth across the profile as three.js makes them.
    pub fn lathe(&mut self, l: &Lathe, col: [f32; 4]) {
        let mut pts: Vec<Vec2> = l.pts.iter().map(|p| Vec2::new(p[0] as f32, p[1] as f32)).collect();
        // a line of light, or any fine line, needs no bevels: its four corners will do
        let lo = pts.iter().fold(Vec2::splat(f32::MAX), |m, p| m.min(*p));
        let hi = pts.iter().fold(Vec2::splat(f32::MIN), |m, p| m.max(*p));
        let fine = (hi - lo).min_element() < 0.15;
        if pts.len() > 5 && pts.first() == pts.last() && (l.kind.lit() || fine) {
            // each corner twice, so the normals stay sharp at the corners (a zero-length segment between them)
            let (c1, c3) = (Vec2::new(hi.x, lo.y), Vec2::new(lo.x, hi.y));
            pts = vec![lo, c1, c1, hi, hi, c3, c3, lo];
        }
        let rmax = pts.iter().fold(0.0f32, |m, p| m.max(p.x));
        let (phi0, len) = match l.arc {
            Some([a, b]) => (a as f32, b as f32),
            None => (0.0, 2.0 * PI),
        };
        // segments: fine enough that the chord stays short on the great wall, never coarse on small rings
        let full = ((rmax * 0.8).ceil() as usize).clamp(64, 300);
        let seg = ((full as f32 * len / (2.0 * PI)).ceil() as usize).max(8);
        // the profile's normals (r, y), as three.js: each segment's normal (dy, -dx), averaged at shared points
        let m = pts.len();
        let seg_n: Vec<Vec2> = (0..m - 1)
            .map(|i| {
                let d = pts[i + 1] - pts[i];
                Vec2::new(d.y, -d.x).normalize_or_zero()
            })
            .collect();
        let pn: Vec<Vec2> = (0..m)
            .map(|i| {
                if i == 0 {
                    seg_n[0]
                } else if i == m - 1 {
                    seg_n[m - 2]
                } else {
                    (seg_n[i - 1] + seg_n[i]).normalize_or_zero()
                }
            })
            .collect();
        let c = v3(l.c);
        let q = quat(l.q);
        let s = v3(l.s);
        let base = self.pos.len() as u32;
        for k in 0..=seg {
            let phi = phi0 + len * k as f32 / seg as f32;
            let (sn, cs) = phi.sin_cos();
            for i in 0..m {
                let p = Vec3::new(pts[i].x * sn, pts[i].y, pts[i].x * cs);
                let n = Vec3::new(pn[i].x * sn, pn[i].y, pn[i].x * cs);
                self.pos.push((c + q * (p * s)).to_array());
                self.nrm.push((q * n).normalize_or_zero().to_array());
                self.col.push(col);
                self.uv.push([0.0, 0.0]);
            }
        }
        let mm = m as u32;
        for k in 0..seg as u32 {
            for i in 0..mm - 1 {
                let a = base + k * mm + i;
                let b = base + (k + 1) * mm + i;
                // skip segments of zero length (a profile that doubles back on a point)
                if (pts[i as usize + 1] - pts[i as usize]).length_squared() < 1e-12 {
                    continue;
                }
                self.tri_oriented(a, b, b + 1);
                self.tri_oriented(a, b + 1, a + 1);
            }
        }
    }

    fn tri_oriented(&mut self, a: u32, b: u32, c: u32) {
        let p = |i: u32| Vec3::from_array(self.pos[i as usize]);
        let n = |i: u32| Vec3::from_array(self.nrm[i as usize]);
        let geo = (p(b) - p(a)).cross(p(c) - p(a));
        if geo.length_squared() < 1e-14 {
            return;
        }
        if geo.dot(n(a) + n(b) + n(c)) >= 0.0 {
            self.idx.extend([a, b, c]);
        } else {
            self.idx.extend([a, c, b]);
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
}
