//! The bay's parts as meshes, role by role (after the grey-box's `build`, crates/game/examples/greybox/launch.rs),
//! with real detail: big forms smooth (curves, tapers, sharp edges), robot-scale boxy detail where robots stand and
//! along every seam (stepped plates, small blocks, panel insets), the robots' adaptations rougher and bracketed on.

use super::mesh::*;
use super::{Ctx, Surf};
use bevy::prelude::*;
use sim::places::bay::{BAY, FLOOR, Job, Layer, ROOF, STERN, State};
use std::f32::consts::{PI, TAU};

/// A bay point as f32.
pub fn v(p: sim::math::V3) -> Vec3 {
    Vec3::new(p.x as f32, p.y as f32, p.z as f32)
}

/// The vehicle's frame in f32 (sim::places::bay::VFrame).
pub struct F {
    pub f: sim::places::bay::VFrame,
    pub base: Vec3,
    pub a: Vec3,
    pub u: Vec3,
    pub w: Vec3,
    pub len: f32,
    pub rs: f32,
    pub dish: f32,
}

impl F {
    pub fn new(f: sim::places::bay::VFrame) -> F {
        F { base: v(f.base), a: v(f.a), u: v(f.u), w: v(f.w), len: f.len as f32, rs: f.rs as f32, dish: f.dish as f32, f }
    }
    pub fn axis(&self, d: f32) -> Vec3 {
        self.base + self.a * d
    }
    pub fn round(&self, phi: f32) -> Vec3 {
        self.u * phi.cos() + self.w * phi.sin()
    }
    pub fn spine(&self, d: f32) -> f32 {
        self.f.spine(d as f64) as f32
    }
    pub fn back(&self, rho: f32) -> f32 {
        self.f.back(rho as f64) as f32
    }
    pub fn env(&self, d: f32, phi: f32) -> f32 {
        self.f.env(d as f64, phi as f64) as f32
    }
    pub fn surface(&self, d: f32, phi: f32, out: f32) -> Vec3 {
        self.axis(d) + self.round(phi) * (self.env(d, phi) + out)
    }
    pub fn shield(&self) -> Vec3 {
        self.axis(self.len)
    }
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Robot-scale blocks round a cylinder: n of them at seeded heights and angles, standing proud of radius r.
pub fn greeble(m: &mut M, base: Vec3, axis: Vec3, len: f32, r: f32, n: usize, seed: u32) {
    let (u, w) = basis(axis);
    for k in 0..n as u32 {
        let hk = |i: u32| hash(seed.wrapping_mul(31).wrapping_add(k * 7 + i));
        let a = TAU * hk(0);
        let rad = u * a.cos() + w * a.sin();
        let tan = axis.cross(rad);
        let (sx, sy, sz) = (0.4 + 1.4 * hk(2), 0.25 + 0.7 * hk(3), 0.5 + 2.2 * hk(4));
        let c = base + axis * ((0.05 + 0.9 * hk(1)) * len) + rad * (r + sy);
        m.cuboid(c, tan * sx, rad * sy, axis * sz);
        // a smaller block stepped on top of some, as the robot's plating steps
        if hk(5) < 0.45 {
            m.cuboid(c + rad * (sy + 0.15), tan * (sx * 0.55), rad * 0.15, axis * (sz * 0.6));
        }
    }
}

/// A row of small blocks along a line on a surface (bolts, clamps, junction boxes), facing `out`.
pub fn studs(m: &mut M, a: Vec3, b: Vec3, out: Vec3, every: f32, size: f32, seed: u32) {
    let n = (a.distance(b) / every).floor().max(1.0) as usize;
    let along = (b - a).normalize_or(Vec3::X);
    let across = out.cross(along).normalize_or(Vec3::Z);
    for k in 0..=n {
        let h = |i: u32| hash(seed.wrapping_add(k as u32 * 13 + i));
        if h(0) < 0.18 {
            continue;
        }
        let c = a.lerp(b, k as f32 / n as f32) + out * (size * 0.5);
        let s = size * (0.6 + 0.8 * h(1));
        m.cuboid(c, along * (s * (0.6 + h(2))), out * (size * 0.5), across * (s * 0.6));
    }
}

/// Panel insets on a flat area: a grid of thin plates a little proud of it, some missing, some stepped.
#[allow(clippy::too_many_arguments)]
pub fn panels(m: &mut M, o: Vec3, u: Vec3, w: Vec3, out: Vec3, nu: usize, nw: usize, gap: f32, seed: u32) {
    let (du, dw) = (u / nu as f32, w / nw as f32);
    let (lu, lw) = (du.length(), dw.length());
    let (uu, ww) = (du / lu.max(1e-6), dw / lw.max(1e-6));
    for i in 0..nu {
        for j in 0..nw {
            let h = |k: u32| hash(seed.wrapping_add((i * 131 + j * 17) as u32 * 7 + k));
            if h(0) < 0.12 {
                continue;
            }
            let c = o + du * (i as f32 + 0.5) + dw * (j as f32 + 0.5);
            let t = 0.06 + 0.12 * h(1);
            m.cuboid(c + out * t, uu * (lu * 0.5 - gap), out * t, ww * (lw * 0.5 - gap));
            if h(2) < 0.2 {
                m.cuboid(c + out * (2.0 * t + 0.08), uu * (lu * 0.2), out * 0.08, ww * (lw * 0.25));
            }
        }
    }
}

impl Ctx<'_> {
    /// Every part of the graph.
    pub fn parts(&mut self) {
        let bay = self.bay;
        let g = &bay.g;
        for (pi, part) in g.parts.iter().enumerate() {
            self.chunk = pi as u32;
            let adapt = matches!(part.layer, Layer::Adapt(..));
            match part.job.clone() {
                Job::Nave => self.nave(),
                Job::Vessel { .. } => self.vessel(),
                Job::Shield { r, dish } => self.shield_(r as f32, dish as f32),
                Job::Pod { phi, off, r, d0, d1, habitat } => {
                    self.pod(pi, part.state, phi as f32, off as f32, r as f32, d0 as f32, d1 as f32, habitat)
                }
                Job::Leg { phi } => self.leg(part.state, phi as f32),
                Job::Sled => self.sled(),
                Job::Cradle { arm } => self.cradle(arm as f32),
                Job::Tunnel { .. } => self.tunnel(),
                Job::Coil { d, l } => self.coil(pi, part.state, d as f32, l as f32),
                Job::Bank { c, r, h, flywheel, plinth } => {
                    self.bank(pi, part.state, v(c), r as f32, h as f32, flywheel, plinth as f32)
                }
                Job::Feed { side, y } => self.feed(pi, part.state, side as f32, y as f32),
                Job::Stack { c, r, h } => self.stack(pi, part.state, v(c), r as f32, h as f32),
                Job::Port { d, phi, pod, loading } => self.port(d as f32, phi as f32, pod as f32, loading),
                Job::Tower { foot, top } => self.tower(v(foot), top as f32),
                Job::Arm { from, to, bow } => self.arm(part.state, v(from), v(to), v(bow)),
                Job::Balcony { th, y } => self.balcony(th, y as f32),
                Job::Terrace { .. } => self.terrace(pi),
                Job::Module { c, axis, r, len } => self.module(part.state, v(c), v(axis), r as f32, len as f32),
                Job::Ramp { .. } => self.ramp_part(pi, part.state),
                Job::Frame { z } => self.frame(part.state, z as f32),
                Job::Debris { c, r } => self.debris(v(c), r as f32),
                Job::Opening { .. } => self.opening(pi),
                Job::Bridge { from, to, sag } => {
                    // the route's bridge is drawn from its walk; the bore's passage here
                    if part.serves == Some(bay.tunnel) {
                        self.bore_walk(v(from), v(to), sag as f32);
                    }
                }
                Job::Deck { .. } | Job::Foundry => {}
                Job::Scaffold { s, reach, .. } => self.scaffold_posts(pi, s, reach as f32),
                Job::Shack { c, sx, sz, h, yaw } => self.shack(pi, v(c), sx as f32, sz as f32, h as f32, yaw as f32),
            }
            let _ = adapt;
        }
    }

    // --------------------------------------------------------------------------------------------- the room

