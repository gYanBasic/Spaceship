//! Layout D: the launch bay of the embassy vessel, long fallen, generated from a graph of parts with jobs.
//!
//! Each part has a role, the part it serves (and how it attaches), and the few parameters its job sets. A seed
//! makes the free choices. Placement runs in the order the jobs depend on each other:
//!   1. the main machine: the vessel and its swivelling cradle; the cradle's swing sets the bowl's ellipse;
//!   2. what serves it: the launch tunnel on the full-tilt axis (and its coils), the control balcony facing the
//!      vessel, loading terraces stepping down from one stretch of wall to the loading level, freight ramps
//!      between them, one service port per module bay on the vessel and one gantry on its own pylon per port;
//!   3. structure: hull frames across the roof at the ship's frame stations (the ship's spacing, not the room's);
//!   4. history, last: gantries frozen at different swings, one collapsed; coils dead, one fallen; hull plates
//!      missing and a scorched side; modules gone or toppled; a settlement on two terraces; a frame broken.
//! Then every part is turned into big grey-box meshes.

use crate::geo::*;
use crate::layouts::{B, Kind, Layout, lerp, lobe, sheet, slab, v2, walk};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use std::fmt::Write as _;

const FLOOR: f32 = -175.0;
const ROOF: f32 = 230.0;
/// the bay's floor, round the cradle's pit
const BAY: f32 = -60.0;
/// the ship's frame stations along its length (world z): the ship's spacing, whatever room they cross
const STATIONS: [f32; 9] = [-262.0, -205.0, -131.0, -66.0, -9.0, 58.0, 113.0, 189.0, 247.0];

// ------------------------------------------------------------------------------------------------- seed

struct Rng(u32);

impl Rng {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1);
        hash(self.0)
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        lerp(a, b, self.f())
    }
    fn int(&mut self, a: u32, b: u32) -> u32 {
        a + ((b - a + 1) as f32 * self.f()).min((b - a) as f32) as u32
    }
}

fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xFF_FFFF) as f32 / 16_777_216.0
}

// ------------------------------------------------------------------------------------------------- the graph

/// What a part is for, and the parameters its job sets.
#[derive(Clone, Debug)]
enum Job {
    /// carries the envoy down: pivot (bell's seat), tilt direction in plan, length, frozen tilt, full launch tilt
    Vessel { pivot: Vec3, h: Vec3, len: f32, tilt: f32, launch_tilt: f32 },
    /// holds the vessel and swings it from upright to the launch tilt: collar, yoke, trunnions, drive
    Cradle,
    /// the room: the clearance the cradle's swing needs, plus room behind for loading
    Bowl,
    /// the bore the vessel launches through, on the full-tilt axis through the pivot
    Tunnel { mouth: Vec3, dir: Vec3, r: f32 },
    /// a launch coil at distance d along the bore, l long
    Coil { d: f32, l: f32 },
    /// a service port on the vessel: distance along its axis, angle round it
    Port { d: f32, phi: f32, loading: bool, pod: f32 },
    /// a pivot pylon carrying a gantry: foot on the floor, top at the port's height
    Pylon { foot: Vec3, top: f32 },
    /// a swinging service arc from its pylon top to the port (docked pose)
    Gantry { from: Vec3, to: Vec3, bow: Vec3 },
    /// where the launch was run from: angle on the wall, height
    Balcony { th: f32, y: f32 },
    /// stages one module: wall stretch (degrees), height, how deep it reaches
    Terrace { th0: f32, th1: f32, y: f32, depth: f32 },
    /// a cargo module for the vessel: centre, axis, radius, length
    Module { c: Vec3, axis: Vec3, r: f32, len: f32 },
    /// freight ramp: from point to point (on terraces / balcony)
    Ramp { from: Vec3, to: Vec3 },
    /// a hull frame of the ship crossing the bay at station z
    Frame { z: f32 },
    /// made later, by people living here
    Shack { c: Vec3, sx: f32, sz: f32, h: f32, yaw: f32 },
    /// what fell
    Debris { c: Vec3, r: f32 },
}

/// What time did to a part.
#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Working,
    Dead,
    Docked,
    Swung(f32),
    Collapsed,
    Fallen,
    Toppled,
    Gone,
    Broken,
    Built,
}

#[derive(Clone, Debug)]
struct Part {
    job: Job,
    serves: Option<usize>,
    state: State,
}

struct Graph {
    parts: Vec<Part>,
}

impl Graph {
    fn add(&mut self, job: Job, serves: Option<usize>) -> usize {
        self.parts.push(Part { job, serves, state: State::Working });
        self.parts.len() - 1
    }
    fn find(&self, f: impl Fn(&Job) -> bool) -> Vec<usize> {
        (0..self.parts.len()).filter(|&i| f(&self.parts[i].job)).collect()
    }
}

/// The bowl: an ellipse in plan, its long axis along the launch direction.
#[derive(Clone, Copy)]
struct Bowl {
    c: Vec3,
    ax: Vec3,
    ay: Vec3,
    ra: f32,
    rb: f32,
}

impl Bowl {
    /// the point at angle th (degrees from the long axis) scaled by k, at height y; going up in th, left is out
    fn at(&self, th: f32, k: f32, y: f32) -> Vec3 {
        let t = th.to_radians();
        self.c + self.ax * (self.ra * k * t.cos()) + self.ay * (self.rb * k * t.sin()) + Vec3::Y * y
    }
    fn local(&self, p: Vec3) -> (f32, f32) {
        let d = p - self.c;
        (d.dot(self.ax), d.dot(self.ay))
    }
    fn theta(&self, p: Vec3) -> f32 {
        let (x, z) = self.local(p);
        (z / self.rb).atan2(x / self.ra).to_degrees()
    }
    fn k(&self, p: Vec3) -> f32 {
        let (x, z) = self.local(p);
        ((x / self.ra).powi(2) + (z / self.rb).powi(2)).sqrt()
    }
    fn radius(&self, th: f32) -> f32 {
        (self.at(th, 1.0, 0.0) - self.c).length()
    }
    /// how far from p along plan direction d the wall is
    fn hit(&self, p: Vec3, d: Vec3) -> f32 {
        let (px, pz) = self.local(p);
        let (dx, dz) = (d.dot(self.ax), d.dot(self.ay));
        let (a2, b2) = (self.ra * self.ra, self.rb * self.rb);
        let a = dx * dx / a2 + dz * dz / b2;
        let b = 2.0 * (px * dx / a2 + pz * dz / b2);
        let c = px * px / a2 + pz * pz / b2 - 1.0;
        (-b + (b * b - 4.0 * a * c).max(0.0).sqrt()) / (2.0 * a)
    }
    fn arc(&self, th0: f32, th1: f32, n: usize, k: impl Fn(f32) -> f32, y: impl Fn(f32) -> f32) -> Vec<Vec3> {
        (0..=n)
            .map(|i| {
                let s = i as f32 / n as f32;
                self.at(lerp(th0, th1, s), k(s), y(s))
            })
            .collect()
    }
}

