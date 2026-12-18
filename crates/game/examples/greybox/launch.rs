//! Layout D: the launch bay of the embassy's entry vehicle, long fallen, generated from a graph of parts with jobs.
//!
//! The vehicle is not a rocket: a magnetic launcher throws it out of the ship, so its job is to enter a planet's
//! atmosphere and land the embassy. A huge blunt heat shield leads; the payload (habitat, pods, folded landing legs)
//! hangs behind it and tapers to a stern the launcher's sled pushes on.
//!
//! Each part has a role, the part it serves, and the few parameters its job sets. A seed makes the free choices.
//! Placement runs in the order the jobs depend on each other:
//!   1. the machine: the vehicle (shield, payload, legs, sled fittings) and its swivelling cradle, set somewhere in
//!      the room where its swing clears the walls; the swing digs a well in the bay floor towards the launch line;
//!   2. what serves it: the launch tunnel on the full-tilt line through the trunnions, as wide as the shield (and
//!      its coils), the control balcony facing the vehicle, loading terraces stepping down one stretch of wall to
//!      the loading level, freight ramps between them, service ports on the payload with a gantry on a pylon each;
//!   3. structure: hull frames across the roof at the ship's frame stations (the ship's spacing, not the room's);
//!   4. history, last: gantries frozen at different swings, one collapsed; coils dead, one fallen; bites out of the
//!      shield's rim and plates off its face; a pod gone, a leg sagging; a settlement on two terraces; a frame broken.
//! Then every part is turned into big grey-box meshes, and the views are found from the parts.

use crate::geo::*;
use crate::layouts::{B, Kind, Layout, lerp, lobe, sheet, slab, v2, walk};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use std::fmt::Write as _;

const FLOOR: f32 = -175.0;
const ROOF: f32 = 300.0;
/// the bay's floor, round the cradle's well
const BAY: f32 = -60.0;
/// the cradle's trunnion line
const PIVOT_Y: f32 = -75.0;
/// how far the stern hangs below the trunnions
const STERN: f32 = 10.0;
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
    fn sign(&mut self) -> f32 {
        if self.f() < 0.5 { 1.0 } else { -1.0 }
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

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z).normalize_or_zero()
}

// ------------------------------------------------------------------------------------------------- the graph