    fn nave(&mut self) {
        let nave = self.bay.nave;
        let Job::Tunnel { mouth, dir, r: br } = self.bay.g.parts[self.bay.tunnel].job else { unreachable!() };
        let (mouth, dir, br) = (v(mouth), v(dir), br as f32);
        let th_m = nave.theta(sim::math::V3::new(mouth.x as f64, 0.0, mouth.z as f64));
        let n_in = v(nave.inward(th_m));
        let along_wall = n_in.cross(Vec3::Y);
        let wall_at_mouth = Vec3::new(mouth.x, 0.0, mouth.z);
        let half_w = br + 12.0;
        let unwrap = |th: f64| th_m + ((th - th_m + 180.0).rem_euclid(360.0) - 180.0);
        let p64 = |p: Vec3| sim::math::V3::new(p.x as f64, p.y as f64, p.z as f64);
        let th_lo = unwrap(nave.theta(p64(wall_at_mouth - along_wall * half_w)));
        let th_hi = unwrap(nave.theta(p64(wall_at_mouth + along_wall * half_w)));
        let (th_lo, th_hi) = (th_lo.min(th_hi), th_lo.max(th_hi));
        let centre = v(nave.c);
        let k = 300usize;
        let main: Vec<Vec3> =
            (0..=k).map(|i| v(nave.at(th_hi + (360.0 - (th_hi - th_lo)) * i as f64 / k as f64, 1.0, 0.0))).collect();
        // the wall: a single inward skin (seen from outside it is not there, so the game's camera may stand behind
        // it), in bands that step back a little every storey or so, uneven
        let bands: Vec<f32> = {
            let mut y = BAY as f32 - 2.0;
            let mut out = vec![FLOOR as f32];
            let mut s = 7u32;
            out.push(y);
            while y < ROOF as f32 {
                s += 1;
                y += 9.0 + 16.0 * hash(s * 17);
                out.push(y.min(ROOF as f32));
            }
            out
        };
        let wall_pts = |path: &[Vec3], y: f32, inset: f32| -> Vec<Vec3> {
            path.iter().map(|p| *p + flat(centre - *p) * inset + Vec3::Y * y).collect::<Vec<_>>()
        };
        let mut ledges = Vec::new();
        {
            let m = self.t(Surf::Wall);
            for (bi, w) in bands.windows(2).enumerate() {
                let inset = if bi % 3 == 1 { 0.6 } else { 0.0 };
                let a = wall_pts(&main, w[0], inset);
                let b = wall_pts(&main, w[1], inset);
                for i in 0..a.len() - 1 {
                    // centuries of grime: runs down from the ledges in uneven widths, darker low down, and soot
                    // where the lamps and the machines stood
                    let run = hash(i as u32 / 2 + 50) * 0.5 + hash(i as u32 / 7 + 90) * 0.5;
                    let low = if bi < 2 { 0.75 } else { 1.0 };
                    let soot = if hash(i as u32 / 5 + bi as u32 * 977) < 0.12 { 0.6 } else { 1.0 };
                    m.tone = (0.6 + 0.6 * run) * low * soot;
                    m.quad(a[i], a[i + 1], b[i + 1], b[i]);
                }
                m.tone = 1.0;
                // the step between bands: a thin ledge, dark with what has settled on it (lit from above, a clean
                // ledge reads as a bright line running the length of the hall)
                // (at tone 0.4, facing up, it caught the light from above and drew bright lines across the hall;
                // now near black, a dark line under each band. It stays Wall, one-sided like the skin: the game's
                // camera may stand behind the wall, where a two-sided ledge drew a black curve across the view)
                let s = wall_pts(&main, w[1], 0.0);
                let s2 = wall_pts(&main, w[1], 1.1);
                ledges.push((s, s2));
            }
        }
        {
            let m = self.t(Surf::Wall);
            m.tone = 0.12;
            for (s, s2) in &ledges {
                for i in 0..s.len() - 1 {
                    m.quad(s[i], s[i + 1], s2[i + 1], s2[i]);
                }
            }
            m.tone = 1.0;
        }
        // the end wall round the bore: below and above the mouth (an ellipse where the slanted bore meets it)
        {
            let gap: Vec<Vec3> = (0..=48)
                .map(|i| v(nave.at(lerp(th_lo as f32 - 0.2, th_hi as f32 + 0.2, i as f32 / 48.0) as f64, 1.0, 0.0)))
                .collect();
            let half_h = half_w / dir.y.asin().cos();
            let hh = |q: Vec3| {
                let w = ((q - wall_at_mouth).dot(along_wall) / half_w).clamp(-1.0, 1.0);
                half_h * (1.0 - w * w).max(0.0).sqrt()
            };
            let m = self.t(Surf::Wall);
            for i in 0..gap.len() - 1 {
                let (a, b) = (gap[i], gap[i + 1]);
                let (ta, tb) = (mouth.y - hh(a), mouth.y - hh(b));
                m.quad(a.with_y(FLOOR as f32), b.with_y(FLOOR as f32), b.with_y(tb), a.with_y(ta));
                let (ua, ub) = (mouth.y + hh(a), mouth.y + hh(b));
                m.quad(a.with_y(ua), b.with_y(ub), b.with_y(ROOF as f32), a.with_y(ROOF as f32));
            }
        }
        // the roof: a dark lid, coffered between the frames
        {
            let m = self.t(Surf::Rib);
            m.tone = 0.55;
            let r = 700.0;
            let y = ROOF as f32;
            m.quad(Vec3::new(-r, y, -r), Vec3::new(r, y, -r), Vec3::new(r, y, r), Vec3::new(-r, y, r));
            m.tone = 1.0;
        }
        // the floor of the nave: big plates with seams, darker than the decks; under them a dark bed (the seams and
        // the missing plates show it, not the haze below). Centuries down here: plates gone or heaved up, grime in
        // broad patches, and junk lying about, so the floor breaks up before it meets the haze
        {
            let y = BAY as f32;
            let s = 7.5;
            let (ra, rb) = (nave.ra as f32 + 10.0, nave.rb as f32 + 10.0);
            let (ax, ay) = (v(nave.ax), v(nave.ay));
            let bed = self.t(Surf::Dark);
            bed.tone = 0.3;
            let lo = Vec3::Y * (y - 0.45);
            bed.quad(centre + lo - ax * ra - ay * rb, centre + lo - ax * ra + ay * rb, centre + lo + ax * ra + ay * rb, centre + lo + ax * ra - ay * rb);
            bed.tone = 1.0;
            let (na, nb) = ((ra / s) as i32, (rb / s) as i32);
            let mut junk = Vec::new();
            let mut holes = Vec::new();
            let m = self.t(Surf::Floor);
            for i in -na..na {
                for j in -nb..nb {
                    let c = centre + ax * ((i as f32 + 0.5) * s) + ay * ((j as f32 + 0.5) * s);
                    if nave.k(p64(c)) > 1.0 {
                        continue;
                    }
                    let hh = |q: i32| hash((i * 977 + j * 31 + 5000 + q * 7919) as u32);
                    // gone: 12 in a hundred, more of them in clusters
                    let cluster = hash(((i.div_euclid(3)) * 131 + j.div_euclid(3) * 17 + 333) as u32);
                    if hh(1) < 0.06 + 0.2 * (cluster - 0.7).max(0.0) / 0.3 {
                        holes.push(c);
                        continue;
                    }
                    let patch = 0.55 + 0.45 * hash(((i.div_euclid(4)) * 59 + j.div_euclid(4) * 23 + 77) as u32);
                    m.tone = (0.75 + 0.15 * hh(0)) * (0.6 + 0.6 * patch);
                    let (hx, hz) = (ax * (s * 0.5 - 0.06), ay * (s * 0.5 - 0.06));
                    if hh(2) < 0.05 {
                        // heaved: one edge up on what is under it
                        let tilt = Vec3::Y * (0.6 + 0.9 * hh(3));
                        m.cuboid(c + Vec3::Y * (y + 0.2) + tilt * 0.5, hx + tilt * 0.5, Vec3::Y * 0.15, hz);
                    } else {
                        m.cuboid(c + Vec3::Y * (y - 0.15), hx, Vec3::Y * 0.15, hz);
                    }
                    if hh(4) < 0.035 {
                        junk.push((c, i * 31 + j));
                    }
                }
            }
            m.tone = 1.0;
            // under the gaps: the joists the plates sat on
            let m = self.t(Surf::Rib);
            for c in &holes {
                for e in [-1.0f32, 1.0] {
                    m.cuboid(*c + Vec3::Y * (y - 0.35) + ax * (e * s * 0.5), ax * 0.25, Vec3::Y * 0.12, ay * (s * 0.5));
                }
            }
            // junk: fallen plates, crates, a length of girder, a cable coil; robot sized
            let m = self.t(Surf::Rib);
            for (c, k) in junk {
                let hk = |q: u32| hash(k as u32 * 7 + q + 12000);
                let yaw = hk(0) * PI;
                let (sn, cs) = yaw.sin_cos();
                let (dx, dz) = (Vec3::new(cs, 0.0, sn), Vec3::new(-sn, 0.0, cs));
                for p in 0..(2 + (hk(1) * 4.0) as u32) {
                    let o = dx * ((hk(p + 2) - 0.5) * 5.0) + dz * ((hk(p + 9) - 0.5) * 5.0);
                    let (sx, sy, sz) = (0.5 + 2.0 * hk(p + 15), 0.2 + 0.8 * hk(p + 22), 0.4 + 1.4 * hk(p + 29));
                    let lean = Vec3::Y * ((hk(p + 36) - 0.5) * sx * 0.5);
                    m.cuboid(c + o + Vec3::Y * (y + sy), dx * sx + lean, Vec3::Y * sy, dz * sz);
                }
                if hk(40) < 0.3 {
                    m.beam(c + Vec3::Y * (y + 0.6) - dx * 7.0, c + Vec3::Y * (y + 1.8) + dx * 7.0, Vec3::Y, 0.6, 1.4);
                }
            }
        }
        // conduits and service boxes along the walls at robot height above the floor
        let m = self.t(Surf::Matte);
        m.tone = 2.0;
        for (i, w) in main.windows(2).enumerate() {
            if i % 2 == 1 {
                continue;
            }
            let inw = flat(centre - w[0]);
            for (k, y) in [(0u32, BAY as f32 + 2.2), (1, BAY as f32 + 3.4)] {
                m.beam(w[0] + inw * (0.5 + 0.3 * k as f32) + Vec3::Y * y, w[1] + inw * (0.5 + 0.3 * k as f32) + Vec3::Y * y, inw, 0.22, 0.22);
            }
            if hash(i as u32 * 7 + 3) < 0.35 {
                let c = w[0] + inw * 0.9 + Vec3::Y * (BAY as f32 + 1.2);
                m.cuboid(c, flat(w[1] - w[0]) * 0.9, Vec3::Y * 1.2, inw * 0.5);
            }
        }
        // cables hung along the walls by whoever came after, sagging between their hooks; some cut, hanging free
        let mut r = sim::places::bay::Dice(self.bay.seed ^ 0xCAB1E);
        let k = main.len();
        let m = self.t(Surf::Matte);
        m.tone = 1.0;
        for _ in 0..22 {
            let i0 = r.int(0, k as u32 - 20) as usize;
            let i1 = i0 + r.int(3, 16) as usize;
            let y0 = r.range(BAY + 40.0, ROOF - 60.0) as f32;
            let y1 = y0 + r.range(-25.0, 25.0) as f32;
            let at = |i: usize, y: f32| main[i] + flat(centre - main[i]) * 1.5 + Vec3::Y * y;
            let (a, b) = (at(i0, y0), at(i1, y1));
            let sag = r.range(6.0, 30.0) as f32;
            let cut = r.range(0.0, 1.0) < 0.3;
            let pts: Vec<Vec3> = (0..=20)
                .map(|q| {
                    let t = q as f32 / 20.0;
                    if cut {
                        // only its first hook holds: it hangs straight down from it, a little curled
                        a + Vec3::Y * (-t * (sag * 2.5)) + flat(centre - a) * (t * t * 3.0)
                    } else {
                        a.lerp(b, t) - Vec3::Y * (sag * 4.0 * t * (1.0 - t))
                    }
                })
                .collect();
            let wd = r.range(0.35, 0.6) as f32;
            for p in pts.windows(2) {
                m.beam(p[0], p[1], Vec3::Y.cross(p[1] - p[0]).normalize_or(Vec3::X), wd, wd);
            }
            // its hooks
            for q in [a, b].iter().take(if cut { 1 } else { 2 }) {
                m.cuboid(*q, Vec3::X * 0.5, Vec3::Y * 0.5, Vec3::Z * 0.5);
            }
        }
    }

    // --------------------------------------------------------------------------------------------- the vehicle

    fn vessel(&mut self) {
        let f = self.f;
        let top = f.len - f.back(0.0) + 1.0;
        let (base, a) = (f.axis(0.0), f.a);
        let sp: Vec<f32> = (0..=8).map(|i| f.spine(i as f32 / 8.0 * top)).collect();
        let m = self.t(Surf::Vessel);
        m.plate = (a, 3.2);
        let v0 = m.verts();
        m.spindle(base, a, top, 8, 32, |s| sp[(s * 8.0).round() as usize]);
        // ring frames along the spine, every few metres, and a belt of service blocks
        let mut d = 6.0;
        let mut k = 0u32;
        while d < top - 4.0 {
            let r = f.spine(d);
            m.annulus(f.axis(d), f.axis(d + 0.9), r + 0.6, r - 0.5, 32);
            greeble(m, f.axis(d + 1.2), a, 3.0, r, 6, 900 + k);
            d += 5.0 + 4.0 * hash(k * 3 + 77);
            k += 1;
        }
        m.plate = (Vec3::Y, 2.4);
        // soot swept back from the shield in streaks, dust settled on what faces up; both dull the satin
        let (u, w) = (f.u, f.w);
        m.weather(v0, |p, n| {
            let q = ((p - base).dot(a) / top).clamp(0.0, 1.0);
            let r = p - base - a * (q * top);
            let ang = r.dot(w).atan2(r.dot(u));
            let streak = hash(((ang + PI) / TAU * 31.0) as u32 + 7) * hash(((ang + PI) / TAU * 9.0) as u32 + 70);
            let soot = smooth(0.35, 1.0, q) * (0.35 + 0.65 * streak);
            let dust = smooth(0.4, 0.9, n.y) * 0.6;
            (1.0 - 0.5 * soot + 0.25 * dust, 0.55 * soot + 0.5 * dust)
        });
    }