/// The vessel's radius along its length (s 0..1), for a length.
fn hull(s: f32, len: f32) -> f32 {
    let k = len / 262.0;
    k * key(
        &[
            (0.0, 27.0),
            (0.035, 35.0),
            (0.08, 24.0),
            (0.13, 31.0),
            (0.36, 33.0),
            (0.5, 29.0),
            (0.58, 26.5),
            (0.8, 17.0),
            (0.94, 7.0),
            (1.0, 2.0),
        ],
        s,
    )
}

/// The vessel's frame: base of the bell, axis, and the two directions round it (u is the trunnion axis).
struct Frame3 {
    base: Vec3,
    a: Vec3,
    u: Vec3,
    w: Vec3,
    len: f32,
}

impl Frame3 {
    fn of(job: &Job) -> Frame3 {
        let Job::Vessel { pivot, h, len, tilt, .. } = *job else { unreachable!() };
        let a = (h * tilt.sin() + Vec3::Y * tilt.cos()).normalize();
        let u = Vec3::Y.cross(h).normalize();
        Frame3 { base: pivot - a * 8.0, a, u, w: a.cross(u).normalize(), len }
    }
    fn axis(&self, d: f32) -> Vec3 {
        self.base + self.a * d
    }
    fn round(&self, phi: f32) -> Vec3 {
        self.u * phi.cos() + self.w * phi.sin()
    }
    fn surface(&self, d: f32, phi: f32, out: f32) -> Vec3 {
        self.axis(d) + self.round(phi) * (hull(d / self.len, self.len) + out)
    }
    /// the angle round the axis that faces a point (in plan)
    fn facing(&self, p: Vec3, d: f32) -> f32 {
        let v = p - self.axis(d);
        v.dot(self.w).atan2(v.dot(self.u))
    }
}

// ------------------------------------------------------------------------------------------------- placement

struct Plan {
    g: Graph,
    bowl: Bowl,
    vessel: usize,
    pit_r: f32,
    terraces: Vec<usize>,
    balcony: usize,
}

