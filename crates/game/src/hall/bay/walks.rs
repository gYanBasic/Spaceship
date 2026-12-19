//! The walkways, from the sim's own walks (the solids a fighter stands on are the same strips): the original floors
//! thin and fine (plates with seams, a stepped fascia, the balcony and terraces on deep keels into the wall, the
//! freight ramps on stringers and brackets), the robots' own rough and boxy (planks, trusses, clamps), rails wherever
//! a fall is beyond the edge. Every top is flush with the solid's top, so feet stand on what is drawn.

use super::mesh::*;
use super::parts::{studs, v};
use super::{Ctx, Surf};
use bevy::prelude::*;
use sim::places::bay::route::{RAIL, STAIRS};
use sim::places::bay::{BAY, Walk, WalkKind};

/// A walk in f32: points, left of travel, reach to the right (lo) and left (hi).
struct W {
    p: Vec<Vec3>,
    l: Vec<Vec3>,
    lo: Vec<f32>,
    hi: Vec<f32>,
}

impl W {
    fn of(w: &Walk) -> W {
        let n = w.pts.len();
        W {
            p: w.pts.iter().map(|q| v(*q)).collect(),
            l: (0..n).map(|i| v(w.left(i))).collect(),
            lo: w.lo.iter().map(|x| *x as f32).collect(),
            hi: w.hi.iter().map(|x| *x as f32).collect(),
        }
    }
    fn at(&self, i: usize, u: f32) -> Vec3 {
        self.p[i] + self.l[i] * u
    }
    /// The point at fraction t along segment i, u across (as a fraction 0 right .. 1 left).
    fn grid(&self, i: usize, t: f32, f: f32) -> Vec3 {
        let a = self.at(i, lerp(self.lo[i], self.hi[i], f));
        let b = self.at(i + 1, lerp(self.lo[i + 1], self.hi[i + 1], f));
        a.lerp(b, t)
    }
    fn width(&self, i: usize) -> f32 {
        self.hi[i] - self.lo[i]
    }
}