    fn shield_(&mut self, rs: f32, dish: f32) {
        let f = self.f;
        let n = 160usize;
        let c = f.shield();
        let (fa, seed) = (f.a, self.bay.seed);
        let round: Vec<Vec3> = (0..n).map(|j| f.round(TAU * j as f32 / n as f32)).collect();
        let back = |q: f32| f.back(q * rs);
        // the profile: the scorched face (a dish), the shoulder, a shallow cone at the back
        let face_q: Vec<f32> = (0..=18).map(|i| (i as f32 / 18.0).powf(0.8) * 0.94).collect();
        let mut prof: Vec<(f32, f32)> = face_q.iter().map(|&q| (q, dish * (1.0 - q * q))).collect();
        let face = prof.len();
        prof.extend([(0.97, dish * 0.05), (0.995, dish * 0.01), (1.0, -1.0), (1.0, -5.5), (0.985, -8.0), (0.96, -9.0)]);
        prof.extend([0.9f32, 0.78, 0.62, 0.45, 0.3, 0.15, 0.0].iter().map(|&q| (q, -back(q))));
        // bites out of the rim, ragged: where it was struck, or stripped for metal
        let mut r = sim::places::bay::Dice(seed ^ 0xA11CE);
        let bites: Vec<(f32, f32, f32)> = (0..r.int(2, 3))
            .map(|_| (r.range(0.0, std::f64::consts::TAU) as f32, r.range(0.22, 0.45) as f32, r.range(0.11, 0.22) as f32))
            .collect();
        let edge = |j: usize| {
            let phi = TAU * j as f32 / n as f32;
            let mut e = 1.0f32;
            for &(b0, w, dp) in &bites {
                let x = ((phi - b0 + PI).rem_euclid(TAU) - PI) / w;
                if x.abs() < 1.0 {
                    e = e.min(1.0 - dp * (1.0 - x * x).sqrt() * (0.65 + 0.35 * hash(j as u32 * 7 + seed)));
                }
            }
            e * rs
        };
        let rings: Vec<Vec<Vec3>> = prof
            .iter()
            .map(|&(q, z)| (0..n).map(|j| c + fa * z + round[j] * (q * rs).min(edge(j))).collect())
            .collect();
        // plates off the face: whole sectors of tiles gone, the ribs and the inner skin behind showing
        let holes: Vec<(usize, usize, usize)> = (0..r.int(3, 5))
            .map(|_| (r.int(4, 12) as usize, r.int(0, n as u32 - 1) as usize, r.int(8, 18) as usize))
            .collect();
        let hole = |l: usize, j: usize| holes.iter().any(|&(l0, j0, w)| l >= l0 && l < l0 + 3 && (j + n - j0) % n < w);
        // the face's point at ring parameter q (0 middle .. 1 rim), sector j, standing out by `up` along the axis
        let fp = |q: f32, j: usize, up: f32| c + fa * (dish * (1.0 - q * q) + up) + round[j % n] * (q * rs);
        // the face: smooth, scorched (darker towards the middle, streaked outward), its plating in rings
        {
            let mut face_rings = rings[..face].to_vec();
            face_rings.push(rings[face].clone());
            let m = self.t(Surf::Scorch);
            let v0 = m.verts();
            m.plate = (fa, 1.4);
            for l in 0..face {
                for j in 0..n {
                    if hole(l, j) {
                        continue;
                    }
                    let k = (j + 1) % n;
                    let q = (face_q.get(l).copied().unwrap_or(0.95)).min(1.0);
                    // charred black in the middle, the rim ablated to a paler grey, and radial heat streaks: narrow
                    // sectors burnt lighter or darker, strongest half way out where the flow tore along the face
                    let streak = hash(j as u32 / 2 + 4000 + seed) - 0.5;
                    let wide = hash(j as u32 / 9 + 4100 + seed) - 0.5;
                    let mid = (q * (1.0 - q) * 4.0).max(0.0);
                    m.tone = (0.4 + 1.7 * q.powf(2.2) + (0.9 * streak + 0.5 * wide) * mid).max(0.25);
                    m.quad(face_rings[l][j], face_rings[l][k], face_rings[l + 1][k], face_rings[l + 1][j]);
                }
            }
            // courses of tiles: raised rings, stepped, and radial seams every few sectors, so the face reads as plates
            // a robot could stand on, not a smooth dish
            m.tone = 1.1;
            for (ci, l) in [3usize, 6, 8, 10, 12, 14, 16].into_iter().enumerate() {
                let q = face_q[l];
                let (qa, qb) = (q - 0.45 / rs, q + 0.45 / rs);
                let up = 0.22 + 0.1 * (ci % 2) as f32;
                for j in 0..n {
                    if hole(l, j) || hole(l.saturating_sub(1), j) {
                        continue;
                    }
                    let k = j + 1;
                    m.quad(fp(qa, j, up), fp(qa, k, up), fp(qb, k, up), fp(qb, j, up));
                    m.quad(fp(qb, j, up), fp(qb, k, up), fp(qb, k, 0.0), fp(qb, j, 0.0));
                    m.quad(fp(qa, j, 0.0), fp(qa, k, 0.0), fp(qa, k, up), fp(qa, j, up));
                }
            }
            for j in (0..n).step_by(8) {
                let jj = j + (hash(j as u32 + seed * 7) * 3.0) as usize;
                let tan = round[(jj + n / 4) % n];
                for l in 1..face - 1 {
                    if hole(l, jj) {
                        continue;
                    }
                    let (a, b) = (fp(face_q[l], jj, 0.12), fp(face_q[l + 1], jj, 0.12));
                    m.beam(a, b, tan, 0.35, 0.14);
                }
            }
            m.tone = 1.0;
            m.plate = (Vec3::Y, 2.4);
            // the charred middle is dull, the ablated rim keeps a little sheen
            m.weather(v0, |p, _| {
                let q = ((p - c).reject_from(fa).length() / rs).clamp(0.0, 1.0);
                (1.0, 0.75 * (1.0 - q) + 0.15)
            });
        }
        // the shoulder and the back: satin, sooted from the rim back
        {
            let m = self.t(Surf::Vessel);
            let v0 = m.verts();
            let back_rings = &rings[face..];
            m.loft(back_rings, true, false);
            m.cap(&rings[rings.len() - 1]);
            m.weather(v0, |p, _| {
                let z = (p - c).dot(fa);
                let soot = smooth(-14.0, 0.0, z);
                (1.0 - 0.45 * soot, 0.6 * soot)
            });
        }
        // in the holes: the inner skin set back, and the radial ribs across it, boxy, with clips
        {
            let inner = |q: f32, j: usize| c + fa * (dish * (1.0 - q * q) - 2.6) + round[j % n] * (q * rs);
            for &(l0, j0, w) in &holes {
                let (q0, q1) = (face_q[l0.min(face - 1)], face_q[(l0 + 3).min(face - 1)]);
                let m = self.t(Surf::Dark);
                for jj in 0..w {
                    let j = j0 + jj;
                    let (a, b) = (inner(q0, j), inner(q0, j + 1));
                    let (cc, d) = (inner(q1, j + 1), inner(q1, j));
                    m.quad(a, b, cc, d);
                }
                // the hole's edge: stepped plate ends
                for jj in 0..=w {
                    for &(q, s) in &[(q0, 1.0f32), (q1, -1.0)] {
                        let p = c + fa * (dish * (1.0 - q * q) - 0.6) + round[(j0 + jj) % n] * (q * rs + s * 0.8);
                        let tan = round[(j0 + jj + n / 4) % n];
                        m.cuboid(p, tan * 1.1, fa * 0.6, round[(j0 + jj) % n] * 0.8);
                    }
                }
                let m = self.t(Surf::Rib);
                for jj in [0, w / 3, (2 * w) / 3, w] {
                    let phi = TAU * ((j0 + jj) % n) as f32 / n as f32;
                    let (a0, a1) = (inner(q0 - 0.03, j0 + jj) + fa * 1.2, inner(q1 + 0.03, j0 + jj) + fa * 1.2);
                    m.beam(a0, a1, f.round(phi + PI / 2.0), 0.7, 1.2);
                    studs(m, a0 + fa * 1.2, a1 + fa * 1.2, fa, 2.2, 0.5, (j0 + jj) as u32 * 11);
                }
            }
        }
        // the rim: a solid band (a thin polished one read as a stray line of light), and robot-scale blocks along
        // the shoulder (clamps of the ablative tiles)
        {
            let m = self.t(Surf::Vessel);
            let rim: Vec<Vec3> = (0..=n).map(|j| c + fa * (-1.0) + round[j % n] * (edge(j % n) + 0.15)).collect();
            for w2 in rim.windows(2) {
                m.beam(w2[0], w2[1], fa, 1.0, 0.7);
            }
            // clamps at an uneven pitch, some gone, a few doubled
            let m = self.t(Surf::Vessel);
            let mut j = 0usize;
            while j < n {
                let h = |i: u32| hash(j as u32 * 5 + 300 + i);
                if h(0) > 0.15 {
                    let rr = edge(j);
                    let p = c + fa * (-2.6 - 2.0 * h(1)) + round[j] * (rr + 0.3);
                    let tan = round[(j + n / 4) % n];
                    m.cuboid(p, tan * (0.5 + 1.6 * h(2)), round[j] * (0.25 + 0.3 * h(3)), fa * (0.8 + 2.2 * h(4)));
                    if h(5) < 0.25 {
                        m.cuboid(p + round[j] * 0.5, tan * 0.4, round[j] * 0.25, fa * 0.6);
                    }
                }
                j += 1 + (h(6) * 4.0) as usize;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn pod(&mut self, pi: usize, state: State, phi: f32, off: f32, pr: f32, d0: f32, d1: f32, habitat: bool) {
        let f = self.f;
        let l = d1 - d0;
        let rad = f.round(phi);
        let (fa, fu, fw) = (f.a, f.u, f.w);
        if state == State::Gone {
            // taken: only its mounting brackets on the spine are left, and the cut cables
            let mut br = Vec::new();
            for d in [d0 + l * 0.2, d1 - l * 0.2] {
                let sp = f.spine(d);
                let reach = (off - sp).max(4.0);
                br.push((f.axis(d) + rad * (sp + reach * 0.5), reach, f.round(phi + PI / 2.0)));
            }
            let m = self.t(Surf::Dark);
            for (c, reach, tan) in br {
                m.cuboid(c, rad * (reach * 0.5 + 1.0), tan * 3.0, fa * 2.5);
                m.cuboid(c + rad * (reach * 0.5 + 1.4), rad * 0.4, tan * 3.8, fa * 3.1);
                studs(m, c + rad * (reach * 0.5 + 1.8) - tan * 3.0, c + rad * (reach * 0.5 + 1.8) + tan * 3.0, rad, 1.2, 0.5, pi as u32);
            }
            return;
        }
        let c0 = f.axis(d0) + rad * off;
        let (levels, n) = if habitat { (64usize, 72usize) } else { (24, 32) };
        let prof = |s: f32| sim::places::bay::pod_profile(s as f64) as f32;
        let rings: Vec<Vec<Vec3>> = (0..=levels)
            .map(|i| {
                let s = i as f32 / levels as f32;
                circle(c0 + fa * (s * l), fu, fw, pr * prof(s).max(0.02), n)
            })
            .collect();
        // the cut opening (adaptation): a box through the hull round the doorway
        let door = sim::places::bay::route::door(self.bay).filter(|d| {
            matches!(self.bay.g.parts[d.part].job, Job::Opening { pod, .. } if pod == pi)
        });
        let cut = door.map(|d| {
            let out = v(d.out);
            let side = Vec3::Y.cross(out).normalize();
            (v(d.sill), out, side, d.half as f32 + 0.4, d.high as f32)
        });
        // torched through by hand: the edge is ragged, each plate cut a little further or shorter
        let in_cut = |p: Vec3, rag: f32| {
            cut.is_some_and(|(sill, out, side, half, high)| {
                let q = p - sill;
                q.dot(side).abs() < half + 1.4 * rag && q.y > -0.2 - 0.6 * rag && q.y < high + 1.6 * rag && q.dot(out).abs() < 9.0
            })
        };
        // plates missing on the habitat (decay), on its far side from the door
        let mut rr = sim::places::bay::Dice(self.bay.seed ^ 0xBEEF ^ pi as u32);
        let gone = if habitat { Some((rr.int(8, 30) as usize, rr.int(0, n as u32 - 1) as usize)) } else { None };
        let missing = |i: usize, j: usize| gone.is_some_and(|(l0, j0)| i >= l0 && i < l0 + 7 && (j + n - j0) % n < 6);
        let mut beads = Vec::new();
        {
            let quad = |i: usize, j: usize| {
                let k = (j + 1) % n;
                [rings[i][j], rings[i][k], rings[i + 1][k], rings[i + 1][j]]
            };
            let cutq: Vec<Vec<bool>> = (0..levels)
                .map(|i| {
                    (0..n)
                        .map(|j| {
                            let q = quad(i, j);
                            in_cut((q[0] + q[1] + q[2] + q[3]) * 0.25, hash((i * 131 + j) as u32 + 7700))
                        })
                        .collect()
                })
                .collect();
            let m = self.t(Surf::Vessel);
            m.plate = (fa, 2.0);
            let v0 = m.verts();
            for i in 0..levels {
                for j in 0..n {
                    let q = quad(i, j);
                    if cutq[i][j] || missing(i, j) {
                        continue;
                    }
                    m.tone = 0.9 + 0.2 * hash((i * 7 + j / 4) as u32 + pi as u32 * 1000);
                    m.quad(q[0], q[1], q[2], q[3]);
                    // a weld bead along each edge that meets the cut
                    let (jl, jr) = ((j + n - 1) % n, (j + 1) % n);
                    for (cut_there, a, b) in [
                        (i > 0 && cutq[i - 1][j], q[0], q[1]),
                        (i + 1 < levels && cutq[i + 1][j], q[3], q[2]),
                        (cutq[i][jl], q[0], q[3]),
                        (cutq[i][jr], q[1], q[2]),
                    ] {
                        if cut_there {
                            beads.push((a, b));
                        }
                    }
                }
            }
            m.tone = 1.0;
            m.plate = (Vec3::Y, 2.4);
            // collars at both shoulders, and seams of blocks round it
            for s in [0.12f32, 0.88] {
                let cc = c0 + fa * (s * l);
                let rr = pr * prof(s);
                m.annulus(cc - fa * 0.7, cc + fa * 0.7, rr + 0.5, rr - 0.4, n);
                // clamps on the collar, as many as were left, wherever they were left
                let k = 3 + (hash(pi as u32 * 13 + (s * 100.0) as u32) * 9.0) as usize;
                greeble(m, cc - fa * 1.0, fa, 2.0, rr + 0.5, k, pi as u32 * 7 + (s * 100.0) as u32);
            }
            for k in 0..(l / 9.0) as usize {
                let s = 0.2 + 0.6 * (k as f32 + 0.5) / (l / 9.0).floor().max(1.0);
                greeble(m, c0 + fa * (s * l), fa, 2.0, pr * prof(s), 7, pi as u32 * 100 + k as u32);
            }
            // run-off down its sides from the top, dust on top, soot towards the shield end
            m.weather(v0, |p, n| {
                let q = ((p - c0).dot(fa) / l).clamp(0.0, 1.0);
                let r = (p - c0).reject_from(fa);
                let ang = r.dot(fw).atan2(r.dot(fu));
                let runs = hash(((ang + PI) / TAU * 27.0) as u32 + pi as u32) * smooth(-0.2, 0.6, -n.y + 0.4);
                let dust = smooth(0.5, 0.9, n.y) * 0.5;
                let soot = smooth(0.6, 1.0, q) * 0.5;
                (1.0 - 0.3 * runs - 0.35 * soot + 0.2 * dust, 0.35 * runs + 0.5 * soot + 0.45 * dust)
            });
        }
        if !beads.is_empty() {
            let m = self.t(Surf::Adapt);
            m.tone = 0.7;
            for (k, (a, b)) in beads.into_iter().enumerate() {
                let d = b - a;
                let out = (a - c0).reject_from(fa).normalize_or(Vec3::Y);
                let h = hash(k as u32 + 8800);
                m.cuboid(a.lerp(b, 0.5) + out * 0.1, d * 0.5, out * (0.12 + 0.1 * h), d.cross(out).normalize_or(Vec3::X) * (0.14 + 0.1 * h));
            }
            m.tone = 1.0;
        }
        if habitat {
            // inside: the hull's inner skin, darker, so the opening shows an interior
            let m = self.t(Surf::Dark);
            m.tone = 0.6;
            let inner: Vec<Vec<Vec3>> = rings
                .iter()
                .enumerate()
                .map(|(i, ring)| {
                    let cc = c0 + fa * (i as f32 / levels as f32 * l);
                    ring.iter().map(|p| cc + (*p - cc) * 0.97).collect()
                })
                .collect();
            for i in 0..levels {
                for j in 0..n {
                    let k = (j + 1) % n;
                    m.quad(inner[i][j], inner[i + 1][j], inner[i + 1][k], inner[i][k]);
                }
            }
            // ribs inside, every few metres
            for i in (2..levels - 1).step_by(4) {
                let cc = c0 + fa * (i as f32 / levels as f32 * l);
                let r = pr * prof(i as f32 / levels as f32);
                m.annulus(cc - fa * 0.4, cc + fa * 0.4, r * 0.97, r * 0.97 - 1.0, n);
            }
            m.tone = 1.0;
            // where plates are gone: the frame showing through
            if let Some((l0, j0)) = gone {
                let m = self.t(Surf::Rib);
                for i in l0..=l0 + 7 {
                    let cc = c0 + fa * (i.min(levels) as f32 / levels as f32 * l);
                    let r = pr * prof(i.min(levels) as f32 / levels as f32);
                    let pts: Vec<Vec3> = (0..=6).map(|j| cc + f.round(TAU * ((j0 + j) % n) as f32 / n as f32) * (r - 0.3)).collect();
                    for w in pts.windows(2) {
                        m.beam(w[0], w[1], fa, 0.35, 0.35);
                    }
                }
            }
        }
        if let Some((sill, out, side, half, high)) = cut {
            // the cut's frame: boxy beams bolted round it, the robots' own (rough, mid grey), a hood over it
            let m = self.t(Surf::Adapt);
            let up = Vec3::Y;
            let o = sill + out * 0.4;
            let corners = [o - side * half, o + side * half, o + side * half + up * high, o - side * half + up * high];
            for k in 0..4 {
                m.beam(corners[k], corners[(k + 1) % 4], out, 0.45, 0.45);
            }
            for c in corners {
                m.cuboid(c + out * 0.3, side * 0.7, up * 0.7, out * 0.5);
            }
            m.cuboid(o + up * (high + 0.9), side * (half + 1.2), up * 0.35, out * 1.8);
            studs(m, corners[3] + out * 0.6, corners[2] + out * 0.6, out, 0.9, 0.35, 77);
            for e in [-1.0f32, 1.0] {
                let c = o + side * (e * (half + 0.8));
                studs(m, c, c + up * high, out, 0.8, 0.3, 91 + e as u32);
            }
            // a warm work lamp over the door
            let lamp = o + up * (high + 0.4) + out * 1.6;
            let m = self.t(Surf::Lamp);
            m.cuboid(lamp, side * 0.6, up * 0.08, out * 0.25);
            self.lamps.push((lamp - Vec3::Y * 0.5, [1.0, 0.86, 0.68], 3200.0, 40.0));
        }
    }

    fn leg(&mut self, state: State, phi: f32) {
        let f = self.f;
        let rad = f.round(phi);
        let tan = f.round(phi + PI / 2.0);
        let rs = f.rs;
        let fa = f.a;
        let len = f.len;
        let hinge = f.axis(len - f.back(rs * 0.74)) + rad * (rs * 0.74);
        let d_foot = len * 0.24;
        let mut foot = f.axis(d_foot) + rad * (f.env(d_foot, phi) + 5.0);
        if let State::Swung(ang) = state {
            foot = hinge + Quat::from_axis_angle(rad.cross(fa).normalize(), ang as f32) * (foot - hinge);
        }
        let knee = hinge.lerp(foot, 0.45) + rad * 6.0;
        let socket = f.axis(d_foot) + rad * f.env(d_foot, phi);
        let m = self.t(Surf::Vessel);
        m.cuboid(hinge - fa * 3.0, rad * 5.0, tan * 5.0, fa * 3.0);
        m.cuboid(hinge - fa * 3.0 + rad * 5.4, rad * 0.4, tan * 3.6, fa * 2.2);
        m.beam(hinge, knee, tan, 2.6, 2.0);
        m.beam(knee, foot, tan, 2.2, 1.8);
        m.spindle(knee - tan * 3.0, tan, 6.0, 1, 12, |_| 2.6);
        // a piston along the upper strut
        m.beam(hinge + rad * 2.5, knee.lerp(hinge, 0.2) + rad * 2.5, tan, 0.7, 0.7);
        m.cuboid(foot, rad * 1.6, tan * 7.0, fa * 6.0);
        greeble(m, hinge.lerp(knee, 0.5), (knee - hinge).normalize(), 6.0, 2.0, 5, (phi * 1000.0) as u32);
        if state != State::Working {
            // its stowage, empty: the latch blocks it hung from
            let m = self.t(Surf::Dark);
            m.cuboid(socket, rad * 1.5, tan * 3.0, fa * 2.0);
            m.cuboid(socket + rad * 1.6, rad * 0.3, tan * 3.6, fa * 0.6);
        }
    }

    fn sled(&mut self) {
        let f = self.f;
        let sr = f.spine(0.0);
        let fa = f.a;
        let mut r = sim::places::bay::Dice(self.bay.seed ^ 0x51ED);
        let lugs: Vec<f32> = {
            let n = r.int(3, 4);
            let a0 = r.range(0.0, std::f64::consts::TAU) as f32;
            (0..n).map(|k| a0 + TAU * k as f32 / n as f32 + r.range(-0.3, 0.3) as f32).collect()
        };
        let m = self.t(Surf::Vessel);
        m.annulus(f.axis(-3.0), f.axis(4.0), sr * 1.5, sr * 0.4, 40);
        m.annulus(f.axis(-4.0), f.axis(-3.0), sr * 1.3, sr * 0.6, 40);
        m.spindle(f.axis(-15.0), fa, 13.0, 2, 20, |s| lerp(4.0, 6.5, s));
        for phi in lugs {
            let rad = f.round(phi);
            let tan = f.round(phi + PI / 2.0);
            m.cuboid(f.axis(-7.0) + rad * (sr * 1.15), rad * 3.5, tan * 2.5, fa * 5.0);
            m.cuboid(f.axis(-7.0) + rad * (sr * 1.15 + 3.8), rad * 0.4, tan * 1.6, fa * 3.6);
        }
        greeble(m, f.axis(-2.0), fa, 5.0, sr * 1.5, 14, 4242);
    }

    fn port(&mut self, d: f32, phi: f32, pod: f32, loading: bool) {
        let f = self.f;
        let rad = f.round(phi);
        let tan = f.round(phi + PI / 2.0);
        let e = f.env(d, phi);
        let fa = f.a;
        let m = self.t(Surf::Vessel);
        let c = f.axis(d) + rad * (e + pod * 0.5 - 2.0);
        m.cuboid(c, rad * (pod * 0.5 + 2.0), tan * 6.5, fa * 8.0);
        m.cuboid(c + rad * (pod * 0.5 + 2.2), rad * 0.3, tan * 5.0, fa * 6.6);
        panels(m, c + rad * (pod * 0.5 + 2.5) - tan * 5.0 - fa * 6.6, tan * 10.0, fa * 13.2, rad, 3, 4, 0.12, (d * 10.0) as u32);
        let hp = f.axis(d) + rad * (e + pod + 0.6);
        let (hw, hh) = (tan * 4.0, fa * 6.0);
        // the hatch's frame light: the loading one still lit, the others mostly dead, one or two glowing faintly
        let h = hash((d * 10.0) as u32 + (phi * 100.0) as u32 + 4400);
        if loading || h < 0.3 {
            let m = self.t(if loading { Surf::Glow } else { Surf::Ember });
            m.tone = if loading { 0.6 } else { 0.3 };
            m.glow_line(&[hp - hw - hh, hp + hw - hh, hp + hw + hh, hp - hw + hh, hp - hw - hh], 1.1);
            m.tone = 1.0;
        }
    }

    fn cradle(&mut self, arm: f32) {
        let f = self.f;
        let Job::Vessel { pivot, h, .. } = self.bay.g.parts[self.bay.vessel].job else { unreachable!() };
        let (pivot, h) = (v(pivot), v(h));
        let collar_c = f.axis(STERN as f32);
        let cr = f.spine(STERN as f32);
        let (fa, q) = (f.a, f.u);
        let bay = BAY as f32;
        let m = self.t(Surf::Dark);
        m.annulus(collar_c - fa * 7.0, collar_c + fa * 7.0, cr + 7.0, cr - 2.0, 40);
        greeble(m, collar_c - fa * 6.0, fa, 12.0, cr + 7.0, 22, 515);
        for side in [1.0f32, -1.0] {
            let at = pivot + q * (arm * side);
            let m = self.t(Surf::Dark);
            m.beam(at, collar_c + q * ((cr + 6.0) * side), fa, 6.0, 5.0);
            m.annulus(at - q * (14.0 * side), at + q * (8.0 * side), 10.0, 0.5, 32);
            m.annulus(at - q * (15.0 * side), at - q * (14.0 * side), 11.5, 4.0, 32);
            let foot = Vec3::new(at.x, bay, at.z) + q * (6.0 * side);
            let ht = at.y - bay - 8.0;
            // the piers: stepped, tapering, with plates and blocks at robot scale near the floor
            let p = self.t(Surf::Pale);
            p.block(foot, h, 18.0, 9.0, ht * 0.45);
            p.block(foot + Vec3::Y * (ht * 0.45), h, 13.0, 7.0, ht * 0.55);
            p.block(foot + Vec3::Y * (ht * 0.45 - 1.5), h, 20.0, 10.0, 1.5);
            for e in [-1.0f32, 1.0] {
                let face = foot + q * (e * 9.0);
                panels(p, face - h * 16.0 + Vec3::Y * 1.0, h * 32.0, Vec3::Y * 14.0, q * e, 8, 4, 0.1, (side * 10.0 + e) as u32 + 60);
            }
        }
        let m = self.t(Surf::Dark);
        m.spindle(pivot + q * (arm + 8.0), q, 16.0, 6, 32, |s| 22.0 - 6.0 * (2.0 * s - 1.0).powi(2));
        m.spindle(pivot - q * (arm + 8.0), -q, 16.0, 6, 32, |s| 22.0 - 6.0 * (2.0 * s - 1.0).powi(2));
        let yoke = spline(
            &[
                pivot + q * arm,
                pivot + q * (arm - 6.0) - Vec3::Y * 28.0 - h * 8.0,
                pivot - Vec3::Y * 40.0 - h * 14.0,
                pivot - q * (arm - 6.0) - Vec3::Y * 28.0 - h * 8.0,
                pivot - q * arm,
            ],
            12,
        );
        m.sweep(&yoke, true, false, |_| vec![v2(9.0, 8.0), v2(-9.0, 8.0), v2(-11.0, -12.0), v2(11.0, -12.0)]);
        let brace_foot = Vec3::new(pivot.x, bay, pivot.z) - h * 70.0;
        m.beam(brace_foot, pivot - Vec3::Y * 40.0 - h * 14.0, q, 7.0, 6.0);
        let p = self.t(Surf::Pale);
        p.block(brace_foot, h, 12.0, 14.0, 10.0);
        p.block(brace_foot + Vec3::Y * 10.0, h, 10.0, 12.0, 1.0);
    }

    // --------------------------------------------------------------------------------------------- the launcher

    fn tunnel(&mut self) {
        let nave = self.bay.nave;
        let Job::Tunnel { mouth, dir, r: br } = self.bay.g.parts[self.bay.tunnel].job else { unreachable!() };
        let (mouth, dir, br) = (v(mouth), v(dir), br as f32);
        let p64 = |p: Vec3| sim::math::V3::new(p.x as f64, p.y as f64, p.z as f64);
        let th_m = nave.theta(p64(mouth));
        let n_in = v(nave.inward(th_m));
        let along_wall = n_in.cross(Vec3::Y);
        let wall_at_mouth = Vec3::new(mouth.x, 0.0, mouth.z);
        let collar = |lat: f32, up: f32| wall_at_mouth + n_in * 3.0 + along_wall * lat + Vec3::Y * (mouth.y + up);
        // the liner: from where each of its lines meets the wall, out of the ship; ringed by the coils' bays
        let hp = flat(dir);
        let (cu, cw) = basis(dir);
        let lines: Vec<(Vec3, f32)> = circle(mouth, cu, cw, br + 4.0, 96)
            .into_iter()
            .map(|q| (q, nave.hit(p64(q), p64(hp)) as f32 / hp.dot(dir)))
            .collect();
        let reach = 420.0;
        let rings: Vec<Vec<Vec3>> =
            (0..=24).map(|i| lines.iter().map(|&(q, t0)| q + dir * lerp(t0, reach, i as f32 / 24.0)).collect()).collect();
        let m = self.t(Surf::Wall);
        m.tone = 0.7;
        m.plate = (dir, 4.0);
        m.loft(&rings, true, true);
        m.tone = 1.0;
        m.plate = (Vec3::Y, 2.4);
        // rails along the liner's floor (the sled ran on them)
        let m = self.t(Surf::Matte);
        for e in [-0.18f32, 0.18] {
            let a = mouth + (cu * e.sin() - cw * e.cos()) * (br + 3.0);
            m.beam(a, a + dir * reach, cu, 0.8, 0.5);
        }
        // the collar set flush in the end wall: a deep frame, a darker stepped inner ring, bolted blocks round it
        let c0 = collar(0.0, 0.0);
        let m = self.t(Surf::Pale);
        m.annulus(c0 - n_in * 16.0, c0 + n_in * 2.0, br + 38.0, br + 4.0, 128);
        m.annulus(c0 + n_in * 2.0, c0 + n_in * 3.5, br + 30.0, br + 8.0, 128);
        let seed = self.bay.seed;
        let m = self.t(Surf::Dark);
        m.annulus(c0 - n_in * 6.0, c0 + n_in * 6.0, br + 14.0, br + 4.0, 128);
        m.annulus(c0 + n_in * 6.0, c0 + n_in * 7.0, br + 9.0, br + 4.0, 128);
        for k in 0..72 {
            let a = TAU * (k as f32 + 0.5 * hash(k + seed)) / 72.0;
            let rad = along_wall * a.cos() + Vec3::Y * a.sin();
            let rr = br + 18.0 + 14.0 * hash(k * 3 + seed);
            m.cuboid(c0 + n_in * 4.5 + rad * rr, rad * (1.0 + 2.0 * hash(k * 5)), rad.cross(n_in) * (1.0 + 2.0 * hash(k * 7)), n_in * 1.5);
            if hash(k * 11 + 1) < 0.5 {
                m.cuboid(c0 + n_in * 6.5 + rad * rr, rad * 0.6, rad.cross(n_in) * 0.6, n_in * 0.6);
            }
        }
        // the lintel and buttresses: piers flanking the mouth, stepped, where the launch loads go
        let bay = BAY as f32;
        let mut r = sim::places::bay::Dice(seed ^ 0xB077);
        let mut lat = br + 46.0;
        for k in 0..r.int(3, 5) {
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let at = wall_at_mouth + along_wall * (lat * side);
            if nave.k(p64(at)) > 1.02 || nave.k(p64(at + n_in * 20.0)) > 0.99 {
                continue;
            }
            let foot = Vec3::new(at.x, bay, at.z) + n_in * 2.0;
            let ht = (mouth.y - bay + r.range(120.0, 320.0) as f32).min(ROOF as f32 - bay);
            let dp = r.range(10.0, 18.0) as f32;
            let wd = r.range(7.0, 12.0) as f32;
            let p = self.t(Surf::Pale);
            p.block(foot + n_in * (dp * 0.5), n_in, dp * 0.5 + 0.5, wd, ht);
            p.block(foot + n_in * (dp + 5.0), n_in, 5.0, r.range(6.0, 9.0) as f32, ht * r.range(0.3, 0.6) as f32);
            // steps up the face, every storey
            let mut y = 12.0;
            while y < ht - 6.0 {
                p.cuboid(foot + n_in * (dp + 0.4) + Vec3::Y * y, n_in * 0.4, Vec3::Y * 0.5, n_in.cross(Vec3::Y) * (wd + 0.4));
                y += 10.0 + 8.0 * hash(y as u32 + k);
            }
            if k % 2 == 1 {
                lat += r.range(28.0, 50.0) as f32;
            }
        }
        let top = collar(0.0, br + 40.0);
        let p = self.t(Surf::Pale);
        p.cuboid(top + n_in * 6.0, along_wall * (br + 30.0), Vec3::Y * 9.0, n_in * 7.0);
        p.cuboid(top + n_in * 13.4, along_wall * (br + 24.0), Vec3::Y * 2.0, n_in * 0.6);
        // deep in the bore, past the coils: two thin slivers of SOLUS's red on the liner, and a faint red lamp
        for (k, (t, ang)) in [(330.0f32, 0.6f32), (372.0, 2.3)].into_iter().enumerate() {
            let rad = cu * ang.cos() + cw * ang.sin();
            let a = mouth + dir * t + rad * (br + 3.4);
            let m = self.t(Surf::Red);
            m.tone = 0.8 - 0.3 * k as f32;
            m.cuboid(a, dir * 3.5, rad * 0.12, rad.cross(dir) * 0.25);
            m.tone = 1.0;
            if k == 0 {
                self.lamps.push((a - rad * 2.0, [1.0, 0.08, 0.05], 30_000.0, 40.0));
            }
        }
        // the mouth's light: a bright band at the collar's inner lip
        let mut lp = circle(c0 + n_in * 7.2, along_wall, Vec3::Y, br + 9.4, 128);
        lp.push(lp[0]);
        // a band, metres wide: from the balcony, 600 m off, a thin line of light would shrink below a pixel and shimmer
        self.t(Surf::Glow).glow_line(&lp, 2.6);
    }

    fn coil(&mut self, pi: usize, state: State, d: f32, l: f32) {
        let bay = self.bay;
        let Job::Tunnel { mouth, dir, r: br } = bay.g.parts[bay.tunnel].job else { unreachable!() };
        let (mouth, dir, br) = (v(mouth), v(dir), br as f32);
        let (cu, cw) = basis(dir);
        // the bore's floor: the liner's lowest line
        let down = (-Vec3::Y).reject_from(dir).normalize();
        let sec = 2.0 + 0.25 * l.min(10.0);
        if state == State::Fallen {
            // torn out of its bay and dropped: lying on the bore's floor a little further in, tilted against the
            // liner, a ring as thick as the standing ones, its bay empty above it
            let at = mouth + dir * (d + 18.0);
            let rr = br * 0.62;
            let floor_n = -down;
            let tilt = (floor_n * 0.93 + dir * 0.37).normalize();
            let c = at + down * (br + 3.0) + floor_n * (sec + rr * 0.37 * 0.9);
            let m = self.t(Surf::Dark);
            m.torus(c, tilt, rr, sec, 64, 12);
            // windings stripped off it, lying round
            let (tu, tw) = basis(tilt);
            for k in 0..14u32 {
                let a = TAU * (k as f32 + hash(k + 600)) / 14.0;
                let rad = tu * a.cos() + tw * a.sin();
                m.cuboid(c + rad * rr + tilt * (sec * 0.8), rad * (sec * 0.5), rad.cross(tilt) * (0.8 + 1.5 * hash(k + 601)), tilt * 0.6);
            }
            return;
        }
        // a solid ring standing round the bore: a thick torus with its windings, set into the liner
        let c = mouth + dir * (d + l * 0.5);
        let rr = br + 1.5 - sec * 0.4;
        let m = self.t(Surf::Dark);
        m.tone = 0.8;
        m.torus(c, dir, rr, sec, 96, 14);
        m.tone = 1.0;
        for k in 0..36 {
            let a = TAU * (k as f32 + 0.3 * hash(k + pi as u32 * 7)) / 36.0;
            let rad = cu * a.cos() + cw * a.sin();
            m.cuboid(c + rad * (rr - sec * 0.95), rad * 0.35, rad.cross(dir) * (1.2 + 0.8 * hash(k + 40)), dir * (sec * 0.8));
        }
        // the first three standing coils still carry a little power: a warm white band on their inner face, and a
        // lamp that lights the bore round them
        let rank = bay
            .g
            .parts
            .iter()
            .filter(|p| p.state != State::Fallen && matches!(p.job, Job::Coil { d: d2, .. } if (d2 as f32) < d))
            .count();
        if rank < 3 {
            // every third winding block on the inner face lit: chunky warm segments round the ring, not a thin line
            let m = self.t(Surf::Lamp);
            m.tone = 0.8 - 0.2 * rank as f32;
            for k in (0..36).step_by(3) {
                let a = TAU * (k as f32 + 0.3 * hash(k + pi as u32 * 7)) / 36.0;
                let rad = cu * a.cos() + cw * a.sin();
                m.cuboid(c + rad * (rr - sec * 0.95 - 0.4), rad * 0.08, rad.cross(dir) * 1.0, dir * (sec * 0.6));
            }
            m.tone = 1.0;
            self.lamps.push((c - down * (rr * 0.4), [1.0, 0.9, 0.78], 250_000.0, 160.0));
        }
        let _ = state;
    }

    #[allow(clippy::too_many_arguments)]
    fn bank(&mut self, pi: usize, state: State, c: Vec3, rr: f32, ht: f32, flywheel: bool, plinth: f32) {
        let Job::Vessel { h, .. } = self.bay.g.parts[self.bay.vessel].job else { unreachable!() };
        let h = v(h);
        let s = pi as u32 * 977;
        if plinth > 0.0 {
            let p = self.t(Surf::Pale);
            p.block(c, h, rr + 6.0, rr + 6.0, plinth);
            p.block(c + Vec3::Y * plinth, h, rr + 6.6, rr + 6.6, 0.8);
            for e in [-1.0f32, 1.0] {
                let face = c + flat(h) * (e * (rr + 6.0));
                panels(p, face - flat(h).cross(Vec3::Y) * (rr + 5.0) + Vec3::Y * 1.0, flat(h).cross(Vec3::Y) * (2.0 * rr + 10.0), Vec3::Y * (plinth - 2.0), flat(h) * e, 6, 3, 0.1, s + e as u32);
            }
        }
        let base = c + Vec3::Y * plinth;
        let lit = state == State::Working;
        let m = self.t(Surf::Dark);
        if flywheel {
            let n = (ht / 10.0).max(3.0) as usize;
            m.spindle(base, Vec3::Y, ht + 8.0, 1, 24, |_| rr * 0.28);
            for k in 0..n {
                let y0 = ht * k as f32 / n as f32;
                let ro = rr * (0.92 + 0.08 * hash(s + k as u32));
                let hgt = ht / n as f32 - 2.5;
                m.annulus(base + Vec3::Y * y0, base + Vec3::Y * (y0 + hgt), ro, rr * 0.3, 64);
                m.annulus(base + Vec3::Y * (y0 + hgt * 0.4), base + Vec3::Y * (y0 + hgt * 0.6), ro + 0.5, ro - 0.5, 64);
                // its boxes only at the foot, where the robots come to it
                if k == 0 {
                    greeble(m, base + Vec3::Y * y0, Vec3::Y, hgt.min(6.0), ro, 6, s + k as u32);
                }
            }
            if lit {
                let mid = base + Vec3::Y * (ht * 0.5 - 1.25);
                // the ring lit in arcs, the rest of it dead
                let lp = circle(mid, Vec3::X, Vec3::Z, rr + 0.8, 96);
                let a0 = (hash(s + 21) * 96.0) as usize;
                let arc: Vec<Vec3> = (0..30).map(|k| lp[(a0 + k) % 96]).collect();
                let g = self.t(Surf::Ember);
                g.tone = 0.7;
                g.glow_line(&arc, 1.4);
                g.tone = 1.0;
                self.lamps.push((mid, [0.75, 0.62, 1.0], 60_000.0, 90.0));
            }
        } else {
            // a superconducting loop standing on its cryostat block, blocks round the tube
            let axis = if hash(s) < 0.5 { h } else { h.cross(Vec3::Y) };
            let small = rr * 0.16;
            let cc = base + Vec3::Y * (rr + small + 6.0);
            m.block(base, axis, small * 2.5, rr * 0.5, 8.0);
            m.torus(cc, axis, rr, small, 96, 20);
            let (u, w) = basis(axis);
            for k in 0..18u32 {
                let a = TAU * (k as f32 + hash(s + k)) / 18.0;
                let rad = u * a.cos() + w * a.sin();
                m.cuboid(cc + rad * (rr + small * 0.9), rad * (small * 0.4), axis * (small * 1.1), rad.cross(axis) * (small * 0.6 + 1.4 * hash(s + k * 3)));
            }
            if lit {
                let lp = circle(cc, u, w, rr - small - 0.4, 96);
                let a0 = (hash(s + 23) * 96.0) as usize;
                let arc: Vec<Vec3> = (0..34).map(|k| lp[(a0 + k) % 96]).collect();
                let g = self.t(Surf::Ember);
                g.tone = 0.7;
                g.glow_line(&arc, 1.6);
                g.tone = 1.0;
                self.lamps.push((cc, [0.75, 0.62, 1.0], 80_000.0, 110.0));
            }
        }
    }

    fn feed(&mut self, pi: usize, state: State, side: f32, y: f32) {
        let bay = self.bay;
        let nave = bay.nave;
        let p64 = |p: Vec3| sim::math::V3::new(p.x as f64, p.y as f64, p.z as f64);
        let Job::Bank { c, r: rr, h: ht, flywheel, plinth } = bay.g.parts[bay.g.parts[pi].serves.unwrap()].job else {
            unreachable!()
        };
        let Job::Vessel { h, .. } = bay.g.parts[bay.vessel].job else { unreachable!() };
        let Job::Tunnel { mouth, r: br, .. } = bay.g.parts[bay.tunnel].job else { unreachable!() };
        let (c, h, mouth, br) = (v(c), v(h), v(mouth), br as f32);
        let top = c + Vec3::Y * (plinth as f32 + if flywheel { ht as f32 } else { rr as f32 * 2.3 + 8.0 });
        let out = v(nave.ay) * side;
        let wall = nave.hit(p64(top), p64(out)) as f32 - 7.0;
        let at_wall = top + out * wall;
        let run = nave.hit(p64(at_wall), p64(h)) as f32 - 30.0;
        let th_m = nave.theta(p64(mouth));
        let n_in = v(nave.inward(th_m));
        let along_wall = n_in.cross(Vec3::Y);
        let collar = Vec3::new(mouth.x, 0.0, mouth.z) + n_in * 3.0 + Vec3::Y * mouth.y;
        let lat = (collar - at_wall).dot(along_wall).signum();
        let mut r = sim::places::bay::Dice(bay.seed ^ (pi as u32 * 31));
        let to = collar - along_wall * (lat * (br + 26.0)) + Vec3::Y * (r.range(-0.5, 0.5) as f32 * br);
        let ctrl = [
            top,
            top + Vec3::Y * 12.0 + out * 4.0,
            Vec3::new(at_wall.x, y, at_wall.z) - out * 2.0,
            Vec3::new(at_wall.x, y, at_wall.z) + h * (run * 0.5),
            Vec3::new(at_wall.x, lerp(y, to.y, 0.5), at_wall.z) + h * (run - 10.0),
            to,
        ];
        let path = spline(&ctrl, 24);
        let sec = |_| vec![v2(-2.0, 2.5), v2(2.0, 2.5), v2(2.0, -2.5), v2(-2.0, -2.5)];
        let m = self.t(Surf::Dark);
        let segs: Vec<Vec<Vec3>> = if state == State::Broken {
            // cut: both ends hang
            let k = (path.len() as f32 * r.range(0.45, 0.6) as f32) as usize;
            let droop = |pts: &[Vec3], tail: bool| -> Vec<Vec3> {
                let n = pts.len();
                pts.iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let s = if tail { i as f32 / n as f32 } else { 1.0 - i as f32 / n as f32 };
                        *p - Vec3::Y * (40.0 * (1.0 - s).powi(3))
                    })
                    .collect()
            };
            vec![droop(&path[..k], true), droop(&path[k + 3..], false)]
        } else {
            vec![path.clone()]
        };
        for s in &segs {
            m.sweep(s, true, false, sec);
            // clamps every few metres along it
            for w in s.windows(2).step_by(3) {
                let t = (w[1] - w[0]).normalize_or(Vec3::X);
                let side = any_across(t);
                m.cuboid(w[0], t * 0.5, side * 2.6, t.cross(side) * 3.0);
            }
        }
        if state == State::Broken {
            // the cut ends: raw, a few strands spilling out
            for s in &segs {
                let e = if s[0].distance(top) < 1.0 { s[s.len() - 1] } else { s[0] };
                let mm = self.t(Surf::Matte);
                for k in 0..5 {
                    let o = Vec3::new(hash(k + 1) - 0.5, -1.0 - 2.0 * hash(k + 7), hash(k + 13) - 0.5) * 2.0;
                    mm.beam(e, e + o * 2.0, Vec3::X, 0.12, 0.12);
                }
            }
        }
        // brackets to the wall along the run
        let m = self.t(Surf::Pale);
        for k in 1..8 {
            let q = Vec3::new(at_wall.x, y, at_wall.z) + h * (run * k as f32 / 8.0);
            m.cuboid(q + out * 4.0 - Vec3::Y * 3.5, out * 5.0, Vec3::Y * 0.8, h * 1.2);
            m.beam(q + out * 8.5 - Vec3::Y * 3.5, q + out * 8.8 - Vec3::Y * 9.0, h, 0.6, 0.6);
        }
    }

    fn stack(&mut self, pi: usize, state: State, c: Vec3, rr: f32, ht: f32) {
        let g = &self.bay.g;
        let nave = self.bay.nave;
        let s = pi as u32 * 131;
        let (base, axis, l) = if state == State::Toppled {
            // fallen against its nearest neighbour, or down along the floor
            let other = g
                .parts
                .iter()
                .enumerate()
                .filter_map(|(j, q)| match q.job {
                    Job::Stack { c: c2, r: r2, h: h2 } if j != pi => Some((v(c2), r2 as f32, h2 as f32)),
                    _ => None,
                })
                .min_by(|a, b| a.0.distance(c).partial_cmp(&b.0.distance(c)).unwrap());
            let tip = match other {
                Some((c2, r2, h2)) if c2.distance(c) < ht * 0.9 => {
                    let towards = flat(c2 - c);
                    let dist = Vec2::new(c2.x - c.x, c2.z - c.z).length() - r2 - rr;
                    let y = (ht * ht - dist * dist).max(1.0).sqrt().min(h2 * 0.95);
                    c + towards * dist + Vec3::Y * y
                }
                _ => c + flat(v(nave.c) - c) * (ht * 0.97) + Vec3::Y * (rr + 2.0),
            };
            let d = tip - c;
            (c, d.normalize(), d.length())
        } else {
            (c, Vec3::Y, ht)
        };
        let m = self.t(Surf::Dark);
        m.plate = (axis, 3.0);
        // a smooth shell tapering a little to its top, with three or four deliberate bands: a big form, quiet, so
        // the robots' boxes near the walkways carry the small detail
        let v0 = m.verts();
        m.spindle(base, axis, l, 6, 40, |q| rr * (1.0 - 0.14 * q));
        m.plate = (Vec3::Y, 2.4);
        let nb = 3 + (hash(s + 5) < 0.5) as usize;
        let marks: &[f32] = if nb == 3 { &[0.22, 0.58, 0.86] } else { &[0.16, 0.41, 0.67, 0.9] };
        for (k, &q) in marks.iter().enumerate() {
            let at = base + axis * (q * l);
            let r = rr * (1.0 - 0.14 * q);
            let hgt = if k == 0 { 3.5 } else { 2.2 };
            m.annulus(at, at + axis * hgt, r + 1.6, r - 0.5, 48);
            m.annulus(at + axis * (hgt * 0.35), at + axis * (hgt * 0.65), r + 2.1, r + 1.4, 48);
        }
        m.annulus(base + axis * (l - 1.0), base + axis * (l + 1.5), rr * 0.86 + 1.2, rr * 0.4, 40);
        if state != State::Toppled {
            m.annulus(base, base + axis * 3.0, rr + 2.0, rr, 40);
        }
        // soot down from the top and grime up from the foot, streaked; the sooty parts dull
        let (u, w) = basis(axis);
        m.weather(v0, |p, _| {
            let q = ((p - base).dot(axis) / l).clamp(0.0, 1.0);
            let r = p - base - axis * (q * l);
            let a = r.dot(w).atan2(r.dot(u));
            let streak = hash(((a + PI) / TAU * 23.0) as u32 + s);
            let soot = smooth(0.55, 1.0, q) * (0.5 + 0.5 * streak);
            let grime = (1.0 - smooth(0.0, 0.18, q)) * 0.6;
            (1.0 - 0.45 * soot - 0.3 * grime, 0.6 * soot + 0.4 * grime)
        });
    }

    fn tower(&mut self, foot: Vec3, top: f32) {
        let Job::Vessel { h, .. } = self.bay.g.parts[self.bay.vessel].job else { unreachable!() };
        let along = v(h);
        let seed = foot.x.to_bits();
        let hgt = top - foot.y;
        let n = (hgt / 22.0).ceil().max(1.0) as usize;
        let a = flat(along);
        let b = a.cross(Vec3::Y);
        let m = self.t(Surf::Dark);
        for k in 0..n {
            let (y0, y1) = (hgt * k as f32 / n as f32, hgt * (k + 1) as f32 / n as f32);
            let wdt = lerp(7.0, 4.5, k as f32 / n as f32);
            // an open frame: four corner posts, braces, a deck at the joint
            for (ex, ez) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let p = foot + a * (ex * wdt) + b * (ez * wdt * 0.8);
                m.block(p + Vec3::Y * y0, a, 0.8, 0.8, y1 - y0);
            }
            for (p, q) in [(a, b * 0.8), (b * 0.8, a)] {
                for e in [-1.0f32, 1.0] {
                    let side = foot + p * (e * wdt);
                    m.beam(side - q * wdt + Vec3::Y * (y0 + 1.0), side + q * wdt + Vec3::Y * (y1 - 1.5), p, 0.25, 0.35);
                }
            }
            m.block(foot + Vec3::Y * (y1 - 1.2), a, wdt + 1.6, wdt * 0.8 + 1.6, 1.2);
            // the service core inside, boxy
            m.block(foot + Vec3::Y * y0, a, wdt * 0.45, wdt * 0.4, y1 - y0 - 1.2);
            for j in 0..if k == 0 { 3u32 } else { 0 } {
                let q = |i: u32| hash(seed.wrapping_add(k as u32 * 17 + j * 5 + i));
                let face = if q(0) < 0.5 { a } else { b } * if q(1) < 0.5 { 1.0 } else { -1.0 };
                let off = if face.dot(a).abs() > 0.5 { wdt } else { wdt * 0.8 };
                let c = foot + Vec3::Y * lerp(y0 + 3.0, y1 - 4.0, q(2)) + face * (off + 0.7) + face.cross(Vec3::Y) * ((q(3) - 0.5) * wdt);
                m.cuboid(c, face * 0.7, Vec3::Y * (1.0 + 2.0 * q(4)), face.cross(Vec3::Y) * (0.8 + 1.5 * q(0)));
            }
        }
        // a lamp on top, faint violet; on one, a pinpoint of SOLUS's red
        let m = self.t(if hash(seed) < 0.35 { Surf::Red } else { Surf::Ember });
        m.cuboid(foot + Vec3::Y * (hgt + 0.6), a * 0.5, Vec3::Y * 0.3, b * 0.5);
    }