/// What a part is for, and the parameters its job sets.
#[derive(Clone, Debug)]
enum Job {
    /// lands the embassy on a planet: trunnion point, tilt direction in plan, stern-to-shield length, frozen tilt,
    /// full launch tilt (from upright)
    Vessel { pivot: Vec3, h: Vec3, len: f32, tilt: f32, launch_tilt: f32 },
    /// takes the heat of entry, leading: radius, how far the dish bulges forward
    Shield { r: f32, dish: f32 },
    /// a payload module hung behind the shield: angle round the axis, offset from it, radius, span along the axis
    Pod { phi: f32, off: f32, r: f32, d0: f32, d1: f32, habitat: bool },
    /// a landing leg folded against the payload: angle round the axis
    Leg { phi: f32 },
    /// the stern: thrust plate, socket and lugs the launcher's sled takes hold of
    Sled,
    /// holds the vehicle at the stern and swings it from upright to the launch tilt: collar, yoke, trunnions, drive
    Cradle { arm: f32 },
    /// the well the shield's rim swings down through, reaching out along the launch line
    Pit { back: f32, fwd: f32 },
    /// the room: a hull space of the ship; the cradle stands where its swing clears the walls
    Bowl,
    /// the bore the vehicle launches through, on the full-tilt line through the trunnions, as wide as the shield
    Tunnel { mouth: Vec3, dir: Vec3, r: f32 },
    /// a launch coil at distance d along the bore, l long
    Coil { d: f32, l: f32 },
    /// a service port on the payload: distance along the axis, angle round it, how far its housing stands out
    Port { d: f32, phi: f32, loading: bool, pod: f32 },
    /// a pivot pylon carrying a gantry: foot on the floor, top at the port's height
    Pylon { foot: Vec3, top: f32 },
    /// a swinging service arc from its pylon top to the port (docked pose)
    Gantry { from: Vec3, to: Vec3, bow: Vec3 },
    /// where the launch was run from: angle on the wall, height
    Balcony { th: f32, y: f32 },
    /// stages one module: wall stretch (degrees), height, how deep it reaches
    Terrace { th0: f32, th1: f32, y: f32, depth: f32 },
    /// a cargo module for the vehicle: centre, axis, radius, length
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

/// The bowl: an ellipse in plan, any way round.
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

/// The cradle's well in plan: round behind the trunnions, reaching out along the launch line as far as the shield's
/// rim dips below the bay floor during the swing.
#[derive(Clone, Copy)]
struct Pit {
    c: Vec3,
    h: Vec3,
    back: f32,
    fwd: f32,
}

impl Pit {
    fn edge(&self, d: Vec3) -> f32 {
        self.back + (self.fwd - self.back) * ((1.0 + d.dot(self.h)) * 0.5).powf(2.5)
    }
    fn inside(&self, p: Vec3) -> bool {
        let v = Vec3::new(p.x - self.c.x, 0.0, p.z - self.c.z);
        let l = v.length();
        l < 1e-3 || l < self.edge(v / l)
    }
    fn ring(&self, n: usize) -> Vec<Vec3> {
        (0..=n)
            .map(|k| {
                let a = TAU * k as f32 / n as f32;
                let d = Vec3::new(a.cos(), 0.0, a.sin());
                self.c + d * self.edge(d)
            })
            .collect()
    }
}

/// A payload pod's radius along its span: rounded ends.
fn pod_profile(s: f32) -> f32 {
    (PI * s).sin().max(0.0).powf(0.18)
}

/// How far the shield's back reaches behind its base plane, at radius rho.
fn shield_back(rs: f32, rho: f32) -> f32 {
    9.0 + rs * 0.16 * (1.0 - rho / rs).max(0.0)
}

#[derive(Clone, Copy)]
struct Pod {
    phi: f32,
    off: f32,
    r: f32,
    d0: f32,
    d1: f32,
}

/// The vehicle's frame: the stern, the axis towards the shield, the two directions round it (u is the trunnion
/// axis), and what the payload envelope is made of.
struct Frame3 {
    base: Vec3,
    a: Vec3,
    u: Vec3,
    w: Vec3,
    len: f32,
    rs: f32,
    dish: f32,
    pods: Vec<Pod>,
}

impl Frame3 {
    fn of(g: &Graph) -> Frame3 {
        let mut f = None;
        let (mut rs, mut dish) = (0.0, 0.0);
        let mut pods = Vec::new();
        for p in &g.parts {
            match p.job {
                Job::Vessel { pivot, h, len, tilt, .. } => {
                    let a = (h * tilt.sin() + Vec3::Y * tilt.cos()).normalize();
                    let u = Vec3::Y.cross(h).normalize();
                    f = Some((pivot - a * STERN, a, u, a.cross(u).normalize(), len));
                }
                Job::Shield { r, dish: d } => (rs, dish) = (r, d),
                Job::Pod { phi, off, r, d0, d1, .. } if p.state != State::Gone => pods.push(Pod { phi, off, r, d0, d1 }),
                _ => {}
            }
        }
        let (base, a, u, w, len) = f.expect("no vessel");
        Frame3 { base, a, u, w, len, rs, dish, pods }
    }
    fn axis(&self, d: f32) -> Vec3 {
        self.base + self.a * d
    }
    fn round(&self, phi: f32) -> Vec3 {
        self.u * phi.cos() + self.w * phi.sin()
    }
    /// the payload's spine, thickening towards the shield
    fn spine(&self, d: f32) -> f32 {
        self.rs * (0.17 + 0.15 * (d / self.len).clamp(0.0, 1.0))
    }
    fn back(&self, rho: f32) -> f32 {
        shield_back(self.rs, rho)
    }
    /// how far out from the axis the payload reaches at d, towards phi
    fn env(&self, d: f32, phi: f32) -> f32 {
        let dir = Vec2::from_angle(phi);
        let mut e = self.spine(d);
        for p in &self.pods {
            if d <= p.d0 || d >= p.d1 {
                continue;
            }
            let rr = p.r * pod_profile((d - p.d0) / (p.d1 - p.d0));
            let o = Vec2::from_angle(p.phi) * p.off;
            let t = o.dot(dir);
            let q = o.length_squared() - t * t;
            if rr * rr > q {
                e = e.max(t + (rr * rr - q).sqrt());
            }
        }
        e
    }
    fn surface(&self, d: f32, phi: f32, out: f32) -> Vec3 {
        self.axis(d) + self.round(phi) * (self.env(d, phi) + out)
    }
    /// the angle round the axis that faces a point (in plan)
    fn facing(&self, p: Vec3, d: f32) -> f32 {
        let v = p - self.axis(d);
        v.dot(self.w).atan2(v.dot(self.u))
    }
    /// the points that frame the vehicle in a view: the shield's rim and face, and where the bay floor cuts the stack
    fn outline(&self) -> Vec<Vec3> {
        let mut v: Vec<Vec3> =
            (0..16).map(|k| self.axis(self.len) + self.round(TAU * k as f32 / 16.0) * self.rs).collect();
        v.push(self.axis(self.len + self.dish));
        let s = self.axis(0.0);
        v.push(Vec3::new(s.x, s.y.max(BAY), s.z));
        v
    }
}

// ------------------------------------------------------------------------------------------------- placement

struct Plan {
    g: Graph,
    bowl: Bowl,
    pit: Pit,
    vessel: usize,
    tunnel: usize,
    terraces: Vec<usize>,
    balcony: usize,
}

fn place(seed: u32) -> Plan {
    let mut r = Rng(seed.wrapping_mul(7919));
    let mut g = Graph { parts: Vec::new() };

    // 1. the machine. Entry sets the shield; the payload stack behind it is shorter than the shield is wide
    let rs = r.range(88.0, 102.0);
    let len = 2.0 * rs * r.range(0.6, 0.72);
    let dish = rs * r.range(0.24, 0.3);
    // the bore must pass the shield
    let br = rs + 6.0;
    // the room: a hull space of the ship, any way round, long or nearly round
    let beta = r.range(0.0, PI);
    let ax = Vec3::new(beta.cos(), 0.0, beta.sin());
    let ra = r.range(228.0, 268.0);
    let bowl = Bowl { c: Vec3::ZERO, ax, ay: ax.cross(Vec3::Y), ra, rb: ra * r.range(0.58, 0.95) };
    // the cradle grips the stern; its well is round behind the trunnions
    let arm = rs * 0.17 + 22.0;
    let back = arm + 26.0;
    // where the cradle stands and which way it launches: anywhere its swing clears the room (far off the middle
    // first), and where the launch line meets the wall with the whole bore between the bay floor and the roof
    let mut found = Vec::new();
    for attempt in 0..1500 {
        if found.len() >= 40 {
            break;
        }
        let reach = 0.75 - 0.6 * attempt as f32 / 1200.0;
        let pc = bowl.at(r.range(0.0, 360.0), reach * r.f().sqrt(), 0.0);
        let psi = r.range(0.0, TAU);
        let h = Vec3::new(psi.cos(), 0.0, psi.sin());
        let t_h = bowl.hit(pc, h);
        let mut ok = Vec::new();
        for e in 30..=55 {
            let e = (e as f32).to_radians();
            let lt = PI / 2.0 - e;
            let mouth_y = PIVOT_Y + t_h * e.tan();
            let hh = (br + 10.0) / e.cos();
            let fwd = (len - STERN) * lt.sin() + rs * lt.cos() + 14.0;
            if mouth_y - hh > BAY + 10.0 && mouth_y + hh < ROOF - 12.0 && fwd < t_h - 25.0 {
                ok.push((e, fwd));
            }
        }
        if ok.is_empty() {
            continue;
        }
        let (elev, fwd) = ok[r.int(0, ok.len() as u32 - 1) as usize];
        let pit = Pit { c: pc, h, back, fwd };
        let tilt = (PI / 2.0 - elev) * r.range(0.24, 0.36);
        // clearance: the well inside the room with bay floor round it; the shield's rim clear of the wall
        let well = (0..24).all(|k| {
            let a = TAU * k as f32 / 24.0;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            bowl.k(pc + d * pit.edge(d)) < 0.9
        });
        let rim = [0.0, tilt].iter().all(|&t| {
            let c = pc + h * ((len - STERN) * t.sin());
            (0..16).all(|k| {
                let a = TAU * k as f32 / 16.0;
                bowl.k(c + Vec3::new(a.cos(), 0.0, a.sin()) * (rs + 12.0)) < 0.92
            })
        });
        if well && rim {
            found.push((pc, h, elev, tilt, pit));
        }
    }
    // of the spots that clear, the one nearest how far off the middle this seed wants the cradle
    let want = r.range(0.2, 0.5);
    let &(pc, h, elev, tilt, pit) = found
        .iter()
        .min_by(|a, b| (bowl.k(a.0) - want).abs().partial_cmp(&(bowl.k(b.0) - want).abs()).unwrap())
        .expect("no spot in the room clears the cradle's swing");
    let pivot = pc + Vec3::Y * PIVOT_Y;
    let vessel = g.add(Job::Vessel { pivot, h, len, tilt, launch_tilt: PI / 2.0 - elev }, None);
    g.add(Job::Shield { r: rs, dish }, Some(vessel));
    // the payload: the habitat (the biggest), then uneven pods round the spine, tucked up under the shield; the
    // outer ones are shorter, which makes the taper to the stern; some are round tanks hung lower
    let n_pod = r.int(4, 6);
    let phi0 = r.range(0.0, TAU);
    for i in 0..n_pod {
        let habitat = i == 0;
        let pr = if habitat { rs * r.range(0.32, 0.38) } else { rs * r.range(0.13, 0.25) };
        let phi = phi0 + TAU * i as f32 / n_pod as f32 + r.range(-0.4, 0.4);
        let off = rs * 0.22 + pr * r.range(0.6, 0.95);
        let under = len - shield_back(rs, off) + pr * 0.2;
        let tank = !habitat && r.f() < 0.35;
        let (d0, d1) = if tank {
            let d1 = r.range(len * 0.5, under);
            (d1 - pr * 2.3, d1)
        } else {
            let span = if habitat { len * r.range(0.62, 0.76) } else { len * r.range(0.4, 0.7) * (1.0 - off / rs * 0.4) };
            (under - span, under)
        };
        g.add(Job::Pod { phi, off, r: pr, d0: d0.max(len * 0.14), d1, habitat }, Some(vessel));
    }
    // landing legs, folded between the pods, unevenly spaced
    let n_leg = r.int(3, 4);
    for i in 0..n_leg {
        let phi = phi0 + TAU * (i as f32 + 0.5) / n_leg as f32 + r.range(-0.3, 0.3);
        g.add(Job::Leg { phi }, Some(vessel));
    }
    g.add(Job::Sled, Some(vessel));
    let cradle = g.add(Job::Cradle { arm }, Some(vessel));
    g.add(Job::Pit { back: pit.back, fwd: pit.fwd }, Some(cradle));
    g.add(Job::Bowl, Some(vessel));
    let f = Frame3::of(&g);

    // 2. what serves it. The tunnel: on the full-tilt line through the trunnions
    let t_h = bowl.hit(pc, h);
    let mouth = pivot + h * t_h + Vec3::Y * (t_h * elev.tan());
    let dir = (h * elev.cos() + Vec3::Y * elev.sin()).normalize();
    let tunnel = g.add(Job::Tunnel { mouth, dir, r: br }, Some(vessel));
    // its coils: spaced by load, closer near the mouth where the push is hardest; inside the ship
    let mut d = r.range(3.0, 9.0);
    loop {
        let l = r.range(5.0, 10.0);
        if mouth.y + (d + l) * dir.y > ROOF - 5.0 {
            break;
        }
        g.add(Job::Coil { d, l }, Some(tunnel));
        d += r.range(12.0, 42.0) * (1.0 + d / 220.0);
    }
    // the control balcony: on the wall far enough from the vehicle to see all of it, clear of the bore
    let sc = pc + h * ((len - STERN) * tilt.sin());
    let th_mouth = bowl.theta(mouth);
    let spots: Vec<f32> = (0..12).map(|_| r.range(0.0, 360.0)).collect();
    let th_b = spots
        .into_iter()
        .filter(|th| ((th - th_mouth + 180.0).rem_euclid(360.0) - 180.0).abs() > 70.0)
        .map(|th| {
            let at = bowl.at(th, 1.0, 0.0);
            let (to_v, to_m) = ((at - sc).with_y(0.0).length(), (at - mouth).with_y(0.0).length());
            (to_v + 0.5 * to_m + r.range(0.0, 60.0), th)
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
        .map(|(_, th)| th)
        .unwrap_or(th_mouth + 180.0);
    let y_b = r.range(70.0, 105.0);
    let balcony = g.add(Job::Balcony { th: th_b, y: y_b }, Some(vessel));
    // loading terraces: one stretch of wall to one side of the balcony (towards the tunnel or away from it),
    // stepping down to the loading level, stopping short of the bore
    let th_m = bowl.theta(mouth);
    let half_w = (br + 10.0) * 1.15 / bowl.radius(th_m) * 180.0 / PI;
    let room = |sgn: f32| (sgn * (th_m - sgn * (half_w + 14.0) - (th_b + sgn * 24.0))).rem_euclid(360.0);
    let mut sgn = r.sign();
    if room(sgn) < 72.0 {
        sgn = -sgn;
    }
    let span = r.range(68.0, 104.0).min(room(sgn) - 4.0);
    let th_s = th_b + sgn * 24.0;
    // the loading level: where the loading port sits on the payload
    let (a_y, base_y) = (f.a.y, f.base.y);
    let d_load = ((r.range(-42.0, -16.0) - base_y) / a_y).clamp(len * 0.35, len * 0.75);
    let y_load = base_y + d_load * a_y;
    let n_t = r.int(3, 5) as usize;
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
        let wall = bowl.at(centre, 1.0, 0.0);
        let depth = if bottom {
            // reach towards the cradle, stopping clear of the well
            let v = wall - pc;
            (v.length() - pit.edge(v.normalize()) - 22.0).max(40.0)
        } else {
            // staging room for the module, clear of the shield
            let want = 2.0 * mod_r * 1.5 + r.range(6.0, 16.0) + i as f32 * 6.0;
            want.min((wall - sc).length() - rs - 16.0).max(22.0)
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
        y = if bottom { y_load } else { y - (y_top - y_load) * weights[i] };
    }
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

    // ports on the payload; the loading port faces the loading terrace, at its level
    let n_p = r.int(2, 4) as usize;
    let load_t = *terraces.last().unwrap();
    let Job::Terrace { th0, th1, depth, .. } = g.parts[load_t].job else { unreachable!() };
    let tip = bowl.at((th0 + th1) * 0.5, 1.0 - depth / bowl.radius((th0 + th1) * 0.5), y_load);
    let mut phis = vec![f.facing(tip, d_load)];
    let port = g.add(Job::Port { d: d_load, phi: phis[0], loading: true, pod: r.range(6.0, 11.0) }, Some(vessel));
    let mut ports = vec![(port, tip)];
    for _ in 1..n_p {
        let d = len * r.range(0.3, 0.75);
        let mut phi = r.range(0.0, TAU);
        for _ in 0..20 {
            if phis.iter().all(|p| ((phi - p + PI).rem_euclid(TAU) - PI).abs() > 0.9) {
                break;
            }
            phi = r.range(0.0, TAU);
        }
        phis.push(phi);
        let pod = r.range(6.0, 12.0);
        let port = g.add(Job::Port { d, phi, loading: false, pod }, Some(vessel));
        // its pylon: out on the floor in the port's direction, clear of the well, inside the bowl
        let out = flat(f.round(phi));
        let base = Vec3::new(f.axis(d).x, 0.0, f.axis(d).z);
        let mut dist = f.env(d, phi) + pod + 12.0;
        while pit.inside(base + out * dist) && dist < 400.0 {
            dist += 4.0;
        }
        dist += r.range(8.0, 35.0);
        while bowl.k(base + out * dist) > 0.88 && dist > 20.0 {
            dist -= 4.0;
        }
        // bend the pylon off the port's line a little, so the gantry is an arc
        let side = out.cross(Vec3::Y) * r.range(-30.0, 30.0);
        ports.push((port, base + out * dist + side));
    }
    for (port, at) in ports {
        let Job::Port { d, phi, loading, pod } = g.parts[port].job else { unreachable!() };
        let to = f.surface(d, phi, pod + 1.5);
        let pylon_at = if loading { at } else { Vec3::new(at.x, to.y, at.z) };
        let floor = if loading { y_load } else if pit.inside(pylon_at) { FLOOR } else { BAY };
        let foot = Vec3::new(pylon_at.x, floor, pylon_at.z);
        let pylon = g.add(Job::Pylon { foot, top: to.y }, Some(port));
        let from = Vec3::new(pylon_at.x, to.y, pylon_at.z);
        let mid = from.lerp(to, 0.5);
        let bow = (to - from).cross(Vec3::Y).normalize_or_zero() * r.range(-0.22, 0.22) * from.distance(to);
        g.add(Job::Gantry { from, to, bow: mid + bow }, Some(pylon));
    }

    // 3. structure: the ship's frames that cross this bay
    for z in STATIONS {
        if bowl.k(Vec3::new(bowl.c.x, 0.0, z)) < 0.85 {
            g.add(Job::Frame { z }, None);
        }
    }
    Plan { g, bowl, pit, vessel, tunnel, terraces, balcony }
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
            State::Swung(r.range(28.0, 80.0).to_radians() * r.sign())
        };
    }
    // coils: many dead; one fell out of the bore (not the first)
    let coils = g.find(|j| matches!(j, Job::Coil { .. }));
    for (k, &i) in coils.iter().enumerate() {
        if k > 0 && r.f() < 0.55 {
            g.parts[i].state = State::Dead;
        }
    }
    if coils.len() > 1 {
        let fell = coils[r.int(1, (coils.len() as u32 - 1).min(4)) as usize];
        g.parts[fell].state = State::Fallen;
    }
    // the vehicle: one landing leg sagged out of its stowage; one pod taken (not one a port serves)
    let legs = g.find(|j| matches!(j, Job::Leg { .. }));
    let sag = legs[r.int(0, legs.len() as u32 - 1) as usize];
    g.parts[sag].state = State::Swung(r.range(0.22, 0.45));
    let ports: Vec<f32> = g.parts.iter().filter_map(|p| if let Job::Port { phi, .. } = p.job { Some(phi) } else { None }).collect();
    let free: Vec<usize> = g
        .find(|j| matches!(j, Job::Pod { habitat: false, .. }))
        .into_iter()
        .filter(|&i| {
            let Job::Pod { phi, .. } = g.parts[i].job else { return false };
            ports.iter().all(|p| ((phi - p + PI).rem_euclid(TAU) - PI).abs() > 0.8)
        })
        .collect();
    if !free.is_empty() {
        g.parts[free[r.int(0, free.len() as u32 - 1) as usize]].state = State::Gone;
    }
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
            let job = Job::Shack { c, sx: r.range(3.0, 9.0), sz: r.range(3.0, 7.0), h: r.range(2.8, 7.5), yaw: r.range(0.0, PI) };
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
    // the shield's bites and missing plates are drawn from this seed too, when it is built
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

/// A box: centre and three half-axes.
fn cuboid(t: &mut Tris, c: Vec3, x: Vec3, y: Vec3, z: Vec3) {
    let ring = |s: f32| vec![c + z * s - x - y, c + z * s + x - y, c + z * s + x + y, c + z * s - x + y];
    t.loft(&[ring(-1.0), ring(1.0)], true);
}

/// A square-section beam from a to b, its width along `side` (as far as it is across the beam).
fn beam(t: &mut Tris, a: Vec3, b: Vec3, side: Vec3, w: f32, h: f32) {
    let z = (b - a) * 0.5;
    let x = side.reject_from(z).normalize() * w;
    let y = z.cross(x).normalize() * h;
    cuboid(t, (a + b) * 0.5, x, y, z);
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
    let Job::Vessel { pivot, h, len, .. } = g.parts[p.vessel].job else { unreachable!() };
    let f = Frame3::of(g);
    let pc = Vec3::new(pivot.x, 0.0, pivot.z);
    let mut r = Rng(seed ^ 0xA11CE);
    let mut hatch = f.axis(len * 0.5);

    for part in &g.parts {
        match part.job {
            Job::Bowl => {
                // the wall, with the tunnel's bore cut through it
                let Job::Tunnel { mouth, r: br, dir } = g.parts[p.tunnel].job else { unreachable!() };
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
                // the bay floor from the well's rim to the wall
                let t = b.t(Kind::Floor);
                let ring: Vec<(Vec3, Vec3)> = (0..=120)
                    .map(|k| {
                        let a = TAU * k as f32 / 120.0;
                        let d = Vec3::new(a.cos(), 0.0, a.sin());
                        (pc + d * p.pit.edge(d) + Vec3::Y * BAY, pc + d * (bowl.hit(pc, d) + 4.0) + Vec3::Y * BAY)
                    })
                    .collect();
                for w in ring.windows(2) {
                    t.quad(w[0].0, w[0].1, w[1].1, w[1].0);
                }
            }
            Job::Pit { back, fwd } => {
                let pit = Pit { c: pc, h, back, fwd };
                sweep(b.t(Kind::Wall), &pit.ring(120), false, |_| {
                    vec![v2(0.0, FLOOR), v2(-6.0, FLOOR), v2(-6.0, BAY), v2(0.0, BAY)]
                });
            }
            Job::Vessel { .. } => {
                // the payload's spine, from the stern up into the shield's back
                let top = len - f.back(0.0) + 1.0;
                spindle(b.t(Kind::Vessel), f.axis(0.0), f.a, top, 6, 10, |s| f.spine(s * top));
            }
            Job::Shield { r: rs, dish } => {
                // a blunt dish facing along the launch line: scorched face, shoulder, a shallow cone at the back
                let n = 72usize;
                let c = f.axis(len);
                let mut prof: Vec<(f32, f32)> =
                    [0.0f32, 0.2, 0.4, 0.58, 0.74, 0.87].iter().map(|&q| (q, dish * (1.0 - q * q))).collect();
                let face = prof.len();
                prof.extend([(0.96, dish * 0.07), (1.0, -1.0), (1.0, -6.5), (0.97, -9.0)]);
                prof.extend([0.85f32, 0.6, 0.35, 0.12, 0.0].iter().map(|&q| (q, -f.back(q * rs))));
                // bites out of the rim, ragged: where it was struck, or stripped for metal
                let bites: Vec<(f32, f32, f32)> =
                    (0..r.int(2, 3)).map(|_| (r.range(0.0, TAU), r.range(0.22, 0.45), r.range(0.11, 0.22))).collect();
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
                    .map(|&(q, z)| {
                        (0..n).map(|j| c + f.a * z + f.round(TAU * j as f32 / n as f32) * (q * rs).min(edge(j))).collect()
                    })
                    .collect();
                // plates off the face, the lighter structure behind showing
                let holes: Vec<(usize, usize, usize)> = (0..r.int(2, 4))
                    .map(|_| (r.int(1, 3) as usize, r.int(0, n as u32 - 1) as usize, r.int(4, 8) as usize))
                    .collect();
                let hole = |l: usize, j: usize| holes.iter().any(|&(l0, j0, w)| l >= l0 && l < l0 + 2 && (j + n - j0) % n < w);
                for l in 0..rings.len() - 1 {
                    let front = l < face;
                    for j in 0..n {
                        let k = (j + 1) % n;
                        let q = [rings[l][j], rings[l][k], rings[l + 1][k], rings[l + 1][j]];
                        if front && hole(l, j) {
                            let q = q.map(|v| v - f.a * 3.5);
                            b.t(Kind::Mid).quad(q[0], q[1], q[2], q[3]);
                            continue;
                        }
                        b.t(if front { Kind::Scorch } else { Kind::Vessel }).quad(q[0], q[1], q[2], q[3]);
                    }
                }
                // the ribs those holes show
                for &(l0, j0, w) in &holes {
                    for jj in [j0, j0 + w / 2, j0 + w] {
                        let phi = TAU * (jj % n) as f32 / n as f32;
                        let (q0, q1) = (prof[l0].0 * rs - 2.0, prof[(l0 + 2).min(face - 1)].0 * rs + 2.0);
                        let z = |q: f32| dish * (1.0 - (q / rs).powi(2)) - 2.2;
                        let (a0, a1) = (c + f.a * z(q0) + f.round(phi) * q0, c + f.a * z(q1) + f.round(phi) * q1);
                        beam(b.t(Kind::Mid), a0, a1, f.round(phi + PI / 2.0), 1.2, 1.6);
                    }
                }
            }
            Job::Pod { phi, off, r: pr, d0, d1, habitat } => {
                let l = d1 - d0;
                let rad = f.round(phi);
                if part.state == State::Gone {
                    // taken: only its mounting brackets on the spine are left
                    for d in [d0 + l * 0.2, d1 - l * 0.2] {
                        let sp = f.spine(d);
                        let reach = (off - sp).max(4.0);
                        cuboid(
                            b.t(Kind::Mid),
                            f.axis(d) + rad * (sp + reach * 0.5),
                            rad * (reach * 0.5 + 1.0),
                            f.round(phi + PI / 2.0) * 3.0,
                            f.a * 2.5,
                        );
                    }
                    continue;
                }
                let c0 = f.axis(d0) + rad * off;
                let (levels, n) = (12usize, 10usize);
                let rings: Vec<Vec<Vec3>> = (0..=levels)
                    .map(|i| {
                        let s = i as f32 / levels as f32;
                        circle(c0 + f.a * (s * l), f.u, f.w, pr * pod_profile(s).max(0.02), n)
                    })
                    .collect();
                // plates missing on the habitat, facing out, the core behind them
                let j0 = ((phi / TAU * n as f32).round() as i32 - 1).rem_euclid(n as i32) as usize;
                let (l0, l1) = if habitat {
                    let l0 = r.int(3, 6) as usize;
                    (l0, l0 + 3)
                } else {
                    (0, 0)
                };
                for i in 0..levels {
                    for j in 0..n {
                        if (l0..l1).contains(&i) && (j + n - j0) % n < 3 {
                            continue;
                        }
                        let k = (j + 1) % n;
                        b.t(Kind::Vessel).quad(rings[i][j], rings[i][k], rings[i + 1][k], rings[i + 1][j]);
                    }
                }
                if habitat {
                    let s0 = (l0 - 1) as f32 / levels as f32;
                    let s1 = (l1 + 1) as f32 / levels as f32;
                    spindle(b.t(Kind::Mid), c0 + f.a * (s0 * l), f.a, (s1 - s0) * l, 2, 10, |_| pr * 0.72);
                    for i in l0..=l1 {
                        let cc = c0 + f.a * (i as f32 / levels as f32 * l);
                        annulus(b.t(Kind::Mid), cc - f.a * 0.8, cc + f.a * 0.8, pr * 0.93, pr * 0.8, 10);
                    }
                }
            }
            Job::Leg { phi } => {
                // folded: hinged under the shield's rim, strut down the payload, the foot pad against it
                let rad = f.round(phi);
                let tan = f.round(phi + PI / 2.0);
                let rs = f.rs;
                let hinge = f.axis(len - f.back(rs * 0.74)) + rad * (rs * 0.74);
                let d_foot = len * 0.24;
                let mut foot = f.axis(d_foot) + rad * (f.env(d_foot, phi) + 5.0);
                if let State::Swung(ang) = part.state {
                    foot = hinge + Quat::from_axis_angle(rad.cross(f.a).normalize(), ang) * (foot - hinge);
                }
                let knee = hinge.lerp(foot, 0.45) + rad * 6.0;
                cuboid(b.t(Kind::Vessel), hinge - f.a * 3.0, rad * 5.0, tan * 5.0, f.a * 3.0);
                beam(b.t(Kind::Vessel), hinge, knee, tan, 2.6, 2.0);
                beam(b.t(Kind::Vessel), knee, foot, tan, 2.2, 1.8);
                cuboid(b.t(Kind::Vessel), foot, rad * 1.6, tan * 7.0, f.a * 6.0);
                // the stowage latch it pulled out of
                if part.state != State::Working {
                    cuboid(b.t(Kind::Mid), f.axis(d_foot) + rad * f.env(d_foot, phi), rad * 1.5, tan * 3.0, f.a * 2.0);
                }
            }
            Job::Sled => {
                // the stern: a thrust plate the launcher's sled pushes on, a socket, the lugs it locks to
                let sr = f.spine(0.0);
                annulus(b.t(Kind::Vessel), f.axis(-3.0), f.axis(4.0), sr * 1.5, sr * 0.4, 12);
                spindle(b.t(Kind::Mid), f.axis(-15.0), f.a, 13.0, 2, 8, |s| lerp(4.0, 6.5, s));
                let n = r.int(3, 4);
                let a0 = r.range(0.0, TAU);
                for k in 0..n {
                    let phi = a0 + TAU * k as f32 / n as f32 + r.range(-0.3, 0.3);
                    let rad = f.round(phi);
                    cuboid(b.t(Kind::Mid), f.axis(-7.0) + rad * (sr * 1.15), rad * 3.5, f.round(phi + PI / 2.0) * 2.5, f.a * 5.0);
                }
            }
            Job::Port { d, phi, pod, loading } => {
                // a boxy service housing on the payload; the hatch outline on the docked one only
                let rad = f.round(phi);
                let e = f.env(d, phi);
                cuboid(b.t(Kind::Vessel), f.axis(d) + rad * (e + pod * 0.5 - 2.0), rad * (pod * 0.5 + 2.0), f.round(phi + PI / 2.0) * 6.5, f.a * 8.0);
                if !loading {
                    continue;
                }
                let hp = f.axis(d) + rad * (e + pod + 0.3);
                let (hw, hh) = (f.round(phi + PI / 2.0) * 4.0, f.a * 6.0);
                let outline = [hp - hw - hh, hp + hw - hh, hp + hw + hh, hp - hw + hh, hp - hw - hh];
                glow_line(b.t(Kind::Glow), &outline, 0.6);
                hatch = hp;
            }
            Job::Cradle { arm } => {
                let collar = f.axis(STERN);
                let cr = f.spine(STERN);
                annulus(b.t(Kind::Vessel), collar - f.a * 7.0, collar + f.a * 7.0, cr + 7.0, cr - 2.0, 20);
                let q = f.u;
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
                // the arms from the yoke's ends in to the collar
                for side in [1.0f32, -1.0] {
                    beam(b.t(Kind::Vessel), pivot + q * (arm * side), collar + q * ((cr + 6.0) * side), f.a, 6.0, 5.0);
                }
                for (side, drive) in [(1.0f32, true), (-1.0, false)] {
                    let at = pivot + q * (arm * side);
                    annulus(b.t(Kind::Vessel), at - q * (14.0 * side), at + q * (8.0 * side), 9.0, 0.5, 16);
                    let foot = Vec3::new(at.x, FLOOR, at.z);
                    spindle(b.t(Kind::Vessel), foot, Vec3::Y, at.y - FLOOR - 10.0, 3, 10, |s| lerp(16.0, 10.0, s));
                    if drive {
                        spindle(b.t(Kind::Vessel), at + q * 8.0, q, 16.0, 4, 18, |s| 20.0 - 6.0 * (2.0 * s - 1.0).powi(2));
                    }
                }
            }
            Job::Tunnel { mouth, dir, r: br } => {
                // the liner: from where each of its lines meets the wall, up to the roof (outside the room, so
                // hidden in the plan)
                let reach = (ROOF - mouth.y) / dir.y;
                let hp = flat(dir);
                let (cu, cw) = basis(dir);
                let n = 48;
                let lines: Vec<(Vec3, f32)> = circle(mouth, cu, cw, br + 4.0, n)
                    .into_iter()
                    .map(|q| (q, bowl.hit(q, hp) / hp.dot(dir)))
                    .collect();
                let rings: Vec<Vec<Vec3>> = (0..=12)
                    .map(|i| lines.iter().map(|&(q, t0)| q + dir * lerp(t0, reach, i as f32 / 12.0)).collect())
                    .collect();
                b.t(Kind::Roof).loft(&rings, false);
                annulus(b.t(Kind::Mid), mouth - dir * 16.0, mouth - dir * 4.0, br + 16.0, br - 2.0, 48);
            }
            Job::Coil { d, l } => {
                let Job::Tunnel { mouth, dir, r: br } = g.parts[part.serves.unwrap()].job else { unreachable!() };
                if part.state == State::Fallen {
                    // a broken arc of it, out of the mouth and down onto the bay floor along the wall under it
                    let hp = flat(dir);
                    let foot = Vec3::new(mouth.x, BAY, mouth.z);
                    let c = foot + hp * (br * 0.5);
                    let side = hp.cross(Vec3::Y);
                    let arc: Vec<Vec3> = (0..=16)
                        .map(|k| {
                            let a = lerp(-0.75, 0.55, k as f32 / 16.0);
                            c + (-hp * a.cos() + side * a.sin()) * br
                        })
                        .collect();
                    sweep(b.t(Kind::Vessel), &arc, true, |s| {
                        let lift = 2.0 + 10.0 * s * s;
                        vec![v2(-4.5, lift), v2(4.5, lift), v2(4.5, lift + l), v2(-4.5, lift + l)]
                    });
                    continue;
                }
                let c = mouth + dir * d;
                annulus(b.t(Kind::Bore), c, c + dir * l, br - 0.5, br - 9.0, 48);
                if part.state == State::Working {
                    let (cu, cw) = basis(dir);
                    let mut lp = circle(c + dir * (l * 0.5), cu, cw, br - 9.4, 48);
                    lp.push(lp[0]);
                    glow_line(b.t(Kind::BoreGlow), &lp, 1.1);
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
                        let out = flat(kt - knuckle);
                        let hang = knuckle + out * (reach * 0.3) - Vec3::Y * (reach * 0.95).min(knuckle.y - BAY - 2.0);
                        walk(&mut b, &[knuckle + out * 1.5 - Vec3::Y * 1.5, knuckle.lerp(hang, 0.5) + out * 6.0, hang], 7.0, 3.0);
                    }
                    _ => {}
                }
            }
            Job::Balcony { th, y } => {
                // cantilevered control gallery facing the vehicle, a canopy on uneven slanted fins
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
                if y - BAY < 40.0 {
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
                        let out = -flat(c - bowl.c);
                        (c + out * mr * 1.4 - Vec3::Y * mr * 0.3, (axis * 0.75 + out * 0.4 - Vec3::Y * 0.5).normalize())
                    }
                    _ => (c, axis),
                };
                spindle(b.t(Kind::Mid), c - axis * (ml * 0.5), axis, ml, 12, 16, |s| mr * (PI * s).sin().max(0.0).powf(0.3));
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
                // lands on whatever is under it: terrace, bay floor or the well's bottom
                let mut y = if p.pit.inside(c) { FLOOR } else { BAY };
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

// ------------------------------------------------------------------------------------------------- views

/// Where points land in a perspective view (16:9, vertical fov in degrees): how much of the frame's height they
/// span (1 = all of it), how far the furthest is from the centre (1 = the frame's edge), and whether all are in front.
fn framing(eye: Vec3, to: Vec3, fov: f32, pts: &[Vec3]) -> (f32, f32, bool) {
    let fwd = (to - eye).normalize();
    let right = fwd.cross(Vec3::Y).normalize();
    let up = right.cross(fwd);
    let ty = (fov.to_radians() * 0.5).tan();
    let tx = ty * 16.0 / 9.0;
    let (mut lo, mut hi, mut edge, mut front) = (f32::MAX, f32::MIN, 0.0f32, true);
    for &p in pts {
        let v = p - eye;
        let z = v.dot(fwd);
        if z < 1.0 {
            front = false;
            continue;
        }
        let (x, y) = (v.dot(right) / z / tx, v.dot(up) / z / ty);
        lo = lo.min(y);
        hi = hi.max(y);
        edge = edge.max(x.abs()).max(y.abs());
    }
    ((hi - lo) * 0.5, edge, front)
}

// ------------------------------------------------------------------------------------------------- the layout

/// The launch bay for a seed: the part graph placed, aged, built; the four views found from it.
pub fn launch_bay(seed: u32) -> Layout {
    let mut plan = place(seed);
    history(&mut plan, seed);
    let (b, f, hatch) = build(&plan, seed);
    let g = &plan.g;
    let bowl = plan.bowl;
    let Job::Balcony { th: th_b, y: y_b } = g.parts[plan.balcony].job else { unreachable!() };
    let Job::Tunnel { mouth, .. } = g.parts[plan.tunnel].job else { unreachable!() };
    let Job::Vessel { h, len, tilt, launch_tilt, .. } = g.parts[plan.vessel].job else { unreachable!() };
    let outline = f.outline();
    let vc = outline.iter().copied().sum::<Vec3>() / outline.len() as f32;
    // the terraces: their lips (the layers a view can look across) and the loading terrace's tip
    let lip = |t: usize, s: f32, inset: f32| {
        let Job::Terrace { th0, th1, y, depth } = g.parts[t].job else { unreachable!() };
        let th = lerp(th0, th1, s);
        let wd = lobe(s, depth * 0.25, depth, 0.5, depth * 0.3);
        bowl.at(th, 0.995 - (wd - inset) / bowl.radius(th), y)
    };
    let load = *plan.terraces.last().unwrap();
    let down = lip(load, 0.5, 0.0);
    let tc = plan.terraces.iter().map(|&t| lip(t, 0.5, 0.0)).sum::<Vec3>() / plan.terraces.len() as f32;
    // what a view can have in front of the vehicle: terrace lips, staged modules, gantries, shacks
    let mut layers: Vec<Vec3> = plan.terraces.iter().flat_map(|&t| [lip(t, 0.25, 0.0), lip(t, 0.75, 0.0)]).collect();
    for p in &g.parts {
        match p.job {
            Job::Module { c, .. } if p.state != State::Gone => layers.push(c),
            Job::Gantry { from, to, .. } => layers.push(from.lerp(to, 0.5)),
            Job::Shack { c, .. } => layers.push(c),
            _ => {}
        }
    }

    // start: the figure at the balcony's lip. The view runs out to the vehicle with the terraces falling away
    // below; the eye stands off to the figure's side and a little back and up, so the figure is small at the
    // frame's edge (on the side away from the terraces) and the gallery floor mostly drops out of the bottom
    let start = bowl.at(th_b + 1.5, 0.995 - 16.2 / bowl.radius(th_b), y_b);
    let aim = vc.lerp(down, 0.3);
    let v = flat(aim - start);
    let right = v.cross(Vec3::Y);
    let ang = 37f32.to_radians();
    let eye_at = |s: f32| start - (v * ang.cos() + right * (s * ang.sin())) * 12.0 + Vec3::Y * 6.5;
    // the eye on the figure's left puts the figure on the frame's right
    let mut s = if (tc - start).dot(right) > 0.0 { 1.0 } else { -1.0 };
    if bowl.k(eye_at(s)) > 0.98 {
        s = -s;
    }
    let start_eye = eye_at(s);
    let dist = flat(aim - start_eye).length().max(1.0);
    let drop = (start_eye.y - aim.y).min(dist * 0.3);
    let start_to = start_eye + flat(aim - start_eye) * dist - Vec3::Y * drop;

    // wide: high on the wall, looking across the launch line at the vehicle, with the mouth and terraces in frame
    let wide_y = y_b + 70.0;
    let wide_to = {
        let t = vc * 0.55 + mouth * 0.2 + tc * 0.25;
        Vec3::new(t.x, lerp(t.y, BAY, 0.2), t.z)
    };
    let mut wide = (f32::MIN, bowl.at(th_b, 0.93, wide_y));
    for k in 0..72 {
        let eye = bowl.at(k as f32 * 5.0, 0.93, wide_y);
        if Vec3::new(eye.x - mouth.x, 0.0, eye.z - mouth.z).length() < f.rs + 150.0 {
            continue;
        }
        let (fv, ev, ok) = framing(eye, wide_to, 68.0, &outline);
        if !ok || ev > 0.85 {
            continue;
        }
        let (_, em, okm) = framing(eye, wide_to, 68.0, &[mouth]);
        let (_, et, okt) = framing(eye, wide_to, 68.0, &[tc]);
        let across = flat(vc - eye).dot(h).abs();
        let score = -(fv - 0.32).abs() * 10.0
            + if okm && em < 0.9 { 2.0 } else { 0.0 }
            + if okt && et < 0.9 { 1.0 } else { 0.0 }
            - across * 1.5;
        if score > wide.0 {
            wide = (score, eye);
        }
    }

    // ref: high on a terrace's edge, looking across the lower terraces (and what stands on them) to the vehicle,
    // which fills about half the frame's height; the mouth beside it if it fits
    let mut cands = Vec::new();
    for &t in &plan.terraces {
        for k in 0..=8 {
            for up in [2.0, 14.0] {
                cands.push(lip(t, k as f32 / 8.0, 1.5) + Vec3::Y * up);
            }
        }
    }
    // what could block the view from a spot: staged modules and shacks (as spheres)
    let blockers: Vec<(Vec3, f32)> = g
        .parts
        .iter()
        .filter_map(|p| match p.job {
            Job::Module { c, r, len, .. } if p.state != State::Gone => Some((c, r.max(len * 0.5) + 4.0)),
            Job::Shack { c, sx, sz, .. } => Some((c, sx.max(sz) + 3.0)),
            _ => None,
        })
        .collect();
    let clear = |eye: Vec3, to: Vec3| {
        blockers.iter().all(|&(c, r)| {
            let d = to - eye;
            let t = ((c - eye).dot(d) / d.length_squared()).clamp(0.0, 1.0);
            (eye + d * t).distance(c) > r
        })
    };
    // a spot under another terrace or the balcony sees only their undersides
    let overhung = |eye: Vec3| {
        let th = bowl.theta(eye);
        let inn = (1.0 - bowl.k(eye)) * bowl.radius(th);
        let mut over: Vec<(f32, f32, f32, f32)> = plan
            .terraces
            .iter()
            .map(|&t| match g.parts[t].job {
                Job::Terrace { th0, th1, y, depth } => (th0, th1, y, depth),
                _ => unreachable!(),
            })
            .collect();
        over.push((th_b - 15.0, th_b + 15.0, y_b + 23.0, 20.0));
        over.iter().any(|&(th0, th1, y, depth)| {
            let inside = (th - th0).rem_euclid(360.0) <= (th1 - th0).rem_euclid(360.0);
            inside && y > eye.y + 1.0 && inn < depth + 6.0
        })
    };
    let mut best = (f32::MIN, cands[0], vc, 60.0);
    for &eye in &cands {
        let dv = eye.distance(vc);
        if !clear(eye, vc) || !clear(eye, f.axis(f.len)) || overhung(eye) {
            continue;
        }
        // high spots look down across more layers
        let height = ((eye.y - f.axis(f.len).y) / 30.0).clamp(-2.0, 1.5);
        for to in [vc, vc.lerp(mouth, 0.15), vc.lerp(hatch, 0.25)] {
            for fov in [55.0f32, 62.0, 70.0] {
                let (fv, ev, ok) = framing(eye, to, fov, &outline);
                if !ok || ev > 0.92 {
                    continue;
                }
                let (_, em, okm) = framing(eye, to, fov, &[mouth]);
                let n_layers = layers
                    .iter()
                    .filter(|&&q| {
                        let (_, e, ok) = framing(eye, to, fov, &[q]);
                        ok && e < 0.95 && q.y < eye.y - 3.0 && eye.distance(q) > 25.0 && eye.distance(q) < dv - 25.0
                    })
                    .count()
                    .min(5);
                let score = -(fv - 0.5).abs() * 12.0 + if okm && em < 0.95 { 1.5 } else { 0.0 } + n_layers as f32 * 0.5
                    - (fov - 55.0) / 15.0 * 0.4
                    + height;
                if score > best.0 {
                    best = (score, eye, to, fov);
                }
            }
        }
    }

    // plan: north up, framed on the room
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for k in 0..72 {
        let p = bowl.at(k as f32 * 5.0, 1.0, 0.0);
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let pcen = (lo + hi) * 0.5;
    let ph = (hi.z - lo.z).max((hi.x - lo.x) * 9.0 / 16.0) + 150.0;

    // the graph, for reading
    let mut notes = String::new();
    let Job::Shield { r: rs, .. } = g.parts[plan.vessel + 1].job else { unreachable!() };
    let _ = writeln!(
        notes,
        "launch bay, seed {seed}: {} parts; entry vehicle: shield {:.0} m across, stern to shield {len:.0} m, frozen at \
         {:.1} of {:.1} degrees; bowl {:.0} x {:.0} m; cradle {:.0} m off the middle; ref fov {:.0}",
        g.parts.len(),
        2.0 * rs,
        tilt.to_degrees(),
        launch_tilt.to_degrees(),
        2.0 * bowl.ra,
        2.0 * bowl.rb,
        plan.pit.c.length(),
        best.3
    );
    for (i, p) in g.parts.iter().enumerate() {
        let role = format!("{:?}", p.job);
        let role = role.split([' ', '{', '(']).next().unwrap_or("");
        let serves = p.serves.map(|s| format!("serves #{s}")).unwrap_or_default();
        let detail = match p.job {
            Job::Vessel { .. } | Job::Shield { .. } | Job::Pod { .. } | Job::Leg { .. } | Job::Tunnel { .. } => {
                format!("{:.1?}", p.job)
            }
            _ => String::new(),
        };
        let _ = writeln!(notes, "#{i:<3} {role:<9} {serves:<11} {:<12} {detail}", format!("{:?}", p.state));
    }
    Layout {
        parts: b.done(),
        start,
        start_to,
        start_eye: Some(start_eye),
        wide: (wide.1, wide_to),
        refv: (best.1, best.2),
        ref_fov: best.3,
        plan: (pcen, Vec3::NEG_Z, ph),
        sun: Vec3::new(-0.55, 1.0, 0.5),
        notes,
    }
}