impl Ctx<'_> {
    pub fn walks(&mut self) {
        let bay = self.bay;
        for (wi, w) in bay.walks.iter().enumerate() {
            if w.kind == WalkKind::Floor || w.pts.len() < 2 {
                continue;
            }
            self.chunk = super::WALKS + wi as u32;
            let mut ww = W::of(w);
            // where walks meet, their ends lie over each other in one plane (a ramp's foot on a terrace, a landing
            // between ramps, the catwalk onto the balcony): each kind of walk is drawn a few centimetres above the
            // one it runs onto, so the two floors never fight in the depth buffer
            let lift = match w.kind {
                WalkKind::Landing => 0.025,
                WalkKind::Ramp => 0.05,
                WalkKind::Catwalk | WalkKind::Scaffold => 0.035,
                WalkKind::Inside => 0.015,
                _ => 0.0,
            };
            for p in &mut ww.p {
                p.y += lift;
            }
            let seed = wi as u32 * 7717 + 13;
            match w.kind {
                WalkKind::Balcony | WalkKind::Terrace => {
                    // the balcony: one grating strip along its walking line, and some plates gone (the frame under
                    // them showing); the terraces plain
                    let balcony = w.kind == WalkKind::Balcony;
                    self.plates(&ww, Surf::Deck, 2.4, 3.4, balcony, if balcony { 0.15 } else { 0.0 }, seed);
                    self.shelf_body(&ww, w.kind == WalkKind::Balcony, seed);
                }
                WalkKind::Ramp | WalkKind::Landing => {
                    self.plates(&ww, Surf::Deck, 2.4, 2.6, false, 0.0, seed);
                    self.ramp_body(&ww, w, seed);
                    if w.kind == WalkKind::Ramp {
                        self.ramp_kit(&ww, seed);
                    }
                }
                WalkKind::Catwalk | WalkKind::Scaffold | WalkKind::Inside => {
                    self.planks(&ww, w.kind, seed);
                    // the way off the balcony: the catwalk that leaves it carries a string of lamps
                    let by = bay.walks.iter().find(|b| b.kind == WalkKind::Balcony).map(|b| b.pts[0].y as f32);
                    if w.kind == WalkKind::Catwalk
                        && let Some(by) = by
                    {
                        let (a, b) = (ww.p[0].y, ww.p[ww.p.len() - 1].y);
                        if (a - by).abs() < 0.6 || (b - by).abs() < 0.6 {
                            self.lamp_string(&ww, (b - by).abs() < (a - by).abs(), seed);
                        }
                    }
                }
                WalkKind::Floor => {}
            }
            self.rails(w, seed);
        }
    }

    /// Plates on a floor: about `along` by `across` metres, seams between them (the base under them shows), a few
    /// shades, some stepped, flush with the walk's top; with `strip` the middle column is one long grating, and a share
    /// (`missing`) of the plates are gone, the joists under them showing.
    #[allow(clippy::too_many_arguments)]
    fn plates(&mut self, w: &W, s: Surf, along: f32, across: f32, strip: bool, missing: f32, seed: u32) {
        let mut grid: Vec<[Vec3; 4]> = Vec::new();
        let mut gone: Vec<[Vec3; 4]> = Vec::new();
        let gap = 0.05;
        let n = w.p.len();
        // the base, a little under the plates: what the seams show
        {
            let m = self.t(Surf::Dark);
            m.tone = 0.3;
            for i in 0..n - 1 {
                let d = -Vec3::Y * 0.1;
                m.quad(w.at(i, w.lo[i]) + d, w.at(i + 1, w.lo[i + 1]) + d, w.at(i + 1, w.hi[i + 1]) + d, w.at(i, w.hi[i]) + d);
            }
            m.tone = 1.0;
        }
        let m = self.t(s);
        let mut run = 0.0f32;
        for i in 0..n - 1 {
            let seg = w.p[i].distance(w.p[i + 1]);
            if seg < 1e-3 {
                continue;
            }
            // plates along this segment: cut where the running length crosses a plate's end
            let mut cuts = vec![0.0f32];
            let mut next = (run / along).floor() * along + along;
            while next < run + seg {
                cuts.push((next - run) / seg);
                next += along;
            }
            cuts.push(1.0);
            let wd = w.width(i).max(0.5);
            let k = (wd / across).round().max(1.0) as usize;
            for c in cuts.windows(2) {
                let (t0, t1) = (c[0], c[1]);
                let row = ((run + seg * t0) / along).floor() as u32;
                for j in 0..k {
                    let (f0, f1) = (j as f32 / k as f32, (j + 1) as f32 / k as f32);
                    let h = |q: u32| hash(seed.wrapping_add(row * 131 + j as u32 * 17 + q));
                    // seams: shrink each plate by the gap in both directions
                    let gt = gap / seg.max(0.1);
                    let gf = gap / wd;
                    let (a0, a1) = ((t0 + gt).min(t1), (t1 - gt).max(t0));
                    let (b0, b1) = (f0 + gf, f1 - gf);
                    if a1 <= a0 {
                        continue;
                    }
                    let q = [w.grid(i, a0, b0), w.grid(i, a1, b0), w.grid(i, a1, b1), w.grid(i, a0, b1)];
                    if strip && j == k / 2 {
                        grid.push(q);
                        continue;
                    }
                    // gone in small clusters (by row pairs), never in the grating column
                    if hash(seed.wrapping_add((row / 2) * 977 + j as u32 * 31 + 5)) < missing * 1.6 && h(3) < 0.65 {
                        gone.push(q);
                        continue;
                    }
                    m.tone = 0.85 + 0.28 * h(0);
                    let lift = if h(1) < 0.06 { Vec3::Y * 0.04 } else { Vec3::ZERO };
                    m.quad(
                        w.grid(i, a0, b0) + lift,
                        w.grid(i, a1, b0) + lift,
                        w.grid(i, a1, b1) + lift,
                        w.grid(i, a0, b1) + lift,
                    );
                }
            }
            run += seg;
        }
        m.tone = 1.0;
        // the gratings: a frame flush with the plates, bars across it, the dark base showing between
        let m = self.t(Surf::Dark);
        for q in grid {
            let along = q[1] - q[0];
            let across = q[3] - q[0];
            let e = Vec3::Y * -0.03;
            for (a, b) in [(q[0], q[1]), (q[3], q[2]), (q[0], q[3]), (q[1], q[2])] {
                m.beam(a + e, b + e, Vec3::Y, 0.06, 0.03);
            }
            // bars wide apart and low in contrast against the base: fine bright bars shimmer as the camera moves
            m.tone = 0.6;
            let k = (along.length() / 0.4) as usize;
            for j in 1..k {
                let t = j as f32 / k as f32;
                m.beam(q[0] + along * t + e, q[3] + along * t + e, Vec3::Y, 0.03, 0.07);
            }
            m.tone = 1.0;
            let _ = across;
        }
        // where plates are gone: the joists they sat on, the bed below dark
        m.tone = 0.8;
        for q in gone {
            let along = q[1] - q[0];
            for t in [0.08f32, 0.5, 0.92] {
                let (a, b) = (q[0] + along * t, q[3] + along * t);
                m.beam(a - Vec3::Y * 0.055, b - Vec3::Y * 0.055, Vec3::Y, 0.04, 0.06);
            }
        }
        m.tone = 1.0;
    }

    /// The robots' kit where a freight ramp leaves a terrace (its upper end), against the wall: a ladder up the
    /// wall, junction boxes, a vent; the small detail gathers where they work.
    fn ramp_kit(&mut self, w: &W, seed: u32) {
        let nave = self.bay.nave;
        let n = w.p.len();
        let top = if w.p[0].y > w.p[n - 1].y { 0 } else { n - 1 };
        let p = w.p[top];
        let p64 = |p: Vec3| sim::math::V3::new(p.x as f64, p.y as f64, p.z as f64);
        let th = nave.theta(p64(p));
        let inw = v(nave.inward(th));
        let along = inw.cross(Vec3::Y);
        let wall = v(nave.inset(th, 0.25, p.y as f64));
        if wall.distance(p) > 30.0 {
            return;
        }
        let h = |i: u32| hash(seed.wrapping_add(i * 37 + 1100));
        let side = if h(0) < 0.5 { 1.0 } else { -1.0 };
        let o = wall + along * (side * (3.0 + 2.0 * h(1)));
        // the ladder: two rails and rungs, 6 m up the wall to a hatch box
        let m = self.t(Surf::Adapt);
        for e in [-0.3f32, 0.3] {
            m.beam(o + along * e + inw * 0.2, o + along * e + inw * 0.2 + Vec3::Y * 6.0, inw, 0.04, 0.04);
        }
        let mut y = 0.3;
        while y < 6.0 {
            m.beam(o + inw * 0.2 + Vec3::Y * y - along * 0.3, o + inw * 0.2 + Vec3::Y * y + along * 0.3, Vec3::Y, 0.025, 0.025);
            y += 0.35;
        }
        let d = self.t(Surf::Dark);
        d.cuboid(o + Vec3::Y * 6.5 + inw * 0.3, along * 0.8, Vec3::Y * 0.5, inw * 0.3);
        // junction boxes, stepped, at robot height, a conduit between them
        let j = o - along * (side * (2.2 + h(2)));
        d.cuboid(j + Vec3::Y * 1.4 + inw * 0.25, along * 0.45, Vec3::Y * 0.6, inw * 0.25);
        d.cuboid(j + Vec3::Y * 1.2 + inw * 0.25 - along * (side * 1.1), along * 0.3, Vec3::Y * 0.35, inw * 0.2);
        d.cuboid(j + Vec3::Y * 2.2 + inw * 0.3, along * 0.2, Vec3::Y * 0.2, inw * 0.3);
        let mm = self.t(Surf::Matte);
        mm.beam(j + Vec3::Y * 2.0 + inw * 0.15, o + Vec3::Y * 2.0 + inw * 0.15, inw, 0.06, 0.06);
        // a vent: a box with louvres, low on the wall
        let vc = o + along * (side * (1.6 + h(3))) + Vec3::Y * 0.7;
        let d = self.t(Surf::Dark);
        d.cuboid(vc + inw * 0.2, along * 0.7, Vec3::Y * 0.5, inw * 0.2);
        for q in 0..4 {
            d.cuboid(vc + inw * 0.43 + Vec3::Y * (-0.3 + 0.2 * q as f32), along * 0.6, Vec3::Y * 0.03, inw * 0.04);
        }
        // a lit tag: AHIMSA's green on the junction box, dim
        let g = self.t(Surf::Green);
        g.tone = 0.25;
        g.cuboid(j + Vec3::Y * 1.75 + inw * 0.51, along * 0.12, Vec3::Y * 0.05, inw * 0.01);
        g.tone = 1.0;
    }

    /// A string of small warm lamps on a sagging wire along a catwalk's outer rail, from its end on the balcony: the
    /// way down reads from the start. A post with a lamp each side of where it leaves the balcony.
    fn lamp_string(&mut self, w: &W, from_end: bool, seed: u32) {
        let mut pts = w.p.clone();
        let (mut lo, mut hi) = (w.lo.clone(), w.hi.clone());
        let _ = &mut lo;
        if from_end {
            pts.reverse();
            lo.reverse();
            hi.reverse();
        }
        let n = pts.len();
        let total = length(&pts);
        let reach = total.min(140.0);
        let side_at = |i: usize| -> Vec3 {
            let d = flat(pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]);
            Vec3::Y.cross(d).normalize_or(Vec3::X)
        };
        // the two posts at the balcony: either side of the catwalk's start
        let (p0, s0) = (pts[0], side_at(0));
        let half = (hi[0] - lo[0]) * 0.5 + 0.25;
        for e in [-1.0f32, 1.0] {
            let foot = p0 + s0 * (e * half);
            let m = self.t(Surf::Adapt);
            m.beam(foot, foot + Vec3::Y * 3.2, Vec3::X, 0.09, 0.09);
            m.cuboid(foot + Vec3::Y * 0.15, Vec3::X * 0.3, Vec3::Y * 0.15, Vec3::Z * 0.3);
            self.t(Surf::Lamp).cuboid(foot + Vec3::Y * 3.35, Vec3::X * 0.2, Vec3::Y * 0.15, Vec3::Z * 0.2);
            self.lamps.push((foot + Vec3::Y * 3.0, [1.0, 0.74, 0.48], 3000.0, 22.0));
        }
        // the wire: posts every 7 m on the outer edge, sagging between, a bulb every 1.75 m
        let at = |d: f32| -> (Vec3, Vec3) {
            let (p, dir) = point_at(&pts, d / total.max(1e-3));
            (p, dir)
        };
        let post = 7.0;
        let k = (reach / post) as usize;
        let mut bulbs = 0u32;
        for j in 0..k {
            let (pa, da) = at(j as f32 * post);
            let (pb, db) = at((j + 1) as f32 * post);
            let (sa, sb) = (Vec3::Y.cross(flat(da)).normalize_or(Vec3::X), Vec3::Y.cross(flat(db)).normalize_or(Vec3::X));
            let i = ((j as f32 * post / total) * (n - 1) as f32) as usize;
            // the walk's hi edge (its sides turn round when it is walked from its end)
            let off = (hi[i.min(n - 1)] - 0.1) * if from_end { -1.0 } else { 1.0 };
            let (a, b) = (pa + sa * off + Vec3::Y * 2.3, pb + sb * off + Vec3::Y * 2.3);
            let m = self.t(Surf::Adapt);
            m.beam(a - Vec3::Y * 2.3, a + Vec3::Y * 0.1, Vec3::X, 0.04, 0.04);
            let wire: Vec<Vec3> = (0..=8).map(|q| {
                let t = q as f32 / 8.0;
                a.lerp(b, t) - Vec3::Y * (0.5 * 4.0 * t * (1.0 - t))
            }).collect();
            let mm = self.t(Surf::Matte);
            for ww in wire.windows(2) {
                mm.beam(ww[0], ww[1], Vec3::Y.cross(ww[1] - ww[0]).normalize_or(Vec3::X), 0.02, 0.02);
            }
            for q in [2usize, 6] {
                let c = wire[q] - Vec3::Y * 0.12;
                // a few dead
                let dead = hash(seed.wrapping_add(bulbs * 7 + 3)) < 0.2;
                let l = self.t(if dead { Surf::Dark } else { Surf::Lamp });
                l.cuboid(c, Vec3::X * 0.09, Vec3::Y * 0.11, Vec3::Z * 0.09);
                bulbs += 1;
            }
            if j % 2 == 0 {
                self.lamps.push((wire[4] - Vec3::Y * 0.3, [1.0, 0.74, 0.48], 1500.0, 14.0));
            }
        }
    }

    /// The balcony's and the terraces' bodies: a fascia stepped at the lip, then a keel sloping back into the wall
    /// (the low terraces stand on the floor), fins under it at an uneven rhythm, blocks along the lip.
    fn shelf_body(&mut self, w: &W, balcony: bool, seed: u32) {
        let n = w.p.len();
        let y = w.p[0].y;
        let to_floor = !balcony && y - (BAY as f32) < 40.0;
        let d = |i: usize| {
            let wd = -w.lo[i];
            if to_floor {
                y - BAY as f32
            } else if balcony {
                4.0 + wd * 0.35
            } else {
                6.0 + wd * 0.3
            }
        };
        let taper = if to_floor { -0.08 } else if balcony { 0.92 } else { 0.85 };
        let back = 3.0;
        let rings: Vec<Vec<Vec3>> = (0..n)
            .map(|i| {
                let (lo, hi) = (w.lo[i], w.hi[i] + back);
                let dd = d(i);
                let keel = lerp(lo, hi, taper);
                // its top sits under the plates' dark base (at -0.1), never level with it: two surfaces in one plane
                // fight in the depth buffer and sparkle through the seams
                let sec = [
                    (hi, -0.2),
                    (lo + 0.05, -0.2),
                    // the fascia: a band, a step in, a second band
                    (lo - 0.04, -0.15),
                    (lo - 0.04, -0.75),
                    (lo + 0.1, -0.85),
                    (lo + 0.1, -1.4),
                    (lo + 0.5, -1.6),
                    (keel, -dd),
                    (hi, -dd),
                ];
                sec.iter().map(|&(u, vy)| w.at(i, u) + Vec3::Y * vy).collect()
            })
            .collect();
        let body = Surf::Shelf;
        {
            let m = self.t(body);
            m.tone = if balcony { 0.95 } else { 0.72 };
            m.plate = (Vec3::Y, 1.1);
            // open at the back, which is in the wall: a camera behind the wall sees through it
            m.loft(&rings, false, false);
            // the caps face out of the ends (the sections run counter-clockwise looking along travel)
            let first: Vec<Vec3> = rings[0].iter().rev().copied().collect();
            m.cap(&first);
            m.cap(&rings[n - 1]);
            m.tone = 1.0;
            m.plate = (Vec3::Y, 2.4);
        }
        // fins under the keel, uneven, and blocks on the fascia at robot scale
        let m = self.t(Surf::Dark);
        let mut i = 1;
        let mut k = 0u32;
        while i < n - 1 {
            let (lo, dd) = (w.lo[i], d(i));
            if !to_floor {
                // on the keel's underside, standing out of it
                let a = w.at(i, lo + 0.5) - Vec3::Y * 1.6;
                let b = w.at(i, lerp(lo, w.hi[i] + back, taper)) - Vec3::Y * dd;
                let along = (w.p[(i + 1).min(n - 1)] - w.p[i - 1]).normalize_or(Vec3::X);
                let nn = along.cross(b - a).normalize_or(-Vec3::Y);
                let nn = if nn.y > 0.0 { -nn } else { nn };
                // a rib flush on the underside, and a knee brace from it down to the wall, so the shelf is held
                m.beam(a + nn * 0.2, b + nn * 0.2, along, 0.25, 0.2);
                let under = a.lerp(b, 0.4) + nn * 0.3;
                let foot = w.at(i, w.hi[i] - 0.2) - Vec3::Y * (dd + 5.0 + 3.0 * hash(seed + k * 7));
                m.beam(under, foot, along, 0.22, 0.22);
                m.cuboid(foot, along * 0.45, Vec3::Y * 0.6, (foot - under).with_y(0.0).normalize_or(Vec3::X) * 0.25);
            }
            let skip = 2 + (hash(seed + k * 3) * 4.0) as usize;
            i += skip;
            k += 1;
        }
        for i in 0..n - 1 {
            let (a, b) = (w.at(i, w.lo[i] - 0.04), w.at(i + 1, w.lo[i + 1] - 0.04));
            let out = -w.l[i];
            studs(m, a - Vec3::Y * 0.45, b - Vec3::Y * 0.45, out, 1.6, 0.18, seed + i as u32 * 29);
            if hash(seed + i as u32 * 5 + 1) < 0.25 {
                let c = a.lerp(b, 0.5) - Vec3::Y * 1.15 + out * 0.05;
                m.cuboid(c, (b - a).normalize_or(Vec3::X) * 0.7, Vec3::Y * 0.18, out * 0.15);
            }
        }
        // the wall behind the shelf at robot height: panel insets, single faces in the wall's own one-sided material,
        // so a camera behind the wall still looks through
        let m = self.t(Surf::Wall);
        for i in (0..n - 1).step_by(2) {
            let j = (i + 2).min(n - 1);
            let (a, b) = (w.at(i, w.hi[i] + 0.25), w.at(j, w.hi[j] + 0.25));
            let out = -w.l[i];
            let (nu, nw) = (2, 3);
            let (du, dw) = ((b - a) / nu as f32, Vec3::Y * (4.2 / nw as f32));
            for pu in 0..nu {
                for pw in 0..nw {
                    let h = |q: u32| hash(seed.wrapping_add((i * 31 + pu * 7 + pw) as u32 * 5 + q));
                    if h(0) < 0.15 {
                        continue;
                    }
                    let c = a + du * (pu as f32 + 0.5) + dw * (pw as f32 + 0.5) + out * (0.06 + 0.1 * h(1));
                    let (hu, hw) = (du * 0.5 - du.normalize_or(Vec3::X) * 0.06, dw * 0.5 - Vec3::Y * 0.06);
                    m.tone = 0.8 + 0.5 * h(2);
                    let (p0, p1, p2, p3) = (c - hu - hw, c + hu - hw, c + hu + hw, c - hu + hw);
                    if (p1 - p0).cross(p2 - p0).dot(out) > 0.0 {
                        m.quad(p0, p1, p2, p3);
                    } else {
                        m.quad(p0, p3, p2, p1);
                    }
                }
            }
            m.tone = 1.0;
        }
        // a line of light tucked under the lip's step: the balcony's, and the loading terrace's; most of it dead now,
        // a few lengths still lit, one flickering low
        // (the balcony's only, in short lengths: long thin strips under the terraces' lips read as stray lines)
        if balcony {
            let pts: Vec<Vec3> = (0..n).map(|i| w.at(i, w.lo[i] + 0.25) - Vec3::Y * 0.9).collect();
            let mut i = 0;
            let mut k = 0u32;
            while i + 1 < n {
                let len = 1 + (hash(seed + k * 3 + 1) * 2.0) as usize;
                let j = (i + len).min(n - 1);
                let h = hash(seed + k * 3 + 2);
                if h < 0.35 {
                    let g = self.t(Surf::Glow);
                    g.tone = if h < 0.1 { 0.2 } else { 0.5 };
                    g.glow_line(&pts[i..=j], 0.3);
                    g.tone = 1.0;
                }
                i = j;
                k += 1;
            }
        }
    }

    /// A freight ramp's body: a slab, stringers under both edges, cross ribs on its top where it is steep, brackets
    /// back to the wall.
    fn ramp_body(&mut self, w: &W, walk: &Walk, seed: u32) {
        let n = w.p.len();
        let nave = self.bay.nave;
        let m = self.t(Surf::Pale);
        m.tone = 0.7;
        let rings: Vec<Vec<Vec3>> = (0..n)
            .map(|i| {
                [(w.hi[i], -0.2), (w.lo[i], -0.2), (w.lo[i], -0.6), (w.hi[i], -0.6)]
                    .iter()
                    .map(|&(u, vy)| w.at(i, u) + Vec3::Y * vy)
                    .collect()
            })
            .collect();
        m.loft(&rings, true, false);
        m.cap(&rings[0]);
        m.cap(&rings[n - 1]);
        m.tone = 1.0;
        let m = self.t(Surf::Dark);
        for side in [0usize, 1] {
            let pts: Vec<Vec3> = (0..n)
                .map(|i| w.at(i, if side == 0 { w.lo[i] + 0.3 } else { w.hi[i] - 0.3 }) - Vec3::Y * 0.6)
                .collect();
            for p in pts.windows(2) {
                m.beam(p[0] - Vec3::Y * 0.4, p[1] - Vec3::Y * 0.4, Vec3::Y.cross(p[1] - p[0]), 0.18, 0.4);
            }
        }
        // ribs across where it is steep, so it reads as a ramp a robot can climb
        for i in 0..n - 1 {
            if walk.grade(i).abs() < STAIRS * 0.6 {
                continue;
            }
            let seg = w.p[i].distance(w.p[i + 1]);
            let k = (seg / 0.8) as usize;
            for j in 0..k {
                let t = (j as f32 + 0.5) / k as f32;
                let (a, b) = (w.grid(i, t, 0.04), w.grid(i, t, 0.96));
                let along = (w.p[i + 1] - w.p[i]).normalize();
                m.cuboid((a + b) * 0.5 + Vec3::Y * 0.03, (b - a) * 0.5, Vec3::Y * 0.03, along * 0.07);
            }
        }
        // brackets to the wall from the edge nearer it
        let mut s = 0.0;
        let mut next = 3.0 + 5.0 * hash(seed);
        for i in 0..n - 1 {
            s += w.p[i].distance(w.p[i + 1]);
            if s < next {
                continue;
            }
            next = s + 6.5 + 3.0 * hash(seed + i as u32);
            let p64 = |p: Vec3| sim::math::V3::new(p.x as f64, p.y as f64, p.z as f64);
            let (el, eh) = (w.at(i, w.lo[i]), w.at(i, w.hi[i]));
            let near = if nave.depth(p64(el)) < nave.depth(p64(eh)) { el } else { eh };
            let th = nave.theta(p64(near));
            let wall = v(nave.inset(th, 0.3, (near.y - 5.0) as f64));
            if wall.distance(near) > 40.0 {
                continue;
            }
            let along = (w.p[i + 1] - w.p[i]).normalize();
            let m = self.t(Surf::Dark);
            m.beam(near - Vec3::Y * 0.9, wall, along, 0.25, 0.25);
            m.cuboid(wall, along * 0.6, Vec3::Y * 0.9, (near - wall).with_y(0.0).normalize_or(Vec3::X) * 0.3);
            // a guide light on the outer edge: most are dead
            let far = if near == el { eh } else { el };
            if hash(seed + i as u32 * 3 + 5) < 0.3 {
                self.t(Surf::Glow).cuboid(far + Vec3::Y * 0.06, along * 0.18, Vec3::Y * 0.05, Vec3::Y.cross(along) * 0.06);
            }
        }
        // the robots' warm lamps on posts along the outer edge, every 20 to 30 m, so the way down reads from above
        let total: f32 = w.p.windows(2).map(|q| q[0].distance(q[1])).sum();
        let mut s = 0.0;
        let mut next = 6.0 + 8.0 * hash(seed + 41);
        for i in 0..n - 1 {
            let seg = w.p[i].distance(w.p[i + 1]);
            while next < s + seg && next < total - 2.0 {
                let t = (next - s) / seg.max(1e-3);
                let along = (w.p[i + 1] - w.p[i]).normalize_or(Vec3::X);
                let side = Vec3::Y.cross(flat(along)).normalize_or(Vec3::X);
                // the edge away from the wall
                let p64 = |p: Vec3| sim::math::V3::new(p.x as f64, p.y as f64, p.z as f64);
                let (el, eh) = (w.grid(i, t, 0.0), w.grid(i, t, 1.0));
                let edge = if nave.depth(p64(el)) > nave.depth(p64(eh)) { el } else { eh };
                let inward = if edge == el { side } else { -side };
                let foot = edge + inward * 0.25;
                let top = foot + Vec3::Y * 2.4;
                let m = self.t(Surf::Adapt);
                m.beam(foot, top, along, 0.07, 0.07);
                m.beam(top, top + inward * 0.6, Vec3::Y, 0.05, 0.05);
                let lamp = top + inward * 0.6 - Vec3::Y * 0.12;
                self.t(Surf::Lamp).cuboid(lamp, along * 0.16, Vec3::Y * 0.08, side * 0.16);
                self.lamps.push((lamp - Vec3::Y * 0.3, [1.0, 0.76, 0.5], 1800.0, 18.0));
                next += 20.0 + 10.0 * hash(seed + next as u32);
            }
            s += seg;
        }
    }

    /// The robots' floors: planks across, a little uneven in tone and length, on chords; a truss under the long
    /// spans, brackets to the wall along it.
    fn planks(&mut self, w: &W, kind: WalkKind, seed: u32) {
        let n = w.p.len();
        // steel deck plates across (salvaged, so a little uneven in shade), metre-wide, thin seams: metal, not boards
        let m = self.t(Surf::Deck);
        let mut k = 0u32;
        for i in 0..n - 1 {
            let seg = w.p[i].distance(w.p[i + 1]);
            if seg < 1e-3 {
                continue;
            }
            let along = (w.p[i + 1] - w.p[i]) / seg;
            let c = (seg / 1.2).ceil().max(1.0) as usize;
            for j in 0..c {
                let t = (j as f32 + 0.5) / c as f32;
                let h = |q: u32| hash(seed.wrapping_add(k * 13 + q));
                let (a, b) = (w.grid(i, t, 0.0), w.grid(i, t, 1.0));
                let mid = (a + b) * 0.5 - Vec3::Y * 0.04;
                m.tone = 0.8 + 0.18 * h(0);
                m.cuboid(mid, (b - a) * 0.5, Vec3::Y * 0.04, along * (seg / c as f32 * 0.5 - 0.02));
                k += 1;
            }
        }
        m.tone = 1.0;
        // chords under both edges, cross beams, and on the long spans a truss
        let long = kind == WalkKind::Catwalk;
        let depth = if long { 1.5 } else { 0.4 };
        let m = self.t(Surf::Matte);
        m.tone = 1.8;
        let chord = |side: f32, dy: f32| -> Vec<Vec3> {
            (0..n).map(|i| w.at(i, lerp(w.lo[i] + 0.15, w.hi[i] - 0.15, side)) - Vec3::Y * dy).collect()
        };
        let tops = [chord(0.0, 0.2), chord(1.0, 0.2)];
        let bots = [chord(0.0, depth), chord(1.0, depth)];
        for ch in tops.iter().chain(bots.iter().take(if long { 2 } else { 0 })) {
            for p in ch.windows(2) {
                let side = Vec3::Y.cross(p[1] - p[0]);
                m.beam(p[0], p[1], side, 0.1, 0.12);
            }
        }
        let mut s = 0.0;
        let mut next = 0.0;
        let mut up = true;
        for i in 0..n {
            if i > 0 {
                s += w.p[i - 1].distance(w.p[i]);
            }
            if s < next && i != n - 1 {
                continue;
            }
            next = s + 2.4;
            let (a, b) = (tops[0][i], tops[1][i]);
            let along = if i + 1 < n { w.p[i + 1] - w.p[i] } else { w.p[i] - w.p[i - 1] };
            m.beam(a - Vec3::Y * 0.05, b - Vec3::Y * 0.05, along, 0.09, 0.1);
            if long {
                for side in 0..2 {
                    let (t, bt) = (tops[side][i], bots[side][i]);
                    m.beam(t, bt, along, 0.07, 0.07);
                    // a diagonal to the next panel point, alternating
                    let j = (i + 3).min(n - 1);
                    let (from, to) = if up { (bt, tops[side][j]) } else { (t, bots[side][j]) };
                    m.beam(from, to, Vec3::Y.cross(along), 0.05, 0.05);
                }
                m.beam(bots[0][i], bots[1][i], along, 0.07, 0.07);
                // clamp blocks at the joints, at robot scale
                for b in &bots {
                    m.cuboid(b[i], along.normalize_or(Vec3::X) * 0.16, Vec3::Y * 0.14, Vec3::Y.cross(along).normalize_or(Vec3::Z) * 0.16);
                }
            }
            up = !up;
        }
        // a few lamps strung along the robots' long walks
        if long {
            let total: f32 = w.p.windows(2).map(|q| q[0].distance(q[1])).sum();
            let k = (total / 22.0) as usize;
            for j in 1..k {
                let (p, d) = point_at(&w.p, j as f32 / k as f32);
                let side = Vec3::Y.cross(flat(d)).normalize_or(Vec3::X);
                let i = (j * (n - 1) / k).min(n - 1);
                // on a pole above the rail, big enough to read from the balcony across the hall
                let foot = p + side * (w.hi[i] - 0.1);
                let at = foot + Vec3::Y * 3.0;
                self.t(Surf::Adapt).beam(foot, at, d, 0.06, 0.06);
                self.t(Surf::Lamp).cuboid(at + Vec3::Y * 0.15, d * 0.22, Vec3::Y * 0.16, side * 0.22);
                self.lamps.push((at, [1.0, 0.74, 0.48], 2600.0, 22.0));
            }
        }
    }

    /// Rails along the edges a fall is beyond: posts, a top rail, a mid rail; the original's polished, the robots'
    /// boxy and clamped.
    fn rails(&mut self, walk: &Walk, seed: u32) {
        let adapted = walk.kind.adapted();
        let rail = RAIL as f32;
        for (ri, run) in walk.rails.iter().enumerate() {
            let pts: Vec<Vec3> = run.iter().map(|q| v(*q)).collect();
            if pts.len() < 2 {
                continue;
            }
            // thin the run: a point every ~2.5 m, and always the ends
            let mut keep = vec![pts[0]];
            let mut acc = 0.0;
            for p in pts.windows(2) {
                acc += p[0].distance(p[1]);
                if acc >= 2.5 {
                    keep.push(p[1]);
                    acc = 0.0;
                }
            }
            if keep.last() != pts.last() {
                keep.push(*pts.last().unwrap());
            }
            // posts and bars matte: thin satin bars catch the bright haze and read as shimmering lines from afar
            let post_s = Surf::Matte;
            for (k, p) in keep.iter().enumerate() {
                let m = self.t(post_s);
                let w = if adapted { 0.06 + 0.03 * hash(seed + ri as u32 * 97 + k as u32) } else { 0.045 };
                m.cuboid(*p + Vec3::Y * (rail * 0.5), Vec3::X * w, Vec3::Y * (rail * 0.5), Vec3::Z * w);
                if adapted && hash(seed + k as u32 * 3 + 7) < 0.3 {
                    m.cuboid(*p + Vec3::Y * (rail * 0.55), Vec3::X * 0.12, Vec3::Y * 0.08, Vec3::Z * 0.12);
                }
            }
            for p in keep.windows(2) {
                let side = Vec3::Y.cross(p[1] - p[0]);
                let m = self.t(Surf::Matte);
                if adapted {
                    m.tone = 2.4;
                    m.beam(p[0] + Vec3::Y * rail, p[1] + Vec3::Y * rail, side, 0.05, 0.05);
                    m.beam(p[0] + Vec3::Y * 0.6, p[1] + Vec3::Y * 0.6, side, 0.035, 0.035);
                } else {
                    m.tone = 1.6;
                    m.beam(p[0] + Vec3::Y * rail, p[1] + Vec3::Y * rail, side, 0.035, 0.03);
                    m.beam(p[0] + Vec3::Y * 0.6, p[1] + Vec3::Y * 0.6, side, 0.025, 0.025);
                    m.beam(p[0] + Vec3::Y * 0.08, p[1] + Vec3::Y * 0.08, side, 0.015, 0.08);
                }
                m.tone = 1.0;
            }
        }
    }
}