    fn arm(&mut self, state: State, from: Vec3, to: Vec3, bow: Vec3) {
        let swing = |p: Vec3, ang: f32| {
            let d = p - from;
            let (s, c) = ang.sin_cos();
            from + Vec3::new(d.x * c - d.z * s, d.y, d.x * s + d.z * c)
        };
        let arm = |m: &mut M, ctrl: &[Vec3]| {
            let path = spline(ctrl, 16);
            // a box girder that tapers to its head
            m.sweep(&path, true, false, |s| {
                let w = lerp(3.5, 2.2, s);
                let hh = lerp(3.0, 1.8, s);
                vec![v2(-w, hh), v2(w, hh), v2(w * 0.8, -hh), v2(-w * 0.8, -hh)]
            });
            for (i, w) in path.windows(2).enumerate().step_by(2) {
                let t = (w[1] - w[0]).normalize_or(Vec3::X);
                let s = i as f32 / path.len() as f32;
                let side = Vec3::Y.cross(t).normalize_or(Vec3::X);
                m.cuboid(w[0] + Vec3::Y * (lerp(3.0, 1.8, s) + 0.3), t * 0.6, Vec3::Y * 0.3, side * lerp(3.0, 1.8, s));
            }
            // the head that met the port
            let (e, t) = (path[path.len() - 1], (path[path.len() - 1] - path[path.len() - 2]).normalize_or(Vec3::X));
            m.cuboid(e + t * 1.5, t * 1.5, Vec3::Y * 2.6, Vec3::Y.cross(t).normalize_or(Vec3::X) * 3.0);
        };
        let m = self.t(Surf::Dark);
        match state {
            State::Docked | State::Working => arm(m, &[from, bow, to]),
            State::Swung(a) => arm(m, &[from, swing(bow, a as f32), swing(to, a as f32)]),
            State::Collapsed => {
                let (kb, kt) = (swing(bow, 0.5), swing(to, 0.5));
                let knuckle = from.lerp(kb, 0.8);
                arm(m, &[from, from.lerp(knuckle, 0.5), knuckle]);
                let reach = kt.distance(knuckle) * 0.8;
                let out = flat(kt - knuckle);
                let hang = knuckle + out * (reach * 0.3) - Vec3::Y * (reach * 0.95).min(knuckle.y - BAY as f32 - 2.0);
                arm(m, &[knuckle + out * 1.5 - Vec3::Y * 1.5, knuckle.lerp(hang, 0.5) + out * 6.0, hang]);
            }
            _ => {}
        }
    }