fn place(seed: u32) -> Plan {
    let mut r = Rng(seed.wrapping_mul(7919));
    let mut g = Graph { parts: Vec::new() };

    // 1. the machine: the vessel in its cradle; it was swinging from upright towards the launch tilt
    let psi = r.range(0.0, TAU);
    let h = Vec3::new(psi.cos(), 0.0, psi.sin());
    let launch_tilt = r.range(38.0, 46.0).to_radians();
    let len = r.range(235.0, 280.0);
    let vessel = g.add(
        Job::Vessel {
            pivot: Vec3::new(0.0, -110.0, 0.0),
            h,
            len,
            tilt: launch_tilt * r.range(0.24, 0.36),
            launch_tilt,
        },
        None,
    );
    g.add(Job::Cradle, Some(vessel));
    let f = Frame3::of(&g.parts[vessel].job);
    let pivot = Vec3::new(0.0, -110.0, 0.0);
    // the bowl: the far wall where the launch line meets the mouth height, room behind for loading, the swing's
    // sideways clearance; the pivot sits off the long axis
    let elev = PI / 2.0 - launch_tilt;
    let mouth_y = r.range(25.0, 60.0);
    let far = (mouth_y - pivot.y) / elev.tan();
    let back = r.range(200.0, 245.0);
    // across the swing plane the cradle only needs room for the yoke and the gantries: narrower
    let side = (far + back) * 0.5 * r.range(0.66, 0.8);
    let lat = r.range(14.0, 34.0) * if r.f() < 0.5 { 1.0 } else { -1.0 };
    let ax = h;
    let ay = ax.cross(Vec3::Y);
    let c = Vec3::new(pivot.x, 0.0, pivot.z) + ax * ((far - back) * 0.5) + ay * lat;
    let bowl = Bowl { c, ax, ay, ra: (far + back) * 0.5, rb: side };
    g.add(Job::Bowl, Some(vessel));
    let pit_r = hull(0.035, len) + 50.0;

    // 2. what serves it. The tunnel: on the full-tilt line through the pivot, wide enough for the hull
    let pc = Vec3::new(pivot.x, 0.0, pivot.z);
    let t_h = bowl.hit(pc, h);
    let mouth = pivot + h * t_h + Vec3::Y * (t_h * elev.tan());
    let dir = (h * elev.cos() + Vec3::Y * elev.sin()).normalize();
    let tunnel = g.add(Job::Tunnel { mouth, dir, r: hull(0.035, len) + 6.0 }, Some(vessel));
    // its coils: spaced by load, closer near the mouth where the push is hardest
    let mut d = r.range(3.0, 9.0);
    while mouth.y + d * dir.y < ROOF + 20.0 {
        g.add(Job::Coil { d, l: r.range(5.0, 10.0) }, Some(tunnel));
        d += r.range(12.0, 42.0) * (1.0 + d / 220.0);
    }
    // the control balcony: high on the wall opposite the launch direction, facing the vessel
    let th_b = 180.0 + r.range(-14.0, 14.0);
    let y_b = r.range(70.0, 100.0);
    let balcony = g.add(Job::Balcony { th: th_b, y: y_b }, Some(vessel));
    // loading terraces: one stretch of wall to one side of the balcony, stepping down to the loading level
    let sgn = if r.f() < 0.5 { 1.0 } else { -1.0 };
    let span = r.range(68.0, 104.0);
    let th_s = th_b + sgn * 24.0;
    let n_t = r.int(3, 5) as usize;
    let y_load = r.range(-24.0, -4.0);
    let y_top = y_b - r.range(20.0, 32.0);
    let mut weights: Vec<f32> = (0..n_t - 1).map(|_| r.range(0.5, 1.6)).collect();
    let total: f32 = weights.iter().sum();
    weights.iter_mut().for_each(|w| *w /= total);
    let mut y = y_top;
    let mut terraces = Vec::new();
    for i in 0..n_t {
        let bottom = i == n_t - 1;
        let mod_r = r.range(6.0, 14.0);
        let mod_len = mod_r * r.range(3.0, 5.0);
        // where along the stretch: alternating ends (the ramps switch back), the loading terrace the longest
        let at = if bottom { 0.55 } else if i % 2 == 0 { r.range(0.15, 0.35) } else { r.range(0.6, 0.85) };
        let centre = th_s + sgn * span * at;
        let rad = bowl.radius(centre);
        let along = if bottom { span * 0.75 } else { (mod_len + r.range(14.0, 30.0)) / rad * 180.0 / PI };
        let depth = if bottom {
            // reach towards the cradle, stopping clear of the pit
            let wall = bowl.at(centre, 1.0, 0.0);
            ((wall - pc).length() - pit_r - 22.0).max(40.0)
        } else {
            2.0 * mod_r * 1.5 + r.range(6.0, 16.0) + i as f32 * 6.0
        };
        let (th0, th1) = (centre - along * 0.5, centre + along * 0.5);
        let t = g.add(Job::Terrace { th0, th1, y, depth }, Some(vessel));
        terraces.push(t);
        // the module it staged, lying along the wall on the terrace
        let mth = centre + r.range(-0.15, 0.15) * along;
        let mk = 1.0 - (depth * r.range(0.35, 0.55)) / bowl.radius(mth);
        let mc = bowl.at(mth, mk, y + mod_r);
        let axis = (bowl.at(mth + 1.0, mk, 0.0) - bowl.at(mth - 1.0, mk, 0.0)).normalize();
        g.add(Job::Module { c: mc, axis, r: mod_r, len: mod_len }, Some(t));
        if !bottom {
            y -= (y_top - y_load) * weights[i];
        } else {
            y = y_load;
        }
    }
    // the loading terrace sits at the loading level exactly
    if let Job::Terrace { y, .. } = &mut g.parts[*terraces.last().unwrap()].job {
        *y = y_load;
    }
    // freight ramps: balcony to the top terrace, then terrace to terrace
    let lip = |g: &Graph, i: usize, s: f32| -> Vec3 {
        let Job::Terrace { th0, th1, y, depth } = g.parts[i].job else { unreachable!() };
        let th = lerp(th0, th1, s);
        bowl.at(th, 1.0 - depth * 0.55 / bowl.radius(th), y)
    };
    let b_end = bowl.at(th_b + sgn * 13.0, 0.94, y_b);
    let first = lip(&g, terraces[0], 0.5);
    g.add(Job::Ramp { from: b_end, to: first }, Some(terraces[0]));
    for k in 0..n_t - 1 {
        let (t0, t1) = (terraces[k], terraces[k + 1]);
        let from = lip(&g, t0, if k % 2 == 0 { 0.8 } else { 0.2 });
        let to = lip(&g, t1, 0.5);
        g.add(Job::Ramp { from, to }, Some(t1));
    }

    // ports: one per module bay on the hull; the loading port faces the loading terrace, at its level
    let n_p = r.int(2, 4) as usize;
    let load_t = *terraces.last().unwrap();
    let Job::Terrace { th0, th1, depth, .. } = g.parts[load_t].job else { unreachable!() };
    let tip = bowl.at((th0 + th1) * 0.5, 1.0 - depth / bowl.radius((th0 + th1) * 0.5), y_load);
    let d_load = (y_load - f.base.y) / f.a.y;
    let mut phis = vec![f.facing(tip, d_load)];
    let port = g.add(Job::Port { d: d_load, phi: phis[0], loading: true, pod: r.range(6.0, 11.0) }, Some(vessel));
    let mut ports = vec![(port, tip)];
    for _ in 1..n_p {
        let d = len * r.range(0.3, 0.72);
        let mut phi = r.range(0.0, TAU);
        for _ in 0..20 {
            if phis.iter().all(|p| ((phi - p + PI).rem_euclid(TAU) - PI).abs() > 0.9) {
                break;
            }
            phi = r.range(0.0, TAU);
        }
        phis.push(phi);
        let port = g.add(Job::Port { d, phi, loading: false, pod: r.range(6.0, 12.0) }, Some(vessel));
        // its pylon: out on the floor in the port's direction, clear of the pit, inside the bowl
        let out = f.round(phi);
        let out = Vec3::new(out.x, 0.0, out.z).normalize();
        let mut dist = pit_r + r.range(12.0, 45.0);
        let base = Vec3::new(f.axis(d).x, 0.0, f.axis(d).z);
        while bowl.k(base + out * dist) > 0.88 && dist > pit_r + 4.0 {
            dist -= 4.0;
        }
        // bend the pylon off the port's line a little, so the gantry is an arc
        let side = out.cross(Vec3::Y) * r.range(-35.0, 35.0);
        ports.push((port, base + out * dist + side));
    }
    for (port, at) in ports {
        let Job::Port { d, phi, loading, pod } = g.parts[port].job else { unreachable!() };
        let to = f.surface(d, phi, pod + 1.5);
        let pylon_at = if loading { at } else { Vec3::new(at.x, to.y, at.z) };
        let foot = Vec3::new(pylon_at.x, if loading { y_load } else { BAY }, pylon_at.z);
        let pylon = g.add(Job::Pylon { foot, top: to.y }, Some(port));
        let from = Vec3::new(pylon_at.x, to.y, pylon_at.z);
        let mid = from.lerp(to, 0.5);
        let bow = (to - from).cross(Vec3::Y).normalize_or_zero() * r.range(-0.22, 0.22) * from.distance(to);
        g.add(Job::Gantry { from, to, bow: mid + bow }, Some(pylon));
    }

    // 3. structure: the ship's frames that cross this bay
    for z in STATIONS {
        let p = Vec3::new(bowl.c.x, 0.0, z);
        if bowl.k(p) < 0.85 {
            g.add(Job::Frame { z }, None);
        }
    }
    Plan { g, bowl, vessel, pit_r, terraces, balcony }
}

// ------------------------------------------------------------------------------------------------- history