    // --------------------------------------------------------------------------------------------- the people's places

    fn balcony(&mut self, th: f64, y: f32) {
        let nave = self.bay.nave;
        let hw = nave.span(th, 34.0);
        let gw = |s: f32| sim::places::bay::route::balcony_w(s as f64) as f32;
        let at = |s: f32, d: f32, up: f32| v(nave.inset(th + (s as f64 * 2.0 - 1.0) * hw, d as f64, (y + up) as f64));
        let inw = |s: f32| v(nave.inward(th + (s as f64 * 2.0 - 1.0) * hw));
        // the canopy: ribs cantilevered from the wall, tapering to their tips, plated between them; some bays plated
        // only half way out, some open (the plates long gone), so it reads as structure, not a lid
        let (s0, s1) = (0.1f32, 0.9f32);
        let k = 36usize;
        let ss: Vec<f32> = (0..=k).map(|i| lerp(s0, s1, i as f32 / k as f32)).collect();
        let reach = |s: f32| sim::places::bay::lobe(((s - s0) / (s1 - s0)) as f64, 2.5, 10.0, 0.42, 4.0) as f32;
        let top = 23.0;
        let m = self.t(Surf::Pale);
        m.tone = 0.6;
        for i in 0..k {
            let (sa, sb) = (ss[i], ss[i + 1]);
            // the gaps come in runs of a few bays, not singly
            let h = hash((i as u32 + 1) / 3 * 13 + 901);
            let out = if h < 0.2 { 0.0 } else if h < 0.4 { 0.5 } else { 1.0 };
            if out == 0.0 {
                continue;
            }
            let (ra, rb) = (reach(sa) * out, reach(sb) * out);
            // thinner towards the tip: the plate steps down in two
            let (ma, mb) = (ra * 0.55, rb * 0.55);
            m.slab([at(sa, -1.0, top), at(sb, -1.0, top), at(sb, mb, top), at(sa, ma, top)], 0.45);
            m.slab([at(sa, ma, top - 0.12), at(sb, mb, top - 0.12), at(sb, rb, top - 0.12), at(sa, ra, top - 0.12)], 0.22);
        }
        m.tone = 1.0;
        // a rib under each edge of every plated bay (so no plate floats), as far out as the plates on either side
        let plated = |i: usize| -> f32 {
            if i >= k {
                return 0.0;
            }
            let h = hash((i as u32 + 1) / 3 * 13 + 901);
            if h < 0.2 { 0.0 } else if h < 0.4 { 0.5 } else { 1.0 }
        };
        let m = self.t(Surf::Dark);
        for (i, &s) in ss.iter().enumerate().take(k + 1) {
            let (here, before) = (plated(i), if i > 0 { plated(i - 1) } else { 0.0 });
            let out = here.max(before);
            // at the ends of each plated run, and every third station along it
            if out == 0.0 || (here == before && i % 3 != 0) {
                continue;
            }
            let r = reach(s) * out;
            let side = inw(s).cross(Vec3::Y);
            let deep = 0.5 + 0.3 * hash(i as u32 + 930);
            m.beam(at(s, -1.0, top - 0.45 - deep), at(s, r * 0.5, top - 0.45 - deep * 0.6), side, 0.2, deep);
            m.beam(at(s, r * 0.5, top - 0.45 - 0.25), at(s, r - 0.1, top - 0.45 - 0.1), side, 0.16, 0.25);
        }
        // the canopy's struts: two only, near the balcony's ends and not alike (out of the game camera's view of the
        // vehicle), tapering up, each with a saddle the robots hung a cable over
        for (s, lean, base_r) in [(0.13f32, 5.0f32, 0.75f32), (0.86, 2.5, 0.6)] {
            let wl = (gw(s) - 1.5).min(reach(s) + 2.0).max(2.0);
            let foot = at(s, wl, 0.0);
            let head = at(s, (wl * 0.3 + lean * 0.3).min(reach(s) * 0.7), top - 0.5);
            let d = head - foot;
            let m = self.t(Surf::Pale);
            m.tone = 0.7;
            m.spindle(foot, d.normalize(), d.length(), 4, 10, |q| lerp(base_r, base_r * 0.4, q));
            m.cuboid(foot + Vec3::Y * 0.25, Vec3::X * 0.9, Vec3::Y * 0.25, Vec3::Z * 0.9);
            m.tone = 1.0;
            // the saddle, two thirds up, and the cable over it: down to the deck on one side, to the wall on the other
            let sad = foot + d * 0.66;
            let a = self.t(Surf::Adapt);
            a.cuboid(sad, inw(s) * 0.35, Vec3::Y * 0.22, inw(s).cross(Vec3::Y) * 0.35);
            let m = self.t(Surf::Matte);
            let to_wall = at(s, -0.2, sad.y - y - 1.5);
            let to_deck = foot + inw(s) * 1.4 + Vec3::Y * 0.1;
            for (p0, p1, sag) in [(sad + Vec3::Y * 0.3, to_wall, 1.2f32), (sad + Vec3::Y * 0.3, to_deck, 0.6)] {
                let pts: Vec<Vec3> = (0..=12)
                    .map(|q| {
                        let t = q as f32 / 12.0;
                        p0.lerp(p1, t) - Vec3::Y * (sag * 4.0 * t * (1.0 - t))
                    })
                    .collect();
                for w in pts.windows(2) {
                    m.beam(w[0], w[1], Vec3::Y.cross(w[1] - w[0]).normalize_or(Vec3::X), 0.07, 0.07);
                }
            }
        }
        // the control desks along the lip: three sizes, in uneven groups, two turned to face each other across a
        // gap, a few still lit
        let desks: [(f32, f32, f32); 8] = [
            (0.13, 1.8, 0.0),
            (0.19, 0.9, 0.0),
            (0.33, 1.3, 0.35),
            (0.385, 1.3, 0.0),
            (0.43, 0.9, 0.0),
            (0.6, 1.8, 0.0),
            (0.72, 1.3, -0.4),
            (0.775, 0.9, 0.0),
        ];
        for (kk, (s, size, turn)) in desks.into_iter().enumerate() {
            let w = gw(s);
            let c = at(s, w - 3.2, 0.0);
            let n_in = inw(s);
            let (sn, cs) = turn.sin_cos();
            let along0 = n_in.cross(Vec3::Y);
            let (along, inw2) = (along0 * cs + n_in * sn, n_in * cs - along0 * sn);
            let m = self.t(Surf::Dark);
            let ht = 0.4 + 0.15 * size;
            m.cuboid(c + Vec3::Y * ht, along * size, Vec3::Y * ht, inw2 * (0.35 + 0.15 * size));
            // its sloped top, and a raised screen box on the big ones
            m.cuboid(c + Vec3::Y * (2.0 * ht + 0.06) + inw2 * 0.12, along * (size - 0.1), Vec3::Y * 0.07, inw2 * (0.3 + 0.12 * size));
            if size > 1.5 {
                m.cuboid(c + Vec3::Y * (2.0 * ht + 0.45) - inw2 * 0.25, along * 0.7, Vec3::Y * 0.35, inw2 * 0.1);
            }
            // what still lights is AHIMSA's dim green
            let lit = [true, false, true, false, false, true, false, true][kk];
            if lit {
                let g = self.t(Surf::Green);
                g.tone = if kk == 5 { 0.7 } else if kk == 2 { 0.18 } else { 0.32 };
                g.cuboid(c + Vec3::Y * (2.0 * ht + 0.14) + inw2 * 0.08, along * (size * 0.35), Vec3::Y * 0.02, inw2 * 0.16);
                g.tone = 1.0;
            }
        }
        // a lamp under the canopy
        let mid = at(0.5, 6.0, 21.0);
        self.lamps.push((mid, [0.9, 0.9, 1.0], 9000.0, 60.0));
        // the robots' additions: a cable run along the back wall and down to their lamp, a work lamp on a bracket,
        // a plate patched over a hole in the deck
        let m = self.t(Surf::Matte);
        let run: Vec<Vec3> = (0..=24).map(|i| at(lerp(0.2, 0.62, i as f32 / 24.0), 0.6, 3.2 - 0.35 * ((i % 4) as f32 * 0.5).sin())).collect();
        for p in run.windows(2) {
            m.beam(p[0], p[1], Vec3::Y, 0.09, 0.09);
        }
        for p in run.iter().step_by(3) {
            m.cuboid(*p + inw(0.4) * -0.05, Vec3::X * 0.15, Vec3::Y * 0.2, Vec3::Z * 0.15);
        }
        let s_l = 0.62;
        let foot = at(s_l, 0.6, 3.2);
        let post_top = at(s_l, 0.6, 5.6);
        let arm_end = at(s_l, 3.4, 5.4);
        m.beam(foot, post_top, Vec3::Y.cross(inw(s_l)), 0.14, 0.14);
        m.beam(post_top, arm_end, Vec3::Y, 0.11, 0.11);
        m.cuboid(foot, inw(s_l) * 0.2, Vec3::Y * 0.5, inw(s_l).cross(Vec3::Y) * 0.35);
        let l = self.t(Surf::Lamp);
        l.cuboid(arm_end - Vec3::Y * 0.2, Vec3::X * 0.28, Vec3::Y * 0.12, Vec3::Z * 0.28);
        self.lamps.push((arm_end - Vec3::Y * 0.6, [1.0, 0.78, 0.52], 2600.0, 24.0));
        let m = self.t(Surf::Adapt);
        m.tone = 0.85;
        let pc = at(0.47, gw(0.47) * 0.45, 0.02);
        let (pa, pb) = (inw(0.47).cross(Vec3::Y) * 1.7, inw(0.47) * 1.3);
        m.cuboid(pc + Vec3::Y * 0.05, pa, Vec3::Y * 0.05, pb);
        for e in [-1.0f32, 1.0] {
            for f in [-1.0f32, 1.0] {
                m.cuboid(pc + Vec3::Y * 0.12 + pa * (e * 0.85) + pb * (f * 0.8), Vec3::X * 0.06, Vec3::Y * 0.03, Vec3::Z * 0.06);
            }
        }
        m.tone = 1.0;
        // centuries: junk swept against the back wall in two piles, a cable sagging from the canopy's ribs, and two
        // lamps on brackets long dead (one hanging by its wire)
        let m = self.t(Surf::Rib);
        for (s, n) in [(0.27f32, 9u32), (0.74, 6)] {
            for q in 0..n {
                let h = |i: u32| hash(q * 17 + i + (s * 1000.0) as u32);
                let c = at(s + (h(0) - 0.5) * 0.05, 1.2 + 2.2 * h(1), 0.0);
                let yaw = h(2) * PI;
                let (sn, cs) = yaw.sin_cos();
                let (sx, sy, sz) = (0.25 + 0.6 * h(3), 0.1 + 0.35 * h(4), 0.2 + 0.5 * h(5));
                m.cuboid(c + Vec3::Y * (sy + 0.3 * h(6)), Vec3::new(cs, 0.2 * (h(7) - 0.5), sn) * sx, Vec3::Y * sy, Vec3::new(-sn, 0.0, cs) * sz);
            }
        }
        let m = self.t(Surf::Matte);
        // (near the balcony's end, out of the game camera's look down the nave)
        let (c0, c1) = (at(0.16, 2.5, top - 1.3), at(0.24, 4.0, top - 1.2));
        let pts: Vec<Vec3> = (0..=16).map(|q| {
            let t = q as f32 / 16.0;
            c0.lerp(c1, t) - Vec3::Y * (3.5 * 4.0 * t * (1.0 - t))
        }).collect();
        for w in pts.windows(2) {
            m.beam(w[0], w[1], Vec3::Y.cross(w[1] - w[0]).normalize_or(Vec3::X), 0.08, 0.08);
        }
        for (k, s) in [0.31f32, 0.79].into_iter().enumerate() {
            let foot = at(s, 0.5, 3.0);
            let head = at(s, 2.6, 4.4);
            let m = self.t(Surf::Adapt);
            m.beam(foot, head, Vec3::Y, 0.1, 0.1);
            let d = self.t(Surf::Dark);
            if k == 0 {
                d.cuboid(head - Vec3::Y * 0.2, Vec3::X * 0.26, Vec3::Y * 0.12, Vec3::Z * 0.26);
            } else {
                // fallen off its bracket, hanging by the wire
                let m = self.t(Surf::Matte);
                m.beam(head, head - Vec3::Y * 1.6 + inw(s) * 0.2, Vec3::X, 0.03, 0.03);
                let d = self.t(Surf::Dark);
                d.cuboid(head - Vec3::Y * 1.85 + inw(s) * 0.2, Vec3::new(0.2, 0.1, 0.1), Vec3::new(-0.06, 0.12, 0.0), Vec3::Z * 0.22);
            }
        }
    }

    fn terrace(&mut self, pi: usize) {
        // the floor is the walk's; a staged cargo cradle or two, and lamps on posts along the wall
        let bay = self.bay;
        let Job::Terrace { th0, th1, y, depth } = bay.g.parts[pi].job else { unreachable!() };
        let y = y as f32;
        let nave = bay.nave;
        let n = ((th1 - th0).abs() / 4.0).ceil().max(2.0) as usize;
        for k in 0..=n {
            let th = lerp(th0 as f32, th1 as f32, k as f32 / n as f32) as f64;
            let at = v(nave.inset(th, 0.8, y as f64));
            let inw = v(nave.inward(th));
            let m = self.t(Surf::Dark);
            // a wall plinth with service boxes at robot height
            m.cuboid(at + Vec3::Y * 0.6, inw.cross(Vec3::Y) * 1.6, Vec3::Y * 0.6, inw * 0.5);
            if hash(pi as u32 * 31 + k as u32) < 0.5 {
                m.cuboid(at + Vec3::Y * 1.9 + inw * 0.1, inw.cross(Vec3::Y) * 0.6, Vec3::Y * 0.7, inw * 0.35);
            }
        }
        let _ = depth;
    }

    fn module(&mut self, state: State, c: Vec3, axis: Vec3, mr: f32, ml: f32) {
        let nave = self.bay.nave;
        let (c, axis) = match state {
            State::Gone => return,
            State::Toppled => {
                let out = -flat(c - v(nave.c));
                (c + out * mr * 1.4 - Vec3::Y * mr * 0.3, (axis * 0.75 + out * 0.4 - Vec3::Y * 0.5).normalize())
            }
            _ => (c, axis),
        };
        let m = self.t(Surf::Vessel);
        m.spindle(c - axis * (ml * 0.5), axis, ml, 16, 24, |s| mr * (PI * s).sin().max(0.0).powf(0.3));
        greeble(m, c - axis * (ml * 0.4), axis, ml * 0.8, mr * 0.95, 12, c.x.to_bits());
        // the cradle it lies in
        let p = self.t(Surf::Pale);
        for e in [-0.3f32, 0.3] {
            let q = c + axis * (ml * e) - Vec3::Y * mr;
            p.cuboid(q + Vec3::Y * 0.6, axis * 1.0, Vec3::Y * 0.6, axis.cross(Vec3::Y).normalize_or(Vec3::X) * (mr * 0.8));
        }
    }