fn history(p: &mut Plan, seed: u32) {
    let mut r = Rng(seed.wrapping_mul(104_729) ^ 0x5bd1);
    let g = &mut p.g;
    // gantries: the loading one still docked; one of the others collapsed, the rest frozen mid-swing
    let gantries = g.find(|j| matches!(j, Job::Gantry { .. }));
    let mut others = Vec::new();
    for &i in &gantries {
        let pylon = g.parts[i].serves.unwrap();
        let port = g.parts[pylon].serves.unwrap();
        if let Job::Port { loading: true, .. } = g.parts[port].job {
            g.parts[i].state = State::Docked;
        } else {
            others.push(i);
        }
    }
    let fall = if others.is_empty() { None } else { Some(others[r.int(0, others.len() as u32 - 1) as usize]) };
    for &i in &others {
        g.parts[i].state = if Some(i) == fall {
            State::Collapsed
        } else {
            State::Swung(r.range(28.0, 80.0).to_radians() * if r.f() < 0.5 { 1.0 } else { -1.0 })
        };
    }
    // coils: many dead; one fell out of the bore (not the first)
    let coils = g.find(|j| matches!(j, Job::Coil { .. }));
    for (k, &i) in coils.iter().enumerate() {
        if k > 0 && r.f() < 0.55 {
            g.parts[i].state = State::Dead;
        }
    }
    let fell = coils[r.int(1, (coils.len() as u32 - 1).min(4)) as usize];
    g.parts[fell].state = State::Fallen;
    // modules: some taken, one toppled; the rest still waiting
    let modules = g.find(|j| matches!(j, Job::Module { .. }));
    let top = modules[r.int(0, modules.len() as u32 - 1) as usize];
    for &i in &modules {
        if i == top {
            g.parts[i].state = State::Toppled;
        } else if r.f() < 0.35 {
            g.parts[i].state = State::Gone;
        }
    }
    // a settlement on the two biggest terraces: shacks clustered towards one end, against the wall
    let mut ts = p.terraces.clone();
    ts.sort_by(|a, b| {
        let size = |i: usize| match g.parts[i].job {
            Job::Terrace { th0, th1, depth, .. } => (th1 - th0).abs() * depth,
            _ => 0.0,
        };
        size(*b).partial_cmp(&size(*a)).unwrap()
    });
    for &t in ts.iter().take(2) {
        let Job::Terrace { th0, th1, y, depth } = g.parts[t].job else { continue };
        let n = r.int(6, 11);
        let end = r.f() < 0.5;
        for _ in 0..n {
            let s = r.f().powf(1.7);
            let s = if end { s } else { 1.0 - s };
            let th = lerp(th0, th1, lerp(0.08, 0.92, s));
            let k = 1.0 - r.range(4.0, depth * 0.45).min(depth - 6.0).max(4.0) / p.bowl.radius(th);
            let c = p.bowl.at(th, k, y);
            let job = Job::Shack {
                c,
                sx: r.range(3.0, 9.0),
                sz: r.range(3.0, 7.0),
                h: r.range(2.8, 7.5),
                yaw: r.range(0.0, PI),
            };
            let i = g.add(job, Some(t));
            g.parts[i].state = State::Built;
        }
    }
    // one hull frame broke; its middle came down
    let frames = g.find(|j| matches!(j, Job::Frame { .. }));
    if !frames.is_empty() {
        let fi = frames[r.int(0, frames.len() as u32 - 1) as usize];
        g.parts[fi].state = State::Broken;
        let Job::Frame { z } = g.parts[fi].job else { unreachable!() };
        for _ in 0..r.int(3, 5) {
            let x = p.bowl.c.x + r.range(-0.7, 0.7) * p.bowl.ra.max(p.bowl.rb);
            let at = Vec3::new(x, 0.0, z + r.range(-14.0, 14.0));
            if p.bowl.k(at) > 0.9 {
                continue;
            }
            let i = g.add(Job::Debris { c: at, r: r.range(6.0, 15.0) }, Some(fi));
            g.parts[i].state = State::Fallen;
        }
    }
    // the vessel itself: the scorched side and the missing plates are drawn from this seed too
    let _ = p.vessel;
}

// ------------------------------------------------------------------------------------------------- meshes

fn basis(a: Vec3) -> (Vec3, Vec3) {
    let u = if a.y.abs() < 0.9 { a.cross(Vec3::Y) } else { a.cross(Vec3::X) }.normalize();
    (u, a.cross(u).normalize())
}

fn circle(c: Vec3, u: Vec3, w: Vec3, r: f32, n: usize) -> Vec<Vec3> {
    (0..n)
        .map(|j| {
            let f = TAU * j as f32 / n as f32;
            c + (u * f.cos() + w * f.sin()) * r
        })
        .collect()
}

/// A round body along an axis from `base`: radius by s, n sides, flat caps.
fn spindle(t: &mut Tris, base: Vec3, a: Vec3, len: f32, levels: usize, n: usize, r: impl Fn(f32) -> f32) {
    let (u, w) = basis(a);
    let rings: Vec<Vec<Vec3>> = (0..=levels)
        .map(|i| {
            let s = i as f32 / levels as f32;
            circle(base + a * (s * len), u, w, r(s).max(0.05), n)
        })
        .collect();
    t.loft(&rings, true);
}

/// A ring (annular prism) round the axis from c0 to c1.
fn annulus(t: &mut Tris, c0: Vec3, c1: Vec3, ro: f32, ri: f32, n: usize) {
    let (u, w) = basis((c1 - c0).normalize());
    let rings = vec![
        circle(c0, u, w, ro, n),
        circle(c1, u, w, ro, n),
        circle(c1, u, w, ri, n),
        circle(c0, u, w, ri, n),
        circle(c0, u, w, ro, n),
    ];
    t.loft(&rings, false);
}

fn cable(t: &mut Tris, a: Vec3, b: Vec3, sag: f32) {
    let pts: Vec<Vec3> = (0..=12)
        .map(|i| {
            let s = i as f32 / 12.0;
            a.lerp(b, s) - Vec3::Y * (sag * 4.0 * s * (1.0 - s))
        })
        .collect();
    glow_line(t, &pts, 0.35);
}

fn build(p: &Plan, seed: u32) -> (B, Frame3, Vec3) {
    let mut b = B::default();
    let bowl = p.bowl;
    let g = &p.g;
    let vj = &g.parts[p.vessel].job;
    let Job::Vessel { pivot, h, len, .. } = *vj else { unreachable!() };
    let f = Frame3::of(vj);
    let pc = Vec3::new(pivot.x, 0.0, pivot.z);
    let mut r = Rng(seed ^ 0xA11CE);
    let mut hatch = f.axis(len * 0.4);

    for part in &g.parts {
        match part.job {
            Job::Bowl => {
                // the wall, with the tunnel's bore cut through it
                let tj = g.find(|j| matches!(j, Job::Tunnel { .. }))[0];
                let Job::Tunnel { mouth, r: br, dir } = g.parts[tj].job else { unreachable!() };
                let th_m = bowl.theta(mouth);
                let elev = dir.y.asin();
                let half_w = (br + 10.0) * 1.15 / bowl.radius(th_m) * 180.0 / PI;
                let half_h = (br + 10.0) / elev.cos();
                let main: Vec<Vec3> = (0..=180)
                    .map(|k| bowl.at(th_m + half_w + (360.0 - 2.0 * half_w) * k as f32 / 180.0, 1.0, 0.0))
                    .collect();
                crate::layouts::wall(&mut b, &main, true, FLOOR, ROOF, 14.0);
                let gap = bowl.arc(th_m - half_w - 0.5, th_m + half_w + 0.5, 30, |_| 1.0, |_| 0.0);
                let hh = |s: f32| half_h * (1.0 - (2.0 * s - 1.0).powi(2)).max(0.0).sqrt();
                sweep(b.t(Kind::Wall), &gap, true, |s| {
                    let top = mouth.y - hh(s);
                    vec![v2(0.0, FLOOR), v2(14.0, FLOOR), v2(14.0, top), v2(0.0, top)]
                });
                sweep(b.t(Kind::Wall), &gap, true, |s| {
                    let bot = mouth.y + hh(s);
                    vec![v2(0.0, bot), v2(14.0, bot), v2(14.0, ROOF), v2(0.0, ROOF)]
                });
                sheet(&mut b, Kind::Floor, FLOOR, -1500.0, 1500.0, -1500.0, 1500.0);
                sheet(&mut b, Kind::Roof, ROOF, -1500.0, 1500.0, -1500.0, 1500.0);
                // the bay floor from the pit's rim to the wall, and the pit
                let t = b.t(Kind::Floor);
                let ring: Vec<(Vec3, Vec3)> = (0..=96)
                    .map(|k| {
                        let a = TAU * k as f32 / 96.0;
                        let d = Vec3::new(a.cos(), 0.0, a.sin());
                        (pc + d * p.pit_r + Vec3::Y * BAY, pc + d * (bowl.hit(pc, d) + 4.0) + Vec3::Y * BAY)
                    })
                    .collect();
                for w in ring.windows(2) {
                    t.quad(w[0].0, w[0].1, w[1].1, w[1].0);
                }
                let pit: Vec<Vec3> = (0..=72)
                    .map(|k| {
                        let a = TAU * k as f32 / 72.0;
                        pc + Vec3::new(a.cos(), 0.0, a.sin()) * p.pit_r
                    })
                    .collect();
                sweep(b.t(Kind::Wall), &pit, false, |_| {
                    vec![v2(0.0, FLOOR), v2(-6.0, FLOOR), v2(-6.0, BAY), v2(0.0, BAY)]
                });
            }
            Job::Vessel { .. } => {
                // hull: plates missing in a few patches (seeded), one side scorched
                let (levels, n) = (40usize, 20usize);
                let rings: Vec<Vec<Vec3>> = (0..=levels)
                    .map(|k| {
                        let s = k as f32 / levels as f32;
                        let c = f.axis(s * len);
                        (0..n)
                            .map(|j| {
                                let a = TAU * j as f32 / n as f32;
                                let wob = 1.0 + 0.04 * (2.0 * a + 0.7).sin() + 0.03 * (3.0 * a + 2.1).sin();
                                c + f.round(a) * (hull(s, len) * wob)
                            })
                            .collect()
                    })
                    .collect();
                let patches: Vec<(usize, usize, usize, usize)> = (0..r.int(2, 4))
                    .map(|_| {
                        let (l0, j0) = (r.int(7, 26) as usize, r.int(0, n as u32 - 1) as usize);
                        (l0, l0 + r.int(3, 5) as usize, j0, j0 + r.int(3, 4) as usize)
                    })
                    .collect();
                let hole = |l: usize, j: usize| {
                    patches.iter().any(|&(l0, l1, j0, j1)| (l0..l1).contains(&l) && ((j0..j1).contains(&j) || (j0..j1).contains(&(j + n))))
                };
                let sc = r.int(0, n as u32 - 1) as usize;
                let scorched = |l: usize, j: usize| {
                    let dj = (j + n - sc) % n;
                    (dj < 5 || dj > n - 2) && l < 32
                };
                for l in 0..levels {
                    for j in 0..n {
                        if hole(l, j) {
                            continue;
                        }
                        let k = (j + 1) % n;
                        let kind = if scorched(l, j) { Kind::Scorch } else { Kind::Vessel };
                        b.t(kind).quad(rings[l][j], rings[l][k], rings[l + 1][k], rings[l + 1][j]);
                    }
                }
                for rr in [&rings[0], &rings[levels]] {
                    let c = rr.iter().copied().sum::<Vec3>() / rr.len() as f32;
                    for j in 0..n {
                        b.t(Kind::Vessel).tri(c, rr[j], rr[(j + 1) % n]);
                    }
                }
                // behind each gap: the inner hull and its ribs
                for &(l0, l1, _, _) in &patches {
                    let (s0, s1) = ((l0 - 1) as f32 / levels as f32, (l1 + 1) as f32 / levels as f32);
                    spindle(b.t(Kind::Vessel), f.axis(s0 * len), f.a, (s1 - s0) * len, 3, 16, |s| {
                        hull(lerp(s0, s1, s), len) * 0.7
                    });
                    for l in l0 - 1..=l1 + 1 {
                        let c = f.axis(l as f32 / levels as f32 * len);
                        let rr = hull(l as f32 / levels as f32, len);
                        annulus(b.t(Kind::Mid), c - f.a * 0.8, c + f.a * 0.8, rr * 0.9, rr * 0.74, 20);
                    }
                }
            }
            Job::Port { d, phi, pod: rr, loading } => {
                // a sponson round each port (the module bay it serves); the hatch outline on the docked one only
                let l = r.range(34.0, 70.0);
                let off = f.round(phi) * (hull(d / len, len) + rr * 0.5);
                spindle(b.t(Kind::Vessel), f.axis(d - l * 0.5) + off, f.a, l, 10, 14, |s| {
                    rr * (PI * s).sin().max(0.0).powf(0.22)
                });
                if !loading {
                    continue;
                }
                let hp = f.surface(d, phi, rr * 1.02);
                let (hw, hh) = (f.round(phi + PI / 2.0) * 4.0, f.a * 6.0);
                let outline = [hp - hw - hh, hp + hw - hh, hp + hw + hh, hp - hw + hh, hp - hw - hh];
                glow_line(b.t(Kind::Glow), &outline, 0.6);
                hatch = hp;
            }
            Job::Cradle => {
                let collar = f.axis(0.09 * len);
                let cr = hull(0.035, len);
                annulus(b.t(Kind::Vessel), collar - f.a * 9.0, collar + f.a * 9.0, cr + 6.0, cr - 10.0, 28);
                let q = f.u;
                let arm = cr + 20.0;
                let yoke = spline(
                    &[
                        pivot + q * arm + Vec3::Y * 4.0,
                        pivot + q * (arm - 4.0) - Vec3::Y * 40.0,
                        pivot - Vec3::Y * 58.0 + h * 4.0,
                        pivot - q * (arm - 4.0) - Vec3::Y * 40.0,
                        pivot - q * arm + Vec3::Y * 4.0,
                    ],
                    10,
                );
                sweep(b.t(Kind::Vessel), &yoke, true, |_| {
                    vec![v2(9.0, 8.0), v2(-9.0, 8.0), v2(-11.0, -14.0), v2(11.0, -14.0)]
                });
                for (side, drive) in [(1.0f32, true), (-1.0, false)] {
                    let at = pivot + q * (arm * side);
                    annulus(b.t(Kind::Vessel), at - q * (14.0 * side), at + q * (8.0 * side), 9.0, 0.5, 16);
                    let foot = Vec3::new(at.x, FLOOR, at.z);
                    spindle(b.t(Kind::Vessel), foot, Vec3::Y, at.y - FLOOR - 30.0, 3, 10, |s| lerp(16.0, 10.0, s));
                    if drive {
                        spindle(b.t(Kind::Vessel), at + q * 8.0, q, 16.0, 4, 18, |s| 20.0 - 6.0 * (2.0 * s - 1.0).powi(2));
                    }
                }
            }
            Job::Tunnel { mouth, dir, r: br } => {
                // the liner runs up through the roof and on out of the ship
                let reach = (ROOF + 30.0 - mouth.y) / dir.y;
                annulus(b.t(Kind::Wall), mouth - dir * 30.0, mouth + dir * reach, br + 8.0, br, 36);
                annulus(b.t(Kind::Mid), mouth - dir * 16.0, mouth - dir * 4.0, br + 16.0, br - 2.0, 36);
            }
            Job::Coil { d, l } => {
                let Job::Tunnel { mouth, dir, r: br } = g.parts[part.serves.unwrap()].job else { unreachable!() };
                if part.state == State::Fallen {
                    // out of the mouth, down onto the bay floor, leaning on the wall under it
                    let hp = Vec3::new(dir.x, 0.0, dir.z).normalize();
                    let foot = Vec3::new(mouth.x, BAY, mouth.z) - hp * 24.0 + hp.cross(Vec3::Y) * 20.0;
                    let lean = (hp * 0.45 + Vec3::Y * 0.9).normalize();
                    let c = foot + Vec3::Y * ((br - 1.0) * 0.9);
                    annulus(b.t(Kind::Vessel), c, c + lean * l, br - 0.5, br - 9.0, 32);
                    continue;
                }
                let c = mouth + dir * d;
                annulus(b.t(Kind::Vessel), c, c + dir * l, br - 0.5, br - 9.0, 32);
                if part.state == State::Working {
                    let (cu, cw) = basis(dir);
                    let mut lp = circle(c + dir * (l * 0.5), cu, cw, br - 9.4, 32);
                    lp.push(lp[0]);
                    glow_line(b.t(Kind::Glow), &lp, 1.1);
                }
            }
            Job::Pylon { foot, top } => {
                spindle(b.t(Kind::Mid), foot, Vec3::Y, top - foot.y - 0.8, 2, 12, |s| lerp(7.5, 5.5, s));
                spindle(b.t(Kind::Mid), Vec3::new(foot.x, top - 6.0, foot.z), Vec3::Y, 6.0, 1, 14, |_| 9.0);
            }
            Job::Gantry { from, to, bow } => {
                let swing = |p: Vec3, ang: f32| {
                    let d = p - from;
                    let (s, c) = ang.sin_cos();
                    from + Vec3::new(d.x * c - d.z * s, d.y, d.x * s + d.z * c)
                };
                match part.state {
                    State::Docked => walk(&mut b, &[from, bow, to], 7.0, 3.0),
                    State::Swung(a) => walk(&mut b, &[from, swing(bow, a), swing(to, a)], 7.0, 3.0),
                    State::Collapsed => {
                        // swung part-way, broke at the knuckle; the outer half hangs from it
                        let a = 0.5;
                        let (kb, kt) = (swing(bow, a), swing(to, a));
                        let knuckle = from.lerp(kb, 0.5).lerp(kb, 0.6);
                        walk(&mut b, &[from, from.lerp(knuckle, 0.5), knuckle], 7.0, 3.0);
                        let reach = kt.distance(knuckle) * 0.8;
                        let out = Vec3::new(kt.x - knuckle.x, 0.0, kt.z - knuckle.z).normalize_or_zero();
                        let hang = knuckle + out * (reach * 0.3) - Vec3::Y * (reach * 0.95);
                        walk(
                            &mut b,
                            &[knuckle + out * 1.5 - Vec3::Y * 1.5, knuckle.lerp(hang, 0.5) + out * 6.0, hang],
                            7.0,
                            3.0,
                        );
                    }
                    _ => {}
                }
            }
            Job::Balcony { th, y } => {
                // cantilevered control gallery facing the vessel, a canopy on uneven slanted fins
                let gal = bowl.arc(th - 15.0, th + 15.0, 20, |_| 0.995, |_| y);
                let gw = |s: f32| lobe(s, 6.0, 17.0, 0.45, 8.0);
                slab(&mut b, &gal, Kind::Mid, |_| 3.0, |s| -gw(s), |s| 6.0 + gw(s) * 0.5, 0.0, 0.92);
                let can = bowl.arc(th - 12.0, th + 12.0, 16, |_| 0.995, |_| y + 23.0);
                let cw = |s: f32| lobe(s, 3.0, 12.0, 0.4, 4.0);
                sweep(b.t(Kind::Mid), &can, true, |s| {
                    vec![v2(3.0, 0.0), v2(-cw(s), 0.0), v2(-cw(s) * 0.8, -2.2), v2(3.0, -2.4)]
                });
                for (o, lean) in [(-10.5f32, 6.0f32), (-5.0, 4.0), (3.5, 7.0), (10.0, 3.0)] {
                    let s = (o + 15.0) / 30.0;
                    let wl = gw(s) - 1.0;
                    let rad = bowl.radius(th + o);
                    let foot = bowl.at(th + o, 0.995 - wl / rad, y);
                    let top = bowl.at(th + o, 0.995 - (wl * 0.55 + lean) / rad, y + 21.0);
                    let d = top - foot;
                    spindle(b.t(Kind::Mid), foot, d.normalize(), d.length(), 2, 4, |s| lerp(1.4, 0.9, s));
                }
            }
            Job::Terrace { th0, th1, y, depth } => {
                let path = bowl.arc(th0, th1, ((th1 - th0).abs() / 1.5) as usize + 4, |_| 0.995, |_| y);
                let wd = |s: f32| lobe(s, depth * 0.25, depth, 0.5, depth * 0.3);
                let solid = y - BAY < 40.0;
                if solid {
                    slab(&mut b, &path, Kind::Mid, |_| 3.0, |s| -wd(s), |_| y - BAY, 0.0, -0.1);
                } else {
                    slab(&mut b, &path, Kind::Mid, |_| 3.0, |s| -wd(s), |s| 6.0 + wd(s) * 0.25, 0.0, 0.85);
                }
            }
            Job::Module { c, axis, r: mr, len: ml } => {
                let (c, axis) = match part.state {
                    State::Gone => continue,
                    State::Toppled => {
                        // rolled off its cradle towards the edge, one end down
                        let out = -Vec3::new(c.x - bowl.c.x, 0.0, c.z - bowl.c.z).normalize();
                        ((c + out * mr * 1.4 - Vec3::Y * mr * 0.3), (axis * 0.75 + out * 0.4 - Vec3::Y * 0.5).normalize())
                    }
                    _ => (c, axis),
                };
                spindle(b.t(Kind::Mid), c - axis * (ml * 0.5), axis, ml, 12, 16, |s| {
                    mr * (PI * s).sin().max(0.0).powf(0.3)
                });
            }
            Job::Ramp { from, to } => {
                // along the wall: interpolate round the bowl, not through it
                let (t0, t1) = (bowl.theta(from), bowl.theta(to));
                let t1 = t0 + ((t1 - t0 + 180.0).rem_euclid(360.0) - 180.0);
                let (k0, k1) = (bowl.k(from), bowl.k(to));
                let path = bowl.arc(t0, t1, 24, |s| lerp(k0, k1, s), |s| lerp(from.y, to.y, s * s * (3.0 - 2.0 * s)));
                slab(&mut b, &path, Kind::Mid, |_| 3.2, |_| -3.2, |_| 2.4, 0.0, 0.4);
            }
            Job::Frame { z } => {
                let p0 = Vec3::new(bowl.c.x, 0.0, z);
                let (xa, xb) = (bowl.hit(p0, Vec3::X) - 2.0, bowl.hit(p0, Vec3::NEG_X) - 2.0);
                let drop = 70.0 + 45.0 * hash(z.to_bits());
                let path = spline(
                    &[
                        Vec3::new(p0.x - xb, ROOF - drop, z),
                        Vec3::new(p0.x - xb * 0.82, ROOF - drop * 0.35, z),
                        Vec3::new(p0.x - xb * 0.45, ROOF - 12.0, z),
                        Vec3::new(p0.x + xa * 0.45, ROOF - 12.0, z),
                        Vec3::new(p0.x + xa * 0.82, ROOF - drop * 0.35, z),
                        Vec3::new(p0.x + xa, ROOF - drop, z),
                    ],
                    8,
                );
                let ps = params(&path);
                let sec = |_| vec![v2(6.0, 12.0), v2(-6.0, 12.0), v2(-6.0, -6.0), v2(6.0, -6.0)];
                if part.state == State::Broken {
                    let left: Vec<Vec3> = path.iter().zip(&ps).filter(|(_, s)| **s < 0.34).map(|(p, _)| *p).collect();
                    let right: Vec<Vec3> = path.iter().zip(&ps).filter(|(_, s)| **s > 0.79).map(|(p, _)| *p).collect();
                    sweep(b.t(Kind::Frame), &left, true, sec);
                    sweep(b.t(Kind::Frame), &right, true, sec);
                } else {
                    sweep(b.t(Kind::Frame), &path, true, sec);
                }
            }
            Job::Shack { c, sx, sz, h, yaw } => {
                let (sn, cs) = yaw.sin_cos();
                let rot = |x: f32, z: f32| Vec3::new(x * cs - z * sn, 0.0, x * sn + z * cs);
                let corners = [(-0.5f32, -0.5f32), (0.5, -0.45), (0.45, 0.5), (-0.5, 0.42)];
                let foot: Vec<Vec3> = corners.iter().map(|(x, z)| c + rot(x * sx, z * sz)).collect();
                let head: Vec<Vec3> = corners
                    .iter()
                    .map(|(x, z)| c + rot(x * sx * 0.95, z * sz * 0.95) + Vec3::Y * (h * if *x > 0.0 { 0.65 } else { 1.0 }))
                    .collect();
                b.t(Kind::Mid).loft(&[foot, head], true);
            }
            Job::Debris { c, r: dr } => {
                // lands on whatever is under it: terrace, bay floor or the pit's bottom
                let mut y = if (c - pc).length() < p.pit_r { FLOOR } else { BAY };
                for &t in &p.terraces {
                    let Job::Terrace { th0, th1, y: ty, depth } = g.parts[t].job else { continue };
                    let th = bowl.theta(c);
                    let inside = (th - th0).rem_euclid(360.0) <= (th1 - th0).rem_euclid(360.0);
                    if inside && (1.0 - bowl.k(c)) * bowl.radius(th) < depth * 0.8 {
                        y = y.max(ty);
                    }
                }
                let seed = c.x.to_bits() ^ c.z.to_bits();
                column(
                    b.t(Kind::Frame),
                    3,
                    |s| Vec3::new(c.x, y + s * dr * 1.1, c.z),
                    |s| blob(dr * lerp(1.4, 0.6, s), dr * 0.7, &[(2.0, 0.15, hash(seed) * 6.0)], hash(seed + 1) * 3.0, 7),
                );
            }
        }
    }
    // cables between neighbouring shacks and up to the wall
    let shacks: Vec<Vec3> = g
        .parts
        .iter()
        .filter_map(|p| if let Job::Shack { c, h, .. } = p.job { Some(c + Vec3::Y * h) } else { None })
        .collect();
    for k in 0..shacks.len().saturating_sub(1) {
        let (a0, a1) = (shacks[k], shacks[k + 1]);
        if hash(k as u32 + 900 + seed) < 0.7 && a0.distance(a1) < 45.0 {
            cable(b.t(Kind::Mid), a0, a1, 2.5);
        }
        if hash(k as u32 + 700 + seed) < 0.3 {
            let th = bowl.theta(a0) + 6.0 * (hash(k as u32 + seed) - 0.5);
            cable(b.t(Kind::Mid), a0, bowl.at(th, 0.995, a0.y + 16.0 + 14.0 * hash(k as u32 + 3)), 4.0);
        }
    }
    (b, f, hatch)
}