    fn ramp_part(&mut self, pi: usize, state: State) {
        if state != State::Collapsed {
            return;
        }
        // the freight ramp that came down: a stub hanging off the upper terrace, the rest lying on the lower one
        let bay = self.bay;
        let Job::Ramp { from, to } = bay.g.parts[pi].job else { unreachable!() };
        let (from, to) = (v(from), v(to));
        let (hi, lo) = if from.y > to.y { (from, to) } else { (to, from) };
        let d = flat(lo - hi);
        let side = Vec3::Y.cross(d);
        let m = self.t(Surf::Pale);
        let stub_end = hi + d * 14.0 - Vec3::Y * 9.0;
        m.beam(hi, stub_end, side, 2.6, 0.4);
        m.beam(hi - Vec3::Y * 0.8, stub_end - Vec3::Y * 0.8, side, 0.8, 0.4);
        let rest = lo + d * -10.0 + Vec3::Y * 0.6;
        m.beam(rest, rest + flat(hi - lo).cross(Vec3::Y) * 18.0 + Vec3::Y * 2.5, Vec3::Y, 2.6, 0.4);
    }

    fn frame(&mut self, state: State, z: f32) {
        // a quarter of the frames' wall ribs were stripped for their metal long ago: the rhythm along the wall breaks
        let fz = z.to_bits();
        if state != State::Broken && hash(fz.wrapping_add(7)) < 0.25 {
            return;
        }
        let nave = self.bay.nave;
        let c = v(nave.c);
        let p64 = |p: Vec3| sim::math::V3::new(p.x as f64, p.y as f64, p.z as f64);
        let p0 = Vec3::new(c.x, 0.0, z);
        let (xa, xb) = (
            nave.hit(p64(p0), sim::math::V3::new(1.0, 0.0, 0.0)) as f32 - 4.0,
            nave.hit(p64(p0), sim::math::V3::new(-1.0, 0.0, 0.0)) as f32 - 4.0,
        );
        let bay = BAY as f32;
        let roof = ROOF as f32;
        let bot = bay + 160.0 * hash(z.to_bits());
        let spring = roof - 110.0;
        let mut pts = vec![Vec3::new(p0.x - xb, bot, z), Vec3::new(p0.x - xb, spring, z)];
        for i in 1..24 {
            let s = i as f32 / 24.0;
            pts.push(Vec3::new(lerp(p0.x - xb, p0.x + xa, s), spring + 100.0 * (PI * s).sin().powf(0.6), z));
        }
        pts.push(Vec3::new(p0.x + xa, spring, z));
        pts.push(Vec3::new(p0.x + xa, bot + 60.0 * hash(z.to_bits() + 1), z));
        let n = pts.len();
        let m = self.t(Surf::Rib);
        for (i, w) in pts.windows(2).enumerate() {
            let s = i as f32 / (n - 1) as f32;
            if state == State::Broken && (0.3..0.7).contains(&s) {
                continue;
            }
            let mid = (w[0] + w[1]) * 0.5;
            let inw = flat(c - mid);
            let inw = if (w[1] - w[0]).normalize().y.abs() > 0.7 { inw } else { -Vec3::Y };
            // each frame its own section: deeper or shallower, wider or narrower
            let (fw, fd) = (3.0 + 2.0 * hash(fz.wrapping_add(11)), 5.0 + 4.0 * hash(fz.wrapping_add(13)));
            m.beam(w[0], w[1], Vec3::Z, fw, 1.0);
            m.beam(w[0] + inw * fd, w[1] + inw * fd, Vec3::Z, fw * 0.6, 1.0);
            // the web between the flanges: plated in stretches, open with uneven struts in others, some plates gone
            let l = w[0].distance(w[1]);
            let hs = |q: u32| hash(fz.wrapping_add(i as u32 * 37 + q));
            if hs(0) < 0.35 {
                m.beam(w[0] + inw * (fd * 0.5), w[1] + inw * (fd * 0.5), Vec3::Z, 0.35, fd * 0.45);
            } else {
                let mut t = 0.1 * hs(1);
                let mut j = 0u32;
                while t < 1.0 {
                    let q = w[0].lerp(w[1], t) + inw * (fd * 0.5);
                    let half = (w[1] - w[0]) * (0.6 / l.max(1.0));
                    m.beam(q - half, q + half, Vec3::Z, 0.5, fd * 0.45);
                    t += (3.0 + 9.0 * hs(j + 2)) / l.max(1.0);
                    j += 1;
                }
            }
        }
        if state == State::Broken {
            // the broken ends: ragged, hanging
            for s in [0.3f32, 0.7] {
                let i = (s * (n - 1) as f32) as usize;
                let e = pts[i.min(n - 1)];
                m.beam(e, e - Vec3::Y * 14.0 + Vec3::X * (s - 0.5) * 10.0, Vec3::Z, 1.5, 0.8);
            }
        }
    }