// ------------------------------------------------------------------------------------------------- the layout

/// The launch bay for a seed: the part graph placed, aged, built; the four views derived from it.
pub fn launch_bay(seed: u32) -> Layout {
    let mut plan = place(seed);
    history(&mut plan, seed);
    let (b, f, hatch) = build(&plan, seed);
    let g = &plan.g;
    let bowl = plan.bowl;
    let Job::Balcony { th: th_b, y: y_b } = g.parts[plan.balcony].job else { unreachable!() };
    let start = bowl.at(th_b + 1.5, 0.995 - 16.2 / bowl.radius(th_b), y_b);
    // the start looks between the vessel and the way down
    let load = *plan.terraces.last().unwrap();
    let Job::Terrace { th0, th1, y: yl, .. } = g.parts[load].job else { unreachable!() };
    let down = bowl.at((th0 + th1) * 0.5, 0.7, yl);
    let vmid = f.axis(f.len * 0.5);
    let start_to = f.axis(f.len * 0.68).lerp(down, 0.2);
    // the start's eye: just behind and beside the figure at the lip, looking out level-ish
    let fwd = Vec3::new(start_to.x - start.x, 0.0, start_to.z - start.z).normalize();
    let start_eye = start - fwd * 2.2 + fwd.cross(Vec3::Y) * 1.3 + Vec3::Y * 1.6;
    // wide: high, off to one side of the balcony, looking at the vessel across the bowl
    let Job::Terrace { th0: s0, th1: s1, .. } = g.parts[plan.terraces[0]].job else { unreachable!() };
    let side = if (s0 + s1) * 0.5 > th_b { -1.0 } else { 1.0 };
    let wide_eye = bowl.at(th_b + side * 22.0, 0.93, y_b + 75.0);
    let wide_to = f.axis(f.len * 0.3).lerp(down, 0.25);
    // ref: from the far end of the terraces' stretch, a little above the top terrace, across the terraces and the
    // docked gantry to the vessel, the tunnel beside it
    // pick the spot on the wall that is far enough to see the whole vessel, sees the tunnel beside it, and has
    // the loading terrace and gantry between
    let Job::Terrace { y: ytop, .. } = g.parts[plan.terraces[0]].job else { unreachable!() };
    let tj = g.find(|j| matches!(j, Job::Tunnel { .. }))[0];
    let Job::Tunnel { mouth, .. } = g.parts[tj].job else { unreachable!() };
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z).normalize_or_zero();
    let ang = |a: Vec3, b: Vec3| flat(a).angle_between(flat(b)).to_degrees();
    // over the terraces' stretch, standing back on a ledge above the top terrace
    let (lo, hi) = plan.terraces.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &t| match g.parts[t].job {
        Job::Terrace { th0, th1, .. } => (lo.min(th0), hi.max(th1)),
        _ => (lo, hi),
    });
    let mut best = (f32::MIN, bowl.at(0.0, 0.9, ytop));
    for k in 0..=40 {
        let th = lerp(lo - 10.0, hi + 10.0, k as f32 / 40.0);
        let eye = bowl.at(th, 0.96, ytop + 16.0);
        let to_v = vmid - eye;
        let dist = Vec3::new(to_v.x, 0.0, to_v.z).length();
        let score = dist / 30.0 - (ang(mouth - eye, to_v) - 24.0).abs() / 8.0 - ang(down - eye, to_v) / 14.0;
        if score > best.0 {
            best = (score, eye);
        }
    }
    let ref_eye = best.1;
    let ref_to = f.axis(f.len * 0.42).lerp(hatch, 0.25);
    // the graph, for reading
    let mut notes = String::new();
    let Job::Vessel { len, tilt, launch_tilt, .. } = g.parts[plan.vessel].job else { unreachable!() };
    let _ = writeln!(
        notes,
        "launch bay, seed {seed}: {} parts; vessel {len:.0} m, frozen at {:.1} of {:.1} degrees; bowl {:.0} x {:.0} m",
        g.parts.len(),
        tilt.to_degrees(),
        launch_tilt.to_degrees(),
        2.0 * bowl.ra,
        2.0 * bowl.rb
    );
    for (i, p) in g.parts.iter().enumerate() {
        let role = format!("{:?}", p.job);
        let role = role.split([' ', '{', '(']).next().unwrap_or("");
        let serves = p.serves.map(|s| format!("serves #{s}")).unwrap_or_default();
        let _ = writeln!(notes, "#{i:<3} {role:<9} {serves:<11} {:?}", p.state);
    }
    Layout {
        parts: b.done(),
        start,
        start_to,
        start_eye: Some(start_eye),
        wide: (wide_eye, wide_to),
        refv: (ref_eye, ref_to),
        plan: (bowl.c + bowl.ax * 70.0, bowl.ax, 2.0 * bowl.ra + 170.0),
        sun: Vec3::new(-0.55, 1.0, 0.5),
        notes,
    }
}