    fn debris(&mut self, c: Vec3, dr: f32) {
        // lands on whatever is under it: a terrace or the floor
        let bay = self.bay;
        let p = sim::math::V3::new(c.x as f64, 400.0, c.z as f64);
        let mut y = BAY as f32;
        for w in &bay.walks {
            if let Some(top) = w.top_at(p)
                && w.kind != sim::places::bay::WalkKind::Floor
            {
                y = y.max(top as f32);
            }
        }
        let s = c.x.to_bits() ^ c.z.to_bits();
        let m = self.t(Surf::Rib);
        // a broken length of rib, lying, and plates around it
        let a = hash(s) * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.beam(Vec3::new(c.x, y + 2.0, c.z) - d * dr, Vec3::new(c.x, y + 0.8, c.z) + d * dr, Vec3::Y, 1.0, 3.5);
        for k in 0..6u32 {
            let q = Vec3::new(c.x, y, c.z) + Vec3::new(hash(s + k) - 0.5, 0.0, hash(s + k + 50) - 0.5) * (dr * 2.2);
            let yaw = hash(s + k + 99) * PI;
            let (sn, cs) = yaw.sin_cos();
            m.cuboid(q + Vec3::Y * 0.3, Vec3::new(cs, 0.15 * hash(s + k * 3), sn) * (1.0 + 2.0 * hash(s + k * 7)), Vec3::Y * 0.3, Vec3::new(-sn, 0.0, cs) * (0.8 + hash(s + k * 9)));
        }
    }

    fn opening(&mut self, _pi: usize) {}

    // --------------------------------------------------------------------------------------------- adaptations

    fn bore_walk(&mut self, from: Vec3, to: Vec3, sag: f32) {
        // the robots' way out through the bore: a stair of boxes up from the floor, then a plank walk through the
        // dead coils
        let m = self.t(Surf::Adapt);
        let mid = from.lerp(to, 0.5) - Vec3::Y * sag;
        let path = spline(&[from, from.lerp(mid, 0.5), mid, mid.lerp(to, 0.5), to], 12);
        let total = length(&path);
        let n = (total / 1.2) as usize;
        for k in 0..n {
            let (p, d) = point_at(&path, k as f32 / n as f32);
            let side = Vec3::Y.cross(flat(d)).normalize_or(Vec3::X);
            m.tone = 0.85 + 0.3 * hash(k as u32 + 3131);
            m.cuboid(p, flat(d) * 0.5, Vec3::Y * 0.12, side * 1.4);
            if k % 6 == 0 {
                let below = (p.y - BAY as f32).max(0.0);
                if below > 1.0 && below < 80.0 {
                    m.block(Vec3::new(p.x, BAY as f32, p.z) + side * 1.3, flat(d), 0.15, 0.15, below);
                    m.block(Vec3::new(p.x, BAY as f32, p.z) - side * 1.3, flat(d), 0.15, 0.15, below);
                }
                m.beam(p + side * 1.4, p + side * 1.4 + Vec3::Y * 1.1, d, 0.06, 0.06);
            }
        }
        m.tone = 1.0;
        // a few lamps strung along it
        for k in 1..5 {
            let (p, _) = point_at(&path, k as f32 / 5.0);
            self.t(Surf::Lamp).cuboid(p + Vec3::Y * 2.2, Vec3::X * 0.2, Vec3::Y * 0.2, Vec3::Z * 0.2);
        }
    }

    fn scaffold_posts(&mut self, pi: usize, s: f64, reach: f32) {
        // posts from the deck down to the terrace below or a long way down, braced (the deck is the walk's)
        let bay = self.bay;
        let t = bay.g.parts[pi].serves.unwrap();
        let Job::Terrace { y, .. } = bay.g.parts[t].job else { unreachable!() };
        let lp = v(bay.lip(t, s, 0.0));
        let out = v(sim::places::bay::recipe::scaffold_out(&bay.nave, &bay.g, t, s));
        let across = out.cross(Vec3::Y);
        let Job::Scaffold { w, .. } = bay.g.parts[pi].job else { unreachable!() };
        let w = w as f32;
        let m = self.t(Surf::Adapt);
        for i in 0..3 {
            for e in [-1.0f32, 1.0] {
                let q = lp + out * (reach * (0.3 + 0.35 * i as f32)) + across * (e * (w * 0.5 - 0.5));
                let below = (y as f32 - BAY as f32).min(40.0);
                m.block(q - Vec3::Y * below, out, 0.25, 0.25, below - 0.7);
                m.beam(q - Vec3::Y * 0.7, q - Vec3::Y * (below * 0.4) - out * 4.0, across, 0.15, 0.15);
            }
        }
    }

    fn shack(&mut self, pi: usize, c: Vec3, sx: f32, sz: f32, sh: f32, yaw: f32) {
        // a dwelling: a box of salvaged plates, a lean-to roof, a door, a lamp; each a little different
        let (sn, cs) = yaw.sin_cos();
        let x = Vec3::new(cs, 0.0, sn);
        let z = Vec3::new(-sn, 0.0, cs);
        let s = pi as u32 * 7919;
        let m = self.t(Surf::Adapt);
        m.tone = 0.8 + 0.35 * hash(s);
        m.cuboid(c + Vec3::Y * (sh * 0.5), x * (sx * 0.5), Vec3::Y * (sh * 0.5), z * (sz * 0.5));
        // the roof: a plate leaning on it, overhanging
        let tilt = 0.12 + 0.1 * hash(s + 1);
        let roof_c = c + Vec3::Y * (sh + 0.15);
        let rx = x * (sx * 0.5 + 0.5);
        let ry = Vec3::Y * 0.1 + x * 0.0;
        let rz = (z + Vec3::Y * tilt).normalize() * (sz * 0.5 + 0.6);
        m.cuboid(roof_c, rx, ry, rz);
        // patch plates on its sides, stepped
        for k in 0..4u32 {
            let h = |i: u32| hash(s + k * 11 + i);
            let face = if h(0) < 0.5 { x } else { z } * if h(1) < 0.5 { 1.0 } else { -1.0 };
            let half = if face.dot(x).abs() > 0.5 { sx * 0.5 } else { sz * 0.5 };
            let across = face.cross(Vec3::Y);
            let pc = c + face * (half + 0.06) + Vec3::Y * (sh * (0.25 + 0.5 * h(2))) + across * ((h(3) - 0.5) * half);
            m.tone = 0.7 + 0.4 * h(4);
            m.cuboid(pc, face * 0.05, Vec3::Y * (0.4 + 0.6 * h(5)), across * (0.5 + 0.8 * h(6)));
        }
        m.tone = 1.0;
        // a door (dark) and a lamp by it
        let door = c + z * (sz * 0.5 + 0.02) + Vec3::Y * 1.1 + x * ((hash(s + 9) - 0.5) * sx * 0.5);
        let d = self.t(Surf::Dark);
        d.cuboid(door, x * 0.55, Vec3::Y * 1.1, z * 0.04);
        if hash(s + 21) < 0.6 {
            let lamp = door + Vec3::Y * 1.5 + x * 0.9 + z * 0.2;
            let l = self.t(Surf::Lamp);
            l.cuboid(lamp, x * 0.12, Vec3::Y * 0.12, z * 0.12);
            if hash(s + 22) < 0.35 {
                self.lamps.push((lamp + z * 0.6, [1.0, 0.82, 0.6], 900.0, 18.0));
            }
        }
    }
}
