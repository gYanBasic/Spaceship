//! Layout D: the launch nave of the embassy's entry vehicle, generated from a graph of parts with jobs.
//!
//! The vehicle is not a rocket: a magnetic launcher throws it out of the ship, nearly sideways through the end wall
//! of a tall nave, so its job is to enter a planet's atmosphere and land the embassy. A huge blunt heat shield leads
//! and stands on its edge facing the bore; the payload (habitat, pods, folded landing legs) sits behind it and tapers
//! to a stern the launcher's sled pushes on.
//!
//! The graph has three layers, each part marked with its own:
//!   original: every part with its job, clean and purposeful, placed in the order the jobs depend on each other:
//!     1. the machine: the vehicle and its cradle, somewhere along the nave where its swing clears the walls;
//!     2. what serves it: the bore through the end wall on the launch line (coils, a collar, buttresses for the
//!        launch loads), the banks that feed the coils (flywheel stacks, superconducting loops) with their bus bars
//!        to the collar, coolant stacks for the coils' heat, gantry towers with service arms to the ports, the
//!        control balcony high on the far end, loading terraces climbing one long wall, ramps between;
//!     3. structure: the ship's hull frames, as ribs up the walls and over the roof at the ship's frame stations;
//!   decay: the launch froze when SOLUS turned, centuries ago; since then: arms frozen mid-swing, one collapsed; coils
//!     and banks dead but one; a stack toppled against another; a bus bar cut; bites out of the shield's rim and
//!     plates off its face; a pod gone, a leg sagging; a rib broken and fallen;
//!   adaptation: what the robots made of it since, in generations, each built on the last: a way into the vehicle
//!     (a cut opening and a bridge to it), and the seed's picks from: decks hung off the shield's back, a passage
//!     out through the bore, a foundry in a dead bank, scaffold decks pushed out from the terraces; dwellings on
//!     whatever is level. Adaptations are mid grey, thin and boxy; the original is pale and black.
//! Then every part is turned into big grey-box meshes, and the views are found from the parts.

use crate::geo::*;
use crate::layouts::{B, Kind, Layout, lerp, lobe, sheet, slab, v2};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use std::fmt::Write as _;

const FLOOR: f32 = -175.0;
const ROOF: f32 = 440.0;
/// the nave's floor
const BAY: f32 = -60.0;
/// how far the stern hangs behind the trunnions
const STERN: f32 = 10.0;
/// the ship's frame stations along its length (world z): the ship's spacing, whatever room they cross
const STATIONS: [f32; 11] = [-318.0, -262.0, -205.0, -131.0, -66.0, -9.0, 58.0, 113.0, 189.0, 247.0, 309.0];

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

fn plan_dist(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

// ------------------------------------------------------------------------------------------------- the graph

/// What a part is for, and the parameters its job sets.
#[derive(Clone, Debug)]
enum Job {
    // the machine
    /// lands the embassy on a planet: trunnion point, launch direction in plan, stern-to-shield length, frozen
    /// tilt and full launch tilt (both from upright)
    Vessel { pivot: Vec3, h: Vec3, len: f32, tilt: f32, launch_tilt: f32 },
    /// takes the heat of entry, leading: radius, how far the dish bulges forward
    Shield { r: f32, dish: f32 },
    /// a payload module behind the shield: angle round the axis, offset from it, radius, span along the axis
    Pod { phi: f32, off: f32, r: f32, d0: f32, d1: f32, habitat: bool },
    /// a landing leg folded against the payload: angle round the axis
    Leg { phi: f32 },
    /// the stern: thrust plate, socket and lugs the launcher's sled takes hold of
    Sled,
    /// holds the vehicle at the stern from below and behind, and swings it from upright to the launch tilt
    Cradle { arm: f32 },
    // what serves it
    /// the room: a tall hull space of the ship, long along the launch line
    Nave,
    /// the bore the vehicle launches through, on the full-tilt line through the trunnions, as wide as the shield
    Tunnel { mouth: Vec3, dir: Vec3, r: f32 },
    /// a launch coil at distance d along the bore, l long
    Coil { d: f32, l: f32 },
    /// stores the launch energy and feeds the coils: base centre, radius, height, flywheel stack or loop, plinth
    Bank { c: Vec3, r: f32, h: f32, flywheel: bool, plinth: f32 },
    /// carries a bank's charge to the bore collar: the side wall it runs along, its height there
    Feed { side: f32, y: f32 },
    /// takes the coils' heat out: base, radius, height
    Stack { c: Vec3, r: f32, h: f32 },
    /// a service port on the payload: distance along the axis, angle round it, how far its housing stands out
    Port { d: f32, phi: f32, loading: bool, pod: f32 },
    /// a gantry tower beside the vehicle carrying a service arm: foot, top
    Tower { foot: Vec3, top: f32 },
    /// a swinging service arm from its tower (or the loading terrace) to the port, in its docked pose
    Arm { from: Vec3, to: Vec3, bow: Vec3 },
    /// where the launch was run from: angle on the wall, height
    Balcony { th: f32, y: f32 },
    /// stages cargo: wall stretch (degrees), height, how deep it reaches
    Terrace { th0: f32, th1: f32, y: f32, depth: f32 },
    /// a cargo module for the vehicle: centre, axis, radius, length
    Module { c: Vec3, axis: Vec3, r: f32, len: f32 },
    /// freight ramp along the wall: from point to point
    Ramp { from: Vec3, to: Vec3 },
    /// a hull frame of the ship crossing the nave at station z
    Frame { z: f32 },
    // decay
    /// what fell
    Debris { c: Vec3, r: f32 },
    // adaptation
    /// a doorway cut into a pod's hull: distance along the axis, angle round it
    Opening { pod: usize, d: f32, phi: f32 },
    /// a walkway between two points, improvised
    Bridge { from: Vec3, to: Vec3, sag: f32 },
    /// a deck hung off the shield's back: height across the disc (w), lateral middle, half width, how far out
    Deck { v: f32, mid: f32, half: f32, out: f32 },
    /// a deck pushed out from a terrace's lip on posts: where along it, how far out, how wide
    Scaffold { s: f32, reach: f32, w: f32 },
    /// a doorway and ramp cut into a dead bank
    Foundry,
    /// a dwelling
    Shack { c: Vec3, sx: f32, sz: f32, h: f32, yaw: f32 },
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
}

/// Which layer of the place's story a part belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Layer {
    Original,
    Decay,
    /// built by the robots, in a generation (1 the oldest), for a use of theirs
    Adapt(u8, &'static str),
}

#[derive(Clone, Debug)]
struct Part {
    job: Job,
    serves: Option<usize>,
    state: State,
    layer: Layer,
}

struct Graph {
    parts: Vec<Part>,
}

impl Graph {
    fn add(&mut self, job: Job, serves: Option<usize>) -> usize {
        self.parts.push(Part { job, serves, state: State::Working, layer: Layer::Original });
        self.parts.len() - 1
    }
    fn decay(&mut self, job: Job, serves: Option<usize>) -> usize {
        let i = self.add(job, serves);
        self.parts[i].layer = Layer::Decay;
        self.parts[i].state = State::Fallen;
        i
    }
    fn adapt(&mut self, job: Job, serves: Option<usize>, generation: u8, used: &'static str) -> usize {
        let i = self.add(job, serves);
        self.parts[i].layer = Layer::Adapt(generation, used);
        i
    }
    fn find(&self, f: impl Fn(&Job) -> bool) -> Vec<usize> {
        (0..self.parts.len()).filter(|&i| f(&self.parts[i].job)).collect()
    }
}

/// The nave: a rounded rectangle in plan (a superellipse, exponent n), long along ax.
#[derive(Clone, Copy)]
struct Nave {
    c: Vec3,
    ax: Vec3,
    ay: Vec3,
    ra: f32,
    rb: f32,
    n: f32,
}

impl Nave {
    /// the point at angle th (degrees, a parameter round the wall) scaled by k, at height y; going up in th, left
    /// is out
    fn at(&self, th: f32, k: f32, y: f32) -> Vec3 {
        let (s, c) = th.to_radians().sin_cos();
        let e = 2.0 / self.n;
        self.c
            + self.ax * (self.ra * k * c.signum() * c.abs().powf(e))
            + self.ay * (self.rb * k * s.signum() * s.abs().powf(e))
            + Vec3::Y * y
    }
    fn local(&self, p: Vec3) -> (f32, f32) {
        let d = p - self.c;
        (d.dot(self.ax), d.dot(self.ay))
    }
    fn theta(&self, p: Vec3) -> f32 {
        let (x, z) = self.local(p);
        let e = self.n / 2.0;
        let (cx, sz) = (x.signum() * (x / self.ra).abs().powf(e), z.signum() * (z / self.rb).abs().powf(e));
        sz.atan2(cx).to_degrees()
    }
    fn k(&self, p: Vec3) -> f32 {
        let (x, z) = self.local(p);
        ((x / self.ra).abs().powf(self.n) + (z / self.rb).abs().powf(self.n)).powf(1.0 / self.n)
    }
    fn radius(&self, th: f32) -> f32 {
        (self.at(th, 1.0, 0.0) - self.c).length()
    }
    /// how far from p along plan direction d the wall is (the last crossing out)
    fn hit(&self, p: Vec3, d: Vec3) -> f32 {
        let d = flat(d);
        let inside = |t: f32| self.k(p + d * t) < 1.0;
        let mut t = 1600.0;
        while t > -1600.0 && !inside(t) {
            t -= 8.0;
        }
        if t <= -1600.0 {
            return 0.0;
        }
        let (mut a, mut b) = (t, t + 8.0);
        for _ in 0..20 {
            let m = (a + b) * 0.5;
            if inside(m) { a = m } else { b = m }
        }
        a
    }
    /// how many degrees of th make m metres of wall at th
    fn span(&self, th: f32, m: f32) -> f32 {
        m / (self.at(th + 0.5, 1.0, 0.0) - self.at(th - 0.5, 1.0, 0.0)).length().max(1e-3)
    }
    /// the wall's inward normal at th
    fn inward(&self, th: f32) -> Vec3 {
        let t = self.at(th + 0.3, 1.0, 0.0) - self.at(th - 0.3, 1.0, 0.0);
        let n = flat(Vec3::Y.cross(t));
        if n.dot(self.c - self.at(th, 1.0, 0.0)) < 0.0 { -n } else { n }
    }
    /// the point d metres in from the wall at th, at height y
    fn inset(&self, th: f32, d: f32, y: f32) -> Vec3 {
        self.at(th, 1.0, y) + self.inward(th) * d
    }
    /// how far in from the wall a point is (roughly)
    fn depth(&self, p: Vec3) -> f32 {
        (1.0 - self.k(p)) * self.radius(self.theta(p))
    }
    fn arc(&self, th0: f32, th1: f32, n: usize, d: impl Fn(f32) -> f32, y: impl Fn(f32) -> f32) -> Vec<Vec3> {
        (0..=n)
            .map(|i| {
                let s = i as f32 / n as f32;
                self.inset(lerp(th0, th1, s), d(s), y(s))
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
/// axis, w is up-ish when the vehicle lies near level), and what the payload envelope is made of.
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
    /// the shield's centre (its base plane on the axis)
    fn shield(&self) -> Vec3 {
        self.axis(self.len)
    }
    /// the points that frame the vehicle in a view: the shield's rim and face, the stern
    fn outline(&self) -> Vec<Vec3> {
        let mut v: Vec<Vec3> =
            (0..16).map(|k| self.shield() + self.round(TAU * k as f32 / 16.0) * self.rs).collect();
        v.push(self.axis(self.len + self.dish));
        v.push(self.axis(-STERN));
        v
    }
}

// ------------------------------------------------------------------------------------------------- original

struct Plan {
    g: Graph,
    nave: Nave,
    vessel: usize,
    tunnel: usize,
    terraces: Vec<usize>,
    balcony: usize,
    /// which long wall the terraces climb (along nave.ay)
    sgn: f32,
}

fn place(seed: u32) -> Plan {
    let mut r = Rng(seed.wrapping_mul(7919));
    let mut g = Graph { parts: Vec::new() };

    // 1. the machine. Entry sets the shield; the payload stack behind it is shorter than the shield is wide
    let rs = r.range(90.0, 100.0);
    let len = 2.0 * rs * r.range(0.58, 0.7);
    let dish = rs * r.range(0.24, 0.3);
    let br = rs + 6.0;
    // the nave: a hull space along the ship (or across it), its width set by the shield's clearance, tall
    let beta = if r.f() < 0.7 { PI / 2.0 } else { 0.0 } + r.range(-10.0, 10.0).to_radians();
    let ax = Vec3::new(beta.cos(), 0.0, beta.sin());
    let nave = Nave {
        c: Vec3::ZERO,
        ax,
        ay: ax.cross(Vec3::Y),
        ra: r.range(270.0, 330.0),
        rb: rs + r.range(30.0, 45.0),
        n: r.range(3.0, 4.5),
    };
    // the launch: nearly sideways, out through one end wall; the vehicle froze most of the way over
    let end = r.sign();
    let launch_tilt = r.range(70.0, 88.0).to_radians();
    let tilt = launch_tilt * r.range(0.82, 0.97);
    let elev = PI / 2.0 - launch_tilt;
    let h = Quat::from_rotation_y(r.range(-6.0, 6.0).to_radians()) * (ax * end);
    // the trunnions high enough that the shield's rim clears the floor all through the swing
    let low = |t: f32| (len - STERN) * t.cos() - rs * t.sin();
    let pivot_y0 = BAY + 12.0 - low(launch_tilt).min(low(0.0));
    // the cradle along the nave: where the bore is far enough ahead for the shield, the swing clears the walls,
    // and the bore's mouth fits in the end wall
    let mut found = Vec::new();
    for _ in 0..500 {
        let x = r.range(-0.65, 0.65) * nave.ra;
        let lat = r.range(-1.0, 1.0) * (nave.rb - rs - 20.0).max(0.0) * 0.6;
        let pc = nave.c + ax * x + nave.ay * lat;
        let t_h = nave.hit(pc, h);
        if t_h < len + dish + 60.0 || t_h > len + dish + 300.0 {
            continue;
        }
        let hh = (br + 12.0) / elev.cos();
        let pivot_y = pivot_y0.max(BAY + 8.0 + hh - t_h * elev.tan());
        if pivot_y + t_h * elev.tan() + hh > ROOF - 60.0 {
            continue;
        }
        let u = Vec3::Y.cross(h).normalize();
        let clear = [0.0, tilt, launch_tilt].iter().all(|&t| {
            let sc = pc + h * ((len - STERN) * t.sin());
            // upright the disc is flat (a circle in plan); tipped over it is a bar across the nave
            let reach = lerp(rs, 6.0, t.sin());
            (0..16).all(|k| {
                let a = TAU * k as f32 / 16.0;
                let p = sc + u * (rs * a.sin()) + h * (reach * a.cos());
                nave.k(p) < 0.97
            })
        });
        let behind = nave.k(pc - h * 70.0) < 0.92;
        if clear && behind {
            found.push((pc, pivot_y, t_h));
        }
    }
    let want = r.range(-0.45, 0.45) * nave.ra;
    let &(pc, pivot_y, t_h) = found
        .iter()
        .min_by(|a, b| {
            let d = |p: &(Vec3, f32, f32)| (nave.local(p.0).0 - want).abs();
            d(a).partial_cmp(&d(b)).unwrap()
        })
        .expect("no spot along the nave clears the cradle's swing");
    let pivot = pc + Vec3::Y * pivot_y;
    let vessel = g.add(Job::Vessel { pivot, h, len, tilt, launch_tilt }, None);
    g.add(Job::Shield { r: rs, dish }, Some(vessel));
    // which long wall the terraces climb, and the direction round the axis that faces it
    let sgn = r.sign();
    let side = nave.ay * sgn;
    // the payload: the habitat (the biggest, facing the terraces, so it can be loaded), then uneven pods round
    // the spine, tucked up behind the shield; the outer ones are shorter, which makes the taper to the stern
    let (u0, w0) = {
        let a = (h * tilt.sin() + Vec3::Y * tilt.cos()).normalize();
        let u = Vec3::Y.cross(h).normalize();
        (u, a.cross(u).normalize())
    };
    let phi_side = side.dot(w0).atan2(side.dot(u0));
    let n_pod = r.int(4, 6);
    let phi0 = phi_side + r.range(-0.5, 0.5);
    for i in 0..n_pod {
        let habitat = i == 0;
        let pr = if habitat { rs * r.range(0.32, 0.38) } else { rs * r.range(0.13, 0.25) };
        let phi = phi0 + TAU * i as f32 / n_pod as f32 + if habitat { 0.0 } else { r.range(-0.4, 0.4) };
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
    for i in 0..r.int(3, 4) {
        let phi = phi0 + TAU * (i as f32 + 0.5) / 4.0 + r.range(-0.3, 0.3);
        g.add(Job::Leg { phi }, Some(vessel));
    }
    g.add(Job::Sled, Some(vessel));
    g.add(Job::Cradle { arm: rs * 0.17 + 24.0 }, Some(vessel));
    g.add(Job::Nave, Some(vessel));
    let f = Frame3::of(&g);

    // 2. what serves it. The bore: on the full-tilt line through the trunnions
    let mouth = pivot + h * t_h + Vec3::Y * (t_h * elev.tan());
    let dir = (h * elev.cos() + Vec3::Y * elev.sin()).normalize();
    let tunnel = g.add(Job::Tunnel { mouth, dir, r: br }, Some(vessel));
    let mut d = r.range(6.0, 12.0);
    while d < 300.0 {
        g.add(Job::Coil { d, l: r.range(5.0, 10.0) }, Some(tunnel));
        d += r.range(14.0, 40.0) * (1.0 + d / 220.0);
    }
    // the nave's far end, behind the vehicle
    let far = nave.hit(pc, -h);
    let behind = |p: Vec3| -(p - pc).dot(h);
    // room taken in plan, so machines do not stand in each other: (centre, radius)
    let mut taken: Vec<(Vec3, f32)> = vec![(pc, rs + 22.0)];
    let fits = |taken: &[(Vec3, f32)], c: Vec3, rr: f32| {
        taken.iter().all(|&(q, s)| plan_dist(q, c) > s + rr + 6.0)
            && (0..8).all(|k| {
                let a = TAU * k as f32 / 8.0;
                nave.k(c + Vec3::new(a.cos(), 0.0, a.sin()) * (rr + 6.0)) < 0.97
            })
    };
    // what stands up from the floor, for sight lines: (centre, radius, top)
    let mut tall: Vec<(Vec3, f32, f32)> = Vec::new();
    // banks: between the vehicle and the far end, at uneven sizes and heights
    let mut banks = Vec::new();
    for _ in 0..r.int(3, 5) {
        for _ in 0..80 {
            let flywheel = r.f() < 0.6;
            let rr = if flywheel { r.range(16.0, 30.0) } else { r.range(22.0, 38.0) };
            let c = pc - h * r.range(rs + 30.0, (far - 80.0).max(rs + 40.0)) + nave.ay * r.range(-1.0, 1.0) * nave.rb;
            let c = Vec3::new(c.x, BAY, c.z);
            if !fits(&taken, c, rr) {
                continue;
            }
            taken.push((c, rr));
            let ht = if flywheel { r.range(40.0, 120.0) } else { rr * 2.0 };
            let plinth = if r.f() < 0.6 { r.range(4.0, 60.0) } else { 0.0 };
            tall.push((c, rr, BAY + plinth + ht + 10.0));
            let job = Job::Bank {
                c,
                r: rr,
                h: ht,
                flywheel,
                plinth,
            };
            let bank = g.add(job, Some(tunnel));
            // its bus bar to the collar, along the long wall on its side
            let (_, lat) = nave.local(c);
            g.add(Job::Feed { side: if lat > 0.0 { 1.0 } else { -1.0 }, y: r.range(40.0, 180.0) }, Some(bank));
            banks.push(bank);
            break;
        }
    }
    // coolant stacks: tall, out of the swing, beside the launch line or behind the vehicle
    for _ in 0..r.int(3, 5) {
        for _ in 0..80 {
            let rr = r.range(6.0, 11.0);
            let along = r.range(-(far - 80.0), t_h - 40.0);
            let c = pc + h * along + nave.ay * r.range(-1.0, 1.0) * nave.rb;
            let c = Vec3::new(c.x, BAY, c.z);
            // beside the launch line the corridor must stay clear
            let lat = (c - pc).dot(f.u).abs();
            if along > -(rs + 25.0) && lat < rs + rr + 10.0 {
                continue;
            }
            if !fits(&taken, c, rr) {
                continue;
            }
            taken.push((c, rr));
            let ht = r.range(170.0, ROOF - BAY - 60.0);
            tall.push((c, rr, BAY + ht));
            g.add(Job::Stack { c, r: rr, h: ht }, Some(tunnel));
            break;
        }
    }
    let _ = behind;

    // the loading port faces the terraces' wall; its height is the loading level
    let d_load = len * r.range(0.35, 0.62);
    let phi_load = phi_side + r.range(-0.45, 0.25);
    let pod_load = r.range(6.0, 10.0);
    let port_at = f.surface(d_load, phi_load, pod_load + 1.5);
    let y_load = port_at.y.max(BAY + 4.0);
    let port = g.add(Job::Port { d: d_load, phi: phi_load, loading: true, pod: pod_load }, Some(vessel));
    // the control balcony: high on the far end wall, looking down the nave at the vehicle and the bore
    // where on that wall: the spot that sees most of the shield past the machines
    let y_b = r.range(170.0, 250.0);
    let target = f.shield();
    let th_b = (0..9)
        .map(|_| {
            let th = nave.theta(pc - h * far + nave.ay * (r.range(-0.6, 0.6) * nave.rb));
            let eye = nave.inset(th, 16.0, y_b + 4.0);
            let hidden = (0..17)
                .map(|k| target + f.round(TAU * k as f32 / 16.0) * (rs * if k == 16 { 0.0 } else { 0.9 }))
                .filter(|&q| {
                    (1..24).any(|i| {
                        let p = eye.lerp(q, i as f32 / 24.0);
                        tall.iter().any(|&(c, rr, top)| plan_dist(p, c) < rr + 6.0 && p.y < top)
                    })
                })
                .count();
            (hidden as f32 + r.f() * 0.5, th)
        })
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
        .map(|(_, th)| th)
        .unwrap();
    let balcony = g.add(Job::Balcony { th: th_b, y: y_b }, Some(vessel));
    // loading terraces: a cliff city climbing the long wall from the loading level, between the vehicle and the
    // far end, switching back
    let wall_th = |along: f32| nave.theta(pc + h * along + side * (nave.rb * 1.2));
    let n_t = r.int(5, 8) as usize;
    let y_top = r.range(200.0, 290.0);
    let a_load = (port_at - pc).dot(h);
    let a_far = -(far - 40.0);
    let mut terraces = Vec::new();
    for i in 0..n_t {
        let bottom = i == n_t - 1;
        let s = i as f32 / (n_t - 1) as f32;
        let y = if bottom { y_load } else { lerp(y_top, y_load + 25.0, s.powf(r.range(0.8, 1.3))) };
        let along = if bottom {
            a_load
        } else {
            lerp(a_far, a_load, if i % 2 == 0 { r.range(0.0, 0.35) } else { r.range(0.45, 0.85) })
        };
        let centre = wall_th(along);
        let length = if bottom { r.range(60.0, 90.0) } else { r.range(45.0, 95.0) };
        let half = nave.span(centre, length) * 0.5;
        let wall = nave.at(centre, 1.0, 0.0);
        let depth = if bottom {
            // reach out to the loading port
            (plan_dist(wall, port_at) - 14.0).max(20.0)
        } else {
            let want = r.range(18.0, 40.0);
            // clear of the vehicle's swing and the launch corridor
            let room = plan_dist(wall, f.axis(0.0).with_y(0.0)) - rs - 18.0;
            if along > -(rs + 20.0) && y > BAY + 10.0 { want.min(room).max(10.0) } else { want }
        };
        let t = g.add(Job::Terrace { th0: centre - half, th1: centre + half, y, depth }, Some(vessel));
        terraces.push(t);
        if !bottom && r.f() < 0.7 {
            // the module it staged, lying along the wall
            let mr = r.range(5.0, 11.0);
            let mth = centre + r.range(-0.3, 0.3) * half;
            let mc = nave.inset(mth, depth * r.range(0.35, 0.55), y + mr);
            let axis = (nave.at(mth + 1.0, 1.0, 0.0) - nave.at(mth - 1.0, 1.0, 0.0)).normalize();
            g.add(Job::Module { c: mc, axis, r: mr, len: mr * r.range(3.0, 5.0) }, Some(t));
        }
    }
    // the loading arm, from the loading terrace's tip to the port
    let tip = lip(&nave, &g, *terraces.last().unwrap(), 0.5, 0.0);
    let mid = tip.lerp(port_at, 0.5);
    g.add(Job::Arm { from: tip, to: port_at, bow: mid }, Some(port));
    // freight ramps: balcony to the top terrace, then down terrace to terrace
    let b_end = nave.inset(th_b + nave.span(th_b, 14.0) * if (wall_th(a_far) - th_b).rem_euclid(360.0) < 180.0 { 1.0 } else { -1.0 }, 6.0, y_b);
    let first = lip(&nave, &g, terraces[0], 0.5, 3.0);
    g.add(Job::Ramp { from: b_end, to: first }, Some(terraces[0]));
    for k in 0..n_t - 1 {
        let from = lip(&nave, &g, terraces[k], if k % 2 == 0 { 0.85 } else { 0.15 }, 3.0);
        let to = lip(&nave, &g, terraces[k + 1], 0.5, 3.0);
        g.add(Job::Ramp { from, to }, Some(terraces[k + 1]));
    }
    // service ports with a gantry tower each, beside the vehicle
    let mut phis = vec![phi_load];
    for _ in 0..r.int(2, 4) {
        let d = len * r.range(0.25, 0.75);
        let mut phi = 0.0;
        for _ in 0..30 {
            // to either side, not straight up or down
            phi = if r.f() < 0.5 { 0.0 } else { PI } + r.range(-0.9, 0.9);
            if phis.iter().all(|p| ((phi - p + PI).rem_euclid(TAU) - PI).abs() > 0.7) {
                break;
            }
        }
        phis.push(phi);
        let pod = r.range(6.0, 12.0);
        let port = g.add(Job::Port { d, phi, loading: false, pod }, Some(vessel));
        let to = f.surface(d, phi, pod + 1.5);
        let out = flat(f.round(phi));
        let mut foot = to + out * r.range(16.0, 34.0) + h * r.range(-12.0, 12.0);
        while nave.k(foot) > 0.93 {
            foot -= out * 3.0;
        }
        let foot = Vec3::new(foot.x, BAY, foot.z);
        let top = to.y + r.range(6.0, 30.0);
        let tower = g.add(Job::Tower { foot, top }, Some(port));
        let from = Vec3::new(foot.x, to.y, foot.z);
        let bow = from.lerp(to, 0.5) + (to - from).cross(Vec3::Y).normalize_or_zero() * r.range(-0.2, 0.2) * from.distance(to);
        g.add(Job::Arm { from, to, bow }, Some(tower));
    }

    // 3. structure: the ship's frames that cross this nave, as ribs
    for z in STATIONS {
        let p = Vec3::new(nave.c.x, 0.0, z);
        if nave.k(p) < 0.9 {
            g.add(Job::Frame { z }, None);
        }
    }
    Plan { g, nave, vessel, tunnel, terraces, balcony, sgn }
}

/// A point on a terrace's lip, s along it, `inset` back from the edge.
fn lip(nave: &Nave, g: &Graph, t: usize, s: f32, inset: f32) -> Vec3 {
    let Job::Terrace { th0, th1, y, depth } = g.parts[t].job else { unreachable!() };
    let th = lerp(th0, th1, s);
    nave.inset(th, terrace_w(s, depth) - inset, y)
}

fn terrace_w(s: f32, depth: f32) -> f32 {
    lobe(s, depth * 0.3, depth, 0.5, depth * 0.35)
}

// ------------------------------------------------------------------------------------------------- decay

fn decay(p: &mut Plan, seed: u32) {
    let mut r = Rng(seed.wrapping_mul(104_729) ^ 0x5bd1);
    let g = &mut p.g;
    // arms: the loading one still docked; of the rest one collapsed, the others frozen mid-swing
    let arms = g.find(|j| matches!(j, Job::Arm { .. }));
    let mut others = Vec::new();
    for &i in &arms {
        if matches!(g.parts[g.parts[i].serves.unwrap()].job, Job::Port { loading: true, .. }) {
            g.parts[i].state = State::Docked;
        } else {
            others.push(i);
        }
    }
    if !others.is_empty() {
        let fall = others[r.int(0, others.len() as u32 - 1) as usize];
        for &i in &others {
            g.parts[i].state =
                if i == fall { State::Collapsed } else { State::Swung(r.range(28.0, 80.0).to_radians() * r.sign()) };
        }
    }
    // coils dead but a few; one fell out of the bore
    let coils = g.find(|j| matches!(j, Job::Coil { .. }));
    for (k, &i) in coils.iter().enumerate() {
        if k > 0 && r.f() < 0.7 {
            g.parts[i].state = State::Dead;
        }
    }
    if coils.len() > 2 {
        let i = coils[r.int(1, 2) as usize];
        g.parts[i].state = State::Fallen;
    }
    // banks: all dead but one, which still glows faintly
    let banks = g.find(|j| matches!(j, Job::Bank { .. }));
    let live = banks[r.int(0, banks.len() as u32 - 1) as usize];
    for &i in &banks {
        if i != live {
            g.parts[i].state = State::Dead;
        }
    }
    // one bus bar cut, its ends hanging
    let feeds = g.find(|j| matches!(j, Job::Feed { .. }));
    let cut = feeds[r.int(0, feeds.len() as u32 - 1) as usize];
    g.parts[cut].state = State::Broken;
    // one stack toppled against its nearest neighbour (or to the floor)
    let stacks = g.find(|j| matches!(j, Job::Stack { .. }));
    if !stacks.is_empty() {
        let i = stacks[r.int(0, stacks.len() as u32 - 1) as usize];
        g.parts[i].state = State::Toppled;
    }
    // the vehicle: one leg sagged out of its stowage; one pod taken (not the habitat, not one a port faces)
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
    // staged modules: some taken, one toppled
    let modules = g.find(|j| matches!(j, Job::Module { .. }));
    if !modules.is_empty() {
        let top = modules[r.int(0, modules.len() as u32 - 1) as usize];
        for &i in &modules {
            if i == top {
                g.parts[i].state = State::Toppled;
            } else if r.f() < 0.35 {
                g.parts[i].state = State::Gone;
            }
        }
    }
    // a rib broke; its middle came down
    let frames = g.find(|j| matches!(j, Job::Frame { .. }));
    if !frames.is_empty() {
        let fi = frames[r.int(0, frames.len() as u32 - 1) as usize];
        g.parts[fi].state = State::Broken;
        let Job::Frame { z } = g.parts[fi].job else { unreachable!() };
        for _ in 0..r.int(4, 7) {
            let x = p.nave.c.x + r.range(-0.8, 0.8) * p.nave.ra.max(p.nave.rb);
            let at = Vec3::new(x, 0.0, z + r.range(-18.0, 18.0));
            if p.nave.k(at) > 0.9 {
                continue;
            }
            g.decay(Job::Debris { c: at, r: r.range(6.0, 16.0) }, Some(fi));
        }
    }
}

// ------------------------------------------------------------------------------------------------- adaptation

fn adapt(p: &mut Plan, seed: u32) {
    let mut r = Rng(seed.wrapping_mul(15_485_863) ^ 0xADA9);
    let f = Frame3::of(&p.g);
    let nave = p.nave;
    let g = &mut p.g;
    let Job::Tunnel { mouth, dir, r: br } = g.parts[p.tunnel].job else { unreachable!() };

    // generation 1, always: a way into the vehicle. An opening cut into the habitat on the terraces' side, and a
    // bridge to it from the terrace nearest its height
    let hab = g.find(|j| matches!(j, Job::Pod { habitat: true, .. }))[0];
    let Job::Pod { phi, d0, d1, .. } = g.parts[hab].job else { unreachable!() };
    let d_o = lerp(d0, d1, r.range(0.35, 0.65));
    let phi_o = phi + r.range(-0.35, 0.35);
    let opening = g.adapt(Job::Opening { pod: hab, d: d_o, phi: phi_o }, Some(hab), 1, "a way into the vehicle");
    let door = f.surface(d_o, phi_o, 0.5);
    let load = *p.terraces.last().unwrap();
    let from_t = p
        .terraces
        .iter()
        .copied()
        .filter(|&t| t != load)
        .min_by(|&a, &b| {
            let y = |t: usize| match g.parts[t].job {
                Job::Terrace { y, .. } => (y - door.y).abs(),
                _ => f32::MAX,
            };
            y(a).partial_cmp(&y(b)).unwrap()
        })
        .unwrap_or(load);
    // the lip point nearest the door
    let near = (0..=10)
        .map(|k| k as f32 / 10.0)
        .min_by(|&a, &b| {
            let q = |s: f32| plan_dist(lip(&nave, g, from_t, s, 1.0), door);
            q(a).partial_cmp(&q(b)).unwrap()
        })
        .unwrap();
    let start = lip(&nave, g, from_t, near, 1.0);
    let bridge = g.adapt(Job::Bridge { from: start, to: door + f.round(phi_o) * 1.5, sag: r.range(2.0, 6.0) }, Some(opening), 1, "the route into the vehicle");
    let _ = bridge;

    // dwellings on the two biggest terraces, the oldest settlement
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
        let end = r.f() < 0.5;
        for _ in 0..r.int(5, 10) {
            let s = r.f().powf(1.6);
            let s = if end { s } else { 1.0 - s };
            let th = lerp(th0, th1, lerp(0.08, 0.92, s));
            let c = nave.inset(th, r.range(3.0, (terrace_w(s, depth) * 0.6).max(4.0)), y);
            let job = Job::Shack { c, sx: r.range(3.0, 8.0), sz: r.range(3.0, 6.0), h: r.range(2.8, 6.5), yaw: r.range(0.0, PI) };
            g.adapt(job, Some(t), 1, "living");
        }
    }

    // the seed's picks, built later, each on what came before
    let mut picks = vec![0usize, 1, 2, 3];
    for i in (1..picks.len()).rev() {
        picks.swap(i, r.int(0, i as u32) as usize);
    }
    let n_pick = r.int(1, 2) as usize;
    for &pick in &picks[..n_pick] {
        match pick {
            0 => {
                // the shield's back as a platform: decks hung off it, stairs between, dwellings on the decks later
                let mut last = None;
                let n = r.int(2, 3);
                for k in 0..n {
                    let v = lerp(-0.45, 0.6, (k as f32 + r.range(0.0, 0.6)) / n as f32) * f.rs;
                    let chord = (f.rs * f.rs - v * v).max(0.0).sqrt();
                    let half = chord * r.range(0.25, 0.55);
                    let mid = r.range(-1.0, 1.0) * (chord - half) * 0.8;
                    let out = r.range(9.0, 18.0);
                    let deck = g.adapt(Job::Deck { v, mid, half, out }, Some(1), 2, "lookout and workshop decks");
                    if let Some(prev) = last {
                        g.adapt(Job::Bridge { from: deck_point(&f, g, prev, 0.8), to: deck_point(&f, g, deck, 0.2), sag: 0.0 }, Some(deck), 2, "stairs between the decks");
                    }
                    for _ in 0..r.int(1, 3) {
                        let c = deck_point(&f, g, deck, r.range(0.15, 0.85)) - flat(f.a) * r.range(2.0, out - 3.0);
                        g.adapt(Job::Shack { c, sx: r.range(3.0, 6.0), sz: r.range(3.0, 5.0), h: r.range(2.8, 5.0), yaw: r.range(0.0, PI) }, Some(deck), 3, "living");
                    }
                    last = Some(deck);
                }
                // and a catwalk from the lowest deck down to the opening
                if let Some(first) = g.find(|j| matches!(j, Job::Deck { .. })).first() {
                    g.adapt(Job::Bridge { from: deck_point(&f, g, *first, 0.5), to: door + f.round(phi_o) * 1.5, sag: 1.0 }, Some(*first), 2, "the decks down to the way in");
                }
            }
            1 => {
                // the bore as a passage: a walkway up from the floor and on into the bore through the dead coils
                let foot = Vec3::new(mouth.x, BAY, mouth.z) - flat(dir) * r.range(30.0, 60.0) + flat(dir).cross(Vec3::Y) * r.range(-0.5, 0.5) * br;
                let sill = mouth - Vec3::Y * (br - 2.0);
                let inside = sill + dir * 260.0;
                g.adapt(Job::Bridge { from: foot, to: sill, sag: -6.0 }, Some(p.tunnel), 2, "a passage out to the rest of the ship");
                g.adapt(Job::Bridge { from: sill, to: inside, sag: 0.0 }, Some(p.tunnel), 3, "a passage out to the rest of the ship");
            }
            2 => {
                // a dead bank as a foundry: a doorway cut in and a ramp up to it
                let dead: Vec<usize> = g
                    .find(|j| matches!(j, Job::Bank { .. }))
                    .into_iter()
                    .filter(|&i| g.parts[i].state == State::Dead)
                    .collect();
                if let Some(&b) = dead.first() {
                    g.adapt(Job::Foundry, Some(b), 2, "a foundry");
                }
            }
            _ => {
                // scaffold decks pushed out from terraces towards the vehicle, dwellings on them later
                for &t in ts.iter().skip(1).take(2) {
                    let s = r.range(0.25, 0.75);
                    let sc = g.adapt(Job::Scaffold { s, reach: r.range(14.0, 30.0), w: r.range(10.0, 18.0) }, Some(t), 2, "staging and lookout");
                    let Job::Scaffold { reach, .. } = g.parts[sc].job else { unreachable!() };
                    let c = lip(&nave, g, t, s, 0.0) + scaffold_out(&nave, g, t, s) * (reach * r.range(0.3, 0.8));
                    g.adapt(Job::Shack { c, sx: r.range(3.0, 6.0), sz: r.range(3.0, 5.0), h: r.range(2.8, 5.0), yaw: r.range(0.0, PI) }, Some(sc), 3, "living");
                }
            }
        }
    }
}

/// A point on the inner edge of a shield deck, s across it.
fn deck_point(f: &Frame3, g: &Graph, deck: usize, s: f32) -> Vec3 {
    let Job::Deck { v, mid, half, .. } = g.parts[deck].job else { unreachable!() };
    let rho = (v * v + mid * mid).sqrt();
    let c = f.axis(f.len - f.back(rho.min(f.rs)) - 1.0) + f.w * v + f.u * (mid + half * (2.0 * s - 1.0));
    Vec3::new(c.x, deck_y(f, v), c.z)
}

fn deck_y(f: &Frame3, v: f32) -> f32 {
    (f.shield() + f.w * v).y
}

/// The way out from a terrace's lip, towards the room.
fn scaffold_out(nave: &Nave, g: &Graph, t: usize, s: f32) -> Vec3 {
    let Job::Terrace { th0, th1, .. } = g.parts[t].job else { unreachable!() };
    nave.inward(lerp(th0, th1, s))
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

/// A tube bent into a ring: centre, the ring's axis, its radius and the tube's.
fn torus(t: &mut Tris, c: Vec3, axis: Vec3, big: f32, small: f32, n: usize, m: usize) {
    let (u, w) = basis(axis);
    let rings: Vec<Vec<Vec3>> = (0..=n)
        .map(|i| {
            let a = TAU * i as f32 / n as f32;
            let rad = u * a.cos() + w * a.sin();
            circle(c + rad * big, rad, axis, small, m)
        })
        .collect();
    t.loft(&rings, false);
}

/// A box: centre and three half-axes.
fn cuboid(t: &mut Tris, c: Vec3, x: Vec3, y: Vec3, z: Vec3) {
    let ring = |s: f32| vec![c + z * s - x - y, c + z * s + x - y, c + z * s + x + y, c + z * s - x + y];
    t.loft(&[ring(-1.0), ring(1.0)], true);
}

/// An upright box: centre of its foot, half sizes across (x, z in plan along `along`) and its height.
fn block(t: &mut Tris, foot: Vec3, along: Vec3, hx: f32, hz: f32, h: f32) {
    let a = flat(along);
    let b = a.cross(Vec3::Y);
    cuboid(t, foot + Vec3::Y * (h * 0.5), a * hx, Vec3::Y * (h * 0.5), b * hz);
}

/// A square-section beam from a to b, its width along `side` (as far as it is across the beam).
fn beam(t: &mut Tris, a: Vec3, b: Vec3, side: Vec3, w: f32, h: f32) {
    let z = (b - a) * 0.5;
    let x = side.reject_from(z).normalize_or(Vec3::X) * w;
    let y = z.cross(x).normalize() * h;
    cuboid(t, (a + b) * 0.5, x, y, z);
}

/// Robot-scale blocks round a cylinder: n of them at seeded heights and angles, standing proud of radius r.
fn greeble(t: &mut Tris, base: Vec3, axis: Vec3, len: f32, r: f32, n: usize, seed: u32) {
    let (u, w) = basis(axis);
    for k in 0..n as u32 {
        let hk = |i: u32| hash(seed.wrapping_mul(31).wrapping_add(k * 7 + i));
        let a = TAU * hk(0);
        let rad = u * a.cos() + w * a.sin();
        let tan = axis.cross(rad);
        let (sx, sy, sz) = (0.8 + 2.2 * hk(2), 0.6 + 1.4 * hk(3), 1.0 + 3.0 * hk(4));
        cuboid(t, base + axis * ((0.05 + 0.9 * hk(1)) * len) + rad * (r + sy * 0.8), tan * sx, rad * sy, axis * sz);
    }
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

/// An improvised walkway (mid grey): a plank on a narrow keel, posts and a rail along both edges, hangers
/// down to brackets every so often.
fn catwalk(b: &mut B, ctrl: &[Vec3], w: f32) {
    let path = spline(ctrl, 8);
    let t = b.t(Kind::Mid);
    sweep(t, &path, true, |_| vec![v2(-w * 0.5, 0.0), v2(w * 0.5, 0.0), v2(w * 0.5, -0.5), v2(-w * 0.5, -0.5)]);
    sweep(t, &path, true, |_| vec![v2(-0.5, -0.5), v2(0.5, -0.5), v2(0.3, -2.4), v2(-0.3, -2.4)]);
    for e in [-1.0f32, 1.0] {
        let x = e * (w * 0.5 - 0.15);
        sweep(t, &path, true, |_| vec![v2(x - 0.12, 1.05), v2(x + 0.12, 1.05), v2(x + 0.12, 1.25), v2(x - 0.12, 1.25)]);
    }
    let total: f32 = path.windows(2).map(|q| q[0].distance(q[1])).sum();
    let n = (total / 4.0) as usize;
    for k in 0..=n {
        let s = k as f32 / n.max(1) as f32;
        let p = point_at(&path, s);
        let d = point_at(&path, (s + 0.01).min(1.0)) - point_at(&path, (s - 0.01).max(0.0));
        let along = flat(d);
        let side = Vec3::Y.cross(along);
        for e in [-1.0f32, 1.0] {
            cuboid(t, p + side * (e * (w * 0.5 - 0.15)) + Vec3::Y * 0.6, side * 0.15, Vec3::Y * 0.6, along * 0.15);
        }
        if k % 3 == 1 {
            // a bracket under it
            cuboid(t, p - Vec3::Y * 2.8, side * (w * 0.5 + 0.4), Vec3::Y * 0.35, along * 0.5);
        }
    }
}

/// A gantry tower: stacked box sections narrowing upward, a wider plate at every joint, small blocks on the
/// faces.
fn tower(t: &mut Tris, foot: Vec3, top: f32, along: Vec3, seed: u32) {
    let h = top - foot.y;
    let n = (h / 22.0).ceil().max(1.0) as usize;
    let a = flat(along);
    let b = a.cross(Vec3::Y);
    for k in 0..n {
        let (y0, y1) = (h * k as f32 / n as f32, h * (k + 1) as f32 / n as f32);
        let wdt = lerp(7.0, 4.5, k as f32 / n as f32);
        block(t, foot + Vec3::Y * y0, a, wdt, wdt * 0.8, y1 - y0 - 1.0);
        block(t, foot + Vec3::Y * (y1 - 1.2), a, wdt + 1.6, wdt * 0.8 + 1.6, 1.2);
        for j in 0..3u32 {
            let q = |i: u32| hash(seed.wrapping_add(k as u32 * 17 + j * 5 + i));
            let face = if q(0) < 0.5 { a } else { b } * if q(1) < 0.5 { 1.0 } else { -1.0 };
            let off = if face.dot(a).abs() > 0.5 { wdt } else { wdt * 0.8 };
            let c = foot + Vec3::Y * lerp(y0 + 3.0, y1 - 4.0, q(2)) + face * (off + 0.7) + face.cross(Vec3::Y) * ((q(3) - 0.5) * wdt);
            cuboid(t, c, face * 0.7, Vec3::Y * (1.0 + 2.0 * q(4)), face.cross(Vec3::Y) * (0.8 + 1.5 * q(0)));
        }
    }
}

fn build(p: &Plan, seed: u32) -> (B, Frame3, Vec3) {
    let mut b = B::default();
    let nave = p.nave;
    let g = &p.g;
    let Job::Vessel { pivot, h, len, .. } = g.parts[p.vessel].job else { unreachable!() };
    let Job::Tunnel { mouth, dir, r: br } = g.parts[p.tunnel].job else { unreachable!() };
    let f = Frame3::of(g);
    let mut r = Rng(seed ^ 0xA11CE);
    let mut hatch = f.axis(len * 0.5);
    // the bore's collar on the end wall: the wall's inward normal there and the direction along the wall
    let th_m = nave.theta(mouth);
    let n_in = nave.inward(th_m);
    let along_wall = n_in.cross(Vec3::Y);
    let wall_at_mouth = Vec3::new(mouth.x, 0.0, mouth.z);
    let collar = |lat: f32, up: f32| wall_at_mouth + n_in * 3.0 + along_wall * lat + Vec3::Y * (mouth.y + up);

    for (pi, part) in g.parts.iter().enumerate() {
        match part.job {
            Job::Nave => {
                // the walls, with the bore cut through the end wall
                let unwrap = |th: f32| th_m + ((th - th_m + 180.0).rem_euclid(360.0) - 180.0);
                let half_w = br + 12.0;
                let th_lo = unwrap(nave.theta(wall_at_mouth - along_wall * half_w));
                let th_hi = unwrap(nave.theta(wall_at_mouth + along_wall * half_w));
                let (th_lo, th_hi) = (th_lo.min(th_hi), th_lo.max(th_hi));
                let main: Vec<Vec3> = (0..=240).map(|k| nave.at(th_hi + (360.0 - (th_hi - th_lo)) * k as f32 / 240.0, 1.0, 0.0)).collect();
                crate::layouts::wall(&mut b, &main, true, FLOOR, ROOF, 14.0);
                let gap = nave.arc(th_lo - 0.2, th_hi + 0.2, 40, |_| 0.0, |_| 0.0);
                let half_h = half_w / dir.y.asin().cos();
                let hh = |s: f32| {
                    let q = point_at(&gap, s);
                    let w = ((q - wall_at_mouth).dot(along_wall) / half_w).clamp(-1.0, 1.0);
                    half_h * (1.0 - w * w).max(0.0).sqrt()
                };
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
                // the nave's floor
                let t = b.t(Kind::Floor);
                let rim: Vec<Vec3> = (0..=180).map(|k| nave.at(k as f32 * 2.0, 1.0, BAY) + nave.inward(k as f32 * 2.0) * -4.0).collect();
                let c = nave.c + Vec3::Y * BAY;
                for w in rim.windows(2) {
                    t.tri(c, w[0], w[1]);
                }
            }
            Job::Vessel { .. } => {
                // the payload's spine, from the stern into the shield's back
                let top = len - f.back(0.0) + 1.0;
                spindle(b.t(Kind::Vessel), f.axis(0.0), f.a, top, 6, 10, |s| f.spine(s * top));
            }
            Job::Shield { r: rs, dish } => {
                // a blunt dish facing along the launch line: scorched face, shoulder, a shallow cone at the back
                let n = 72usize;
                let c = f.shield();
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
                    .map(|&(q, z)| (0..n).map(|j| c + f.a * z + f.round(TAU * j as f32 / n as f32) * (q * rs).min(edge(j))).collect())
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
                            b.t(Kind::Wall).quad(q[0], q[1], q[2], q[3]);
                            continue;
                        }
                        b.t(if front { Kind::Scorch } else { Kind::Vessel }).quad(q[0], q[1], q[2], q[3]);
                    }
                }
                for &(l0, j0, w) in &holes {
                    for jj in [j0, j0 + w / 2, j0 + w] {
                        let phi = TAU * (jj % n) as f32 / n as f32;
                        let (q0, q1) = (prof[l0].0 * rs - 2.0, prof[(l0 + 2).min(face - 1)].0 * rs + 2.0);
                        let z = |q: f32| dish * (1.0 - (q / rs).powi(2)) - 2.2;
                        let (a0, a1) = (c + f.a * z(q0) + f.round(phi) * q0, c + f.a * z(q1) + f.round(phi) * q1);
                        beam(b.t(Kind::Wall), a0, a1, f.round(phi + PI / 2.0), 1.2, 1.6);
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
                        cuboid(b.t(Kind::Wall), f.axis(d) + rad * (sp + reach * 0.5), rad * (reach * 0.5 + 1.0), f.round(phi + PI / 2.0) * 3.0, f.a * 2.5);
                    }
                    continue;
                }
                let c0 = f.axis(d0) + rad * off;
                let (levels, n) = (16usize, 12usize);
                let rings: Vec<Vec<Vec3>> = (0..=levels)
                    .map(|i| {
                        let s = i as f32 / levels as f32;
                        circle(c0 + f.a * (s * l), f.u, f.w, pr * pod_profile(s).max(0.02), n)
                    })
                    .collect();
                let jat = |ang: f32| ((ang / TAU * n as f32).round() as i32).rem_euclid(n as i32) as usize;
                // plates missing on the habitat (decay), facing out
                let j0 = (jat(phi) + n - 1) % n;
                let (l0, l1) = if habitat {
                    let l0 = r.int(3, 6) as usize;
                    (l0, l0 + 3)
                } else {
                    (0, 0)
                };
                // a doorway cut by the robots (adaptation)
                let cut: Option<(usize, usize)> = g.parts.iter().find_map(|q| match q.job {
                    Job::Opening { pod, d, phi: po } if pod == pi => Some((((d - d0) / l * levels as f32) as usize, jat(po))),
                    _ => None,
                });
                let in_cut = |i: usize, j: usize| cut.is_some_and(|(lc, jc)| (lc..lc + 2).contains(&i) && (j + n - jc + 1) % n < 2);
                for i in 0..levels {
                    for j in 0..n {
                        if (l0..l1).contains(&i) && (j + n - j0) % n < 3 || in_cut(i, j) {
                            continue;
                        }
                        let k = (j + 1) % n;
                        b.t(Kind::Vessel).quad(rings[i][j], rings[i][k], rings[i + 1][k], rings[i + 1][j]);
                    }
                }
                if habitat {
                    let s0 = (l0 - 1) as f32 / levels as f32;
                    let s1 = (l1 + 1) as f32 / levels as f32;
                    spindle(b.t(Kind::Wall), c0 + f.a * (s0 * l), f.a, (s1 - s0) * l, 2, 10, |_| pr * 0.72);
                    for i in l0..=l1 {
                        let cc = c0 + f.a * (i as f32 / levels as f32 * l);
                        annulus(b.t(Kind::Wall), cc - f.a * 0.8, cc + f.a * 0.8, pr * 0.93, pr * 0.8, 10);
                    }
                }
                if let Some((lc, jc)) = cut {
                    // the cut's frame: four boxy beams bolted round it, a floor plate into the pod
                    let pts = |i: usize, j: usize| rings[i.min(levels)][j % n];
                    let (j_a, j_b) = ((jc + n - 1) % n, (jc + 1) % n);
                    let corners = [pts(lc, j_a), pts(lc, j_b), pts(lc + 2, j_b), pts(lc + 2, j_a), pts(lc, j_a)];
                    for w in corners.windows(2) {
                        beam(b.t(Kind::Mid), w[0], w[1], f.round(phi), 0.9, 0.9);
                    }
                    let centre = corners[..4].iter().copied().sum::<Vec3>() / 4.0;
                    cuboid(b.t(Kind::Mid), Vec3::new(centre.x, corners[0].y.min(corners[1].y).min(corners[2].y).min(corners[3].y) + 0.3, centre.z) - flat(f.round(phi)) * 4.0, flat(f.round(phi)) * 6.0, Vec3::Y * 0.3, flat(f.a) * 3.0);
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
                if part.state != State::Working {
                    cuboid(b.t(Kind::Wall), f.axis(d_foot) + rad * f.env(d_foot, phi), rad * 1.5, tan * 3.0, f.a * 2.0);
                }
            }
            Job::Sled => {
                let sr = f.spine(0.0);
                annulus(b.t(Kind::Vessel), f.axis(-3.0), f.axis(4.0), sr * 1.5, sr * 0.4, 12);
                spindle(b.t(Kind::Vessel), f.axis(-15.0), f.a, 13.0, 2, 8, |s| lerp(4.0, 6.5, s));
                let n = r.int(3, 4);
                let a0 = r.range(0.0, TAU);
                for k in 0..n {
                    let phi = a0 + TAU * k as f32 / n as f32 + r.range(-0.3, 0.3);
                    let rad = f.round(phi);
                    cuboid(b.t(Kind::Vessel), f.axis(-7.0) + rad * (sr * 1.15), rad * 3.5, f.round(phi + PI / 2.0) * 2.5, f.a * 5.0);
                }
            }
            Job::Port { d, phi, pod, loading } => {
                let rad = f.round(phi);
                let e = f.env(d, phi);
                cuboid(b.t(Kind::Vessel), f.axis(d) + rad * (e + pod * 0.5 - 2.0), rad * (pod * 0.5 + 2.0), f.round(phi + PI / 2.0) * 6.5, f.a * 8.0);
                if loading {
                    let hp = f.axis(d) + rad * (e + pod + 0.3);
                    let (hw, hh) = (f.round(phi + PI / 2.0) * 4.0, f.a * 6.0);
                    glow_line(b.t(Kind::Glow), &[hp - hw - hh, hp + hw - hh, hp + hw + hh, hp - hw + hh, hp - hw - hh], 0.6);
                    hatch = hp;
                }
            }
            Job::Cradle { arm } => {
                // grips the stern; trunnions on two stepped piers; a yoke under the stern; a brace from behind
                let collar_c = f.axis(STERN);
                let cr = f.spine(STERN);
                annulus(b.t(Kind::Vessel), collar_c - f.a * 7.0, collar_c + f.a * 7.0, cr + 7.0, cr - 2.0, 20);
                let q = f.u;
                for side in [1.0f32, -1.0] {
                    let at = pivot + q * (arm * side);
                    beam(b.t(Kind::Vessel), at, collar_c + q * ((cr + 6.0) * side), f.a, 6.0, 5.0);
                    annulus(b.t(Kind::Vessel), at - q * (14.0 * side), at + q * (8.0 * side), 10.0, 0.5, 16);
                    let foot = Vec3::new(at.x, BAY, at.z) + q * (6.0 * side);
                    let ht = at.y - BAY - 8.0;
                    block(b.t(Kind::Dom), foot, h, 18.0, 9.0, ht * 0.45);
                    block(b.t(Kind::Dom), foot + Vec3::Y * (ht * 0.45), h, 13.0, 7.0, ht * 0.55);
                    block(b.t(Kind::Dom), foot + Vec3::Y * (ht * 0.45 - 1.5), h, 20.0, 10.0, 1.5);
                }
                spindle(b.t(Kind::Vessel), pivot + q * (arm + 8.0), q, 16.0, 4, 18, |s| 22.0 - 6.0 * (2.0 * s - 1.0).powi(2));
                let yoke = spline(&[pivot + q * arm, pivot + q * (arm - 6.0) - Vec3::Y * 28.0 - h * 8.0, pivot - Vec3::Y * 40.0 - h * 14.0, pivot - q * (arm - 6.0) - Vec3::Y * 28.0 - h * 8.0, pivot - q * arm], 10);
                sweep(b.t(Kind::Vessel), &yoke, true, |_| vec![v2(9.0, 8.0), v2(-9.0, 8.0), v2(-11.0, -12.0), v2(11.0, -12.0)]);
                let brace_foot = Vec3::new(pivot.x, BAY, pivot.z) - h * 70.0;
                beam(b.t(Kind::Dom), brace_foot, pivot - Vec3::Y * 40.0 - h * 14.0, q, 7.0, 6.0);
                block(b.t(Kind::Dom), brace_foot, h, 12.0, 14.0, 10.0);
            }
            Job::Tunnel { .. } => {
                // the liner: from where each of its lines meets the wall, out of the ship (hidden in the plan)
                let reach = 340.0;
                let hp = flat(dir);
                let (cu, cw) = basis(dir);
                let lines: Vec<(Vec3, f32)> =
                    circle(mouth, cu, cw, br + 4.0, 48).into_iter().map(|q| (q, nave.hit(q, hp) / hp.dot(dir))).collect();
                let rings: Vec<Vec<Vec3>> =
                    (0..=12).map(|i| lines.iter().map(|&(q, t0)| q + dir * lerp(t0, reach, i as f32 / 12.0)).collect()).collect();
                b.t(Kind::Roof).loft(&rings, false);
                // the collar set flush in the end wall: a deep frame, a darker inner step, bolted blocks round it
                let c0 = collar(0.0, 0.0);
                annulus(b.t(Kind::Wall), c0 - n_in * 16.0, c0 + n_in * 3.0, br + 38.0, br + 4.0, 64);
                annulus(b.t(Kind::Dom), c0 - n_in * 6.0, c0 + n_in * 8.0, br + 14.0, br + 4.0, 64);
                for k in 0..36 {
                    let a = TAU * (k as f32 + 0.5 * hash(k + seed)) / 36.0;
                    let rad = along_wall * a.cos() + Vec3::Y * a.sin();
                    let rr = br + 18.0 + 14.0 * hash(k * 3 + seed);
                    cuboid(b.t(Kind::Dom), c0 + n_in * 4.5 + rad * rr, rad * (1.5 + 2.0 * hash(k * 5)), rad.cross(n_in) * (1.5 + 2.5 * hash(k * 7)), n_in * 1.5);
                }
                // buttresses: piers flanking the mouth and over it, stepped, where the launch loads go
                let mut lat = br + 46.0;
                for k in 0..r.int(3, 5) {
                    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                    let at = wall_at_mouth + along_wall * (lat * side);
                    if nave.k(at) > 1.02 || nave.k(at + n_in * 20.0) > 0.99 {
                        continue;
                    }
                    let foot = Vec3::new(at.x, BAY, at.z) + n_in * 2.0;
                    let ht = (mouth.y - BAY + r.range(120.0, 320.0)).min(ROOF - BAY);
                    let dp = r.range(10.0, 18.0);
                    block(b.t(Kind::Wall), foot + n_in * (dp * 0.5), n_in, dp * 0.5 + 0.5, r.range(7.0, 12.0), ht);
                    block(b.t(Kind::Wall), foot + n_in * (dp + 5.0), n_in, 5.0, r.range(6.0, 9.0), ht * r.range(0.3, 0.6));
                    if k % 2 == 1 {
                        lat += r.range(28.0, 50.0);
                    }
                }
                // a lintel over the mouth
                let top = collar(0.0, br + 40.0);
                cuboid(b.t(Kind::Wall), top + n_in * 6.0, along_wall * (br + 30.0), Vec3::Y * 9.0, n_in * 7.0);
            }
            Job::Coil { d, l } => {
                if part.state == State::Fallen {
                    // a broken arc of it, out of the mouth and down onto the floor along the end wall
                    let hp = flat(dir);
                    let c = Vec3::new(mouth.x, BAY, mouth.z) + hp * (br * 0.5);
                    let side = hp.cross(Vec3::Y);
                    let arc: Vec<Vec3> = (0..=16)
                        .map(|k| {
                            let a = lerp(-0.75, 0.55, k as f32 / 16.0);
                            c + (-hp * a.cos() + side * a.sin()) * br
                        })
                        .collect();
                    sweep(b.t(Kind::Dom), &arc, true, |s| {
                        let lift = 2.0 + 10.0 * s * s;
                        vec![v2(-4.5, lift), v2(4.5, lift), v2(4.5, lift + l), v2(-4.5, lift + l)]
                    });
                    continue;
                }
                let c = mouth + dir * d;
                annulus(b.t(Kind::Bore), c, c + dir * l, br + 3.5, br - 6.0, 48);
                if part.state == State::Working {
                    let (cu, cw) = basis(dir);
                    let mut lp = circle(c + dir * (l * 0.5), cu, cw, br - 6.4, 48);
                    lp.push(lp[0]);
                    glow_line(b.t(Kind::BoreGlow), &lp, 1.1);
                }
            }
            Job::Bank { c, r: rr, h: ht, flywheel, plinth } => {
                if plinth > 0.0 {
                    block(b.t(Kind::Wall), c, h, rr + 6.0, rr + 6.0, plinth);
                }
                let base = c + Vec3::Y * plinth;
                let s = c.x.to_bits() ^ c.z.to_bits();
                let lit = part.state == State::Working;
                if flywheel {
                    // a stack of flywheel rings on a shaft, blocks on every ring
                    let n = (ht / 10.0).max(3.0) as usize;
                    let t = b.t(Kind::Dom);
                    spindle(t, base, Vec3::Y, ht + 8.0, 1, 16, |_| rr * 0.28);
                    for k in 0..n {
                        let y0 = ht * k as f32 / n as f32;
                        let ro = rr * (0.92 + 0.08 * hash(s + k as u32));
                        annulus(t, base + Vec3::Y * y0, base + Vec3::Y * (y0 + ht / n as f32 - 2.5), ro, rr * 0.3, 28);
                        greeble(t, base + Vec3::Y * y0, Vec3::Y, ht / n as f32 - 2.5, ro, 5, s + k as u32);
                    }
                    if lit {
                        let mid = base + Vec3::Y * (ht * 0.5 - 1.25);
                        let mut lp = circle(mid, Vec3::X, Vec3::Z, rr * 1.0 + 0.3, 40);
                        lp.push(lp[0]);
                        glow_line(b.t(Kind::Glow), &lp, 0.5);
                    }
                } else {
                    // a superconducting loop standing on its cryostat block, blocks round the tube
                    let t = b.t(Kind::Dom);
                    let axis = if hash(s) < 0.5 { h } else { h.cross(Vec3::Y) };
                    let small = rr * 0.16;
                    let cc = base + Vec3::Y * (rr + small + 6.0);
                    block(t, base, axis, small * 2.5, rr * 0.5, 8.0);
                    torus(t, cc, axis, rr, small, 48, 10);
                    let (u, w) = basis(axis);
                    for k in 0..10u32 {
                        let a = TAU * (k as f32 + hash(s + k)) / 10.0;
                        let rad = u * a.cos() + w * a.sin();
                        cuboid(t, cc + rad * (rr + small * 0.9), rad * (small * 0.6), axis * (small * 1.2), rad.cross(axis) * (small * 0.8 + 2.0 * hash(s + k * 3)));
                    }
                    if lit {
                        let mut lp = circle(cc, u, w, rr - small - 0.3, 48);
                        lp.push(lp[0]);
                        glow_line(b.t(Kind::Glow), &lp, 0.5);
                    }
                }
            }
            Job::Feed { side, y } => {
                // the bus bar: up off the bank, out to its long wall, along it at height, and in to the collar
                let Job::Bank { c, r: rr, h: ht, flywheel, plinth } = g.parts[part.serves.unwrap()].job else { unreachable!() };
                let top = c + Vec3::Y * (plinth + if flywheel { ht } else { rr * 2.3 + 8.0 });
                let out = nave.ay * side;
                let wall = nave.hit(top, out) - 7.0;
                let at_wall = top + out * wall;
                let run = nave.hit(at_wall, h) - 30.0;
                let lat = (collar(0.0, 0.0) - at_wall).dot(along_wall).signum();
                let to = collar(-lat * (br + 26.0), r.range(-0.5, 0.5) * br);
                let ctrl = [
                    top,
                    top + Vec3::Y * 12.0 + out * 4.0,
                    Vec3::new(at_wall.x, y, at_wall.z) - out * 2.0,
                    Vec3::new(at_wall.x, y, at_wall.z) + h * (run * 0.5),
                    Vec3::new(at_wall.x, lerp(y, to.y, 0.5), at_wall.z) + h * (run - 10.0),
                    to,
                ];
                let path = spline(&ctrl, 10);
                let sec = |_| vec![v2(-2.0, 2.5), v2(2.0, 2.5), v2(2.0, -2.5), v2(-2.0, -2.5)];
                if part.state == State::Broken {
                    // cut: both ends hang
                    let k = (path.len() as f32 * r.range(0.45, 0.6)) as usize;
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
                    let a = droop(&path[..k], true);
                    let bb = droop(&path[k + 2..], false);
                    sweep(b.t(Kind::Dom), &a, true, sec);
                    sweep(b.t(Kind::Dom), &bb, true, sec);
                } else {
                    sweep(b.t(Kind::Dom), &path, true, sec);
                }
                // brackets to the wall along the run
                for k in 1..5 {
                    let q = Vec3::new(at_wall.x, y, at_wall.z) + h * (run * k as f32 / 5.0);
                    cuboid(b.t(Kind::Dom), q + out * 4.0 - Vec3::Y * 3.5, out * 5.0, Vec3::Y * 1.0, h * 1.5);
                }
            }
            Job::Stack { c, r: rr, h: ht } => {
                // a coolant stack: a column with radiator fins and collars
                let s = c.x.to_bits() ^ c.z.to_bits();
                let (base, axis, l) = if part.state == State::Toppled {
                    // fallen against its nearest neighbour, or down along the floor
                    let other = g.parts.iter().enumerate().filter_map(|(j, q)| match q.job {
                        Job::Stack { c: c2, r: r2, h: h2 } if j != pi => Some((c2, r2, h2)),
                        _ => None,
                    }).min_by(|a, bq| plan_dist(a.0, c).partial_cmp(&plan_dist(bq.0, c)).unwrap());
                    let tip = match other {
                        Some((c2, r2, h2)) if plan_dist(c2, c) < ht * 0.9 => {
                            let towards = flat(c2 - c);
                            let dist = plan_dist(c2, c) - r2 - rr;
                            let y = (ht * ht - dist * dist).max(1.0).sqrt().min(h2 * 0.95);
                            c + towards * dist + Vec3::Y * y
                        }
                        _ => c + flat(nave.c - c) * (ht * 0.97) + Vec3::Y * (rr + 2.0),
                    };
                    let v = tip - c;
                    (c, v.normalize(), v.length())
                } else {
                    (c, Vec3::Y, ht)
                };
                let t = b.t(Kind::Dom);
                spindle(t, base, axis, l, 1, 14, |_| rr);
                let (u, w) = basis(axis);
                for k in 0..6 {
                    let a = TAU * k as f32 / 6.0 + hash(s) * 0.5;
                    let rad = u * a.cos() + w * a.sin();
                    cuboid(t, base + axis * (l * 0.55) + rad * (rr + 4.0), rad * 4.0, rad.cross(axis) * 0.5, axis * (l * 0.38));
                }
                for k in 1..(l / 40.0) as usize {
                    let at = base + axis * (k as f32 * 40.0);
                    annulus(t, at, at + axis * 3.0, rr + 9.0, rr - 1.0, 16);
                    greeble(t, at + axis * 3.0, axis, 8.0, rr, 4, s + k as u32);
                }
            }
            Job::Tower { foot, top } => {
                tower(b.t(Kind::Dom), foot, top, h, foot.x.to_bits());
            }
            Job::Arm { from, to, bow } => {
                let swing = |p: Vec3, ang: f32| {
                    let d = p - from;
                    let (s, c) = ang.sin_cos();
                    from + Vec3::new(d.x * c - d.z * s, d.y, d.x * s + d.z * c)
                };
                let arm = |b: &mut B, ctrl: &[Vec3]| {
                    let path = spline(ctrl, 10);
                    slab(b, &path, Kind::Dom, |_| 3.5, |_| -3.5, |_| 3.0, 0.0, 0.45);
                };
                match part.state {
                    State::Docked | State::Working => arm(&mut b, &[from, bow, to]),
                    State::Swung(a) => arm(&mut b, &[from, swing(bow, a), swing(to, a)]),
                    State::Collapsed => {
                        let (kb, kt) = (swing(bow, 0.5), swing(to, 0.5));
                        let knuckle = from.lerp(kb, 0.8);
                        arm(&mut b, &[from, from.lerp(knuckle, 0.5), knuckle]);
                        let reach = kt.distance(knuckle) * 0.8;
                        let out = flat(kt - knuckle);
                        let hang = knuckle + out * (reach * 0.3) - Vec3::Y * (reach * 0.95).min(knuckle.y - BAY - 2.0);
                        arm(&mut b, &[knuckle + out * 1.5 - Vec3::Y * 1.5, knuckle.lerp(hang, 0.5) + out * 6.0, hang]);
                    }
                    _ => {}
                }
            }
            Job::Balcony { th, y } => {
                // cantilevered control gallery, a canopy on uneven slanted fins
                let hw = nave.span(th, 34.0);
                let gal = nave.arc(th - hw, th + hw, 20, |_| 0.3, |_| y);
                let gw = |s: f32| lobe(s, 6.0, 17.0, 0.45, 8.0);
                slab(&mut b, &gal, Kind::Wall, |_| 3.0, |s| -gw(s), |s| 6.0 + gw(s) * 0.5, 0.0, 0.92);
                let can = nave.arc(th - hw * 0.8, th + hw * 0.8, 16, |_| 0.3, |_| y + 23.0);
                let cw = |s: f32| lobe(s, 3.0, 12.0, 0.4, 4.0);
                sweep(b.t(Kind::Wall), &can, true, |s| vec![v2(3.0, 0.0), v2(-cw(s), 0.0), v2(-cw(s) * 0.8, -2.2), v2(3.0, -2.4)]);
                for (o, lean) in [(-0.7f32, 6.0f32), (-0.33, 4.0), (0.23, 7.0), (0.67, 3.0)] {
                    let s = (o + 1.0) * 0.5;
                    let wl = gw(s) - 1.0;
                    let foot = nave.inset(th + o * hw, wl, y);
                    let top = nave.inset(th + o * hw, wl * 0.55 + lean, y + 21.0);
                    let d = top - foot;
                    spindle(b.t(Kind::Wall), foot, d.normalize(), d.length(), 2, 4, |s| lerp(1.4, 0.9, s));
                }
            }
            Job::Terrace { th0, th1, y, depth } => {
                let path = nave.arc(th0, th1, 24, |_| 0.3, |_| y);
                let wd = |s: f32| terrace_w(s, depth);
                if y - BAY < 40.0 {
                    slab(&mut b, &path, Kind::Wall, |_| 3.0, |s| -wd(s), |_| y - BAY, 0.0, -0.1);
                } else {
                    slab(&mut b, &path, Kind::Wall, |_| 3.0, |s| -wd(s), |s| 6.0 + wd(s) * 0.3, 0.0, 0.85);
                }
            }
            Job::Module { c, axis, r: mr, len: ml } => {
                let (c, axis) = match part.state {
                    State::Gone => continue,
                    State::Toppled => {
                        let out = -flat(c - nave.c);
                        (c + out * mr * 1.4 - Vec3::Y * mr * 0.3, (axis * 0.75 + out * 0.4 - Vec3::Y * 0.5).normalize())
                    }
                    _ => (c, axis),
                };
                spindle(b.t(Kind::Dom), c - axis * (ml * 0.5), axis, ml, 12, 16, |s| mr * (PI * s).sin().max(0.0).powf(0.3));
                greeble(b.t(Kind::Dom), c - axis * (ml * 0.4), axis, ml * 0.8, mr * 0.95, 6, c.x.to_bits());
            }
            Job::Ramp { from, to } => {
                // along the wall: round the room, not across it
                let (t0, t1) = (nave.theta(from), nave.theta(to));
                let t1 = t0 + ((t1 - t0 + 180.0).rem_euclid(360.0) - 180.0);
                let (k0, k1) = (nave.depth(from), nave.depth(to));
                let path = nave.arc(t0, t1, 32, |s| lerp(k0, k1, s).min(8.0), |s| lerp(from.y, to.y, s * s * (3.0 - 2.0 * s)));
                slab(&mut b, &path, Kind::Wall, |_| 3.2, |_| -3.2, |_| 2.4, 0.0, 0.4);
            }
            Job::Frame { z } => {
                // a rib: up both walls from where it starts and over the roof
                let p0 = Vec3::new(nave.c.x, 0.0, z);
                let (xa, xb) = (nave.hit(p0, Vec3::X) - 4.0, nave.hit(p0, Vec3::NEG_X) - 4.0);
                let bot = BAY + 160.0 * hash(z.to_bits());
                let spring = ROOF - 110.0;
                let mut pts = vec![Vec3::new(p0.x - xb, bot, z), Vec3::new(p0.x - xb, spring, z)];
                for i in 1..12 {
                    let s = i as f32 / 12.0;
                    pts.push(Vec3::new(lerp(p0.x - xb, p0.x + xa, s), spring + 100.0 * (PI * s).sin().powf(0.6), z));
                }
                pts.push(Vec3::new(p0.x + xa, spring, z));
                pts.push(Vec3::new(p0.x + xa, bot + 60.0 * hash(z.to_bits() + 1), z));
                let n = pts.len();
                for (i, w) in pts.windows(2).enumerate() {
                    let s = i as f32 / (n - 1) as f32;
                    if part.state == State::Broken && (0.3..0.7).contains(&s) {
                        continue;
                    }
                    let c = (w[0] + w[1]) * 0.5;
                    let inw = flat(nave.c - c);
                    let inw = if (w[1] - w[0]).normalize().y.abs() > 0.7 { inw } else { -Vec3::Y };
                    beam(b.t(Kind::Frame), w[0], w[1], Vec3::Z, 4.0, 1.0);
                    beam(b.t(Kind::Frame), w[0] + inw * 7.0, w[1] + inw * 7.0, Vec3::Z, 2.5, 1.0);
                    beam(b.t(Kind::Frame), c + inw * 3.5, c + inw * 3.6, Vec3::Z, 3.0, 1.0);
                }
            }
            Job::Debris { c, r: dr } => {
                // lands on whatever is under it: a terrace or the floor
                let mut y = BAY;
                for &t in &p.terraces {
                    let Job::Terrace { th0, th1, y: ty, depth } = g.parts[t].job else { continue };
                    let th = nave.theta(c);
                    let inside = (th - th0).rem_euclid(360.0) <= (th1 - th0).rem_euclid(360.0);
                    if inside && nave.depth(c) < depth * 0.8 && ty < ROOF - 130.0 {
                        y = y.max(ty);
                    }
                }
                let s = c.x.to_bits() ^ c.z.to_bits();
                column(b.t(Kind::Frame), 3, |q| Vec3::new(c.x, y + q * dr * 1.1, c.z), |q| {
                    blob(dr * lerp(1.4, 0.6, q), dr * 0.7, &[(2.0, 0.15, hash(s) * 6.0)], hash(s + 1) * 3.0, 7)
                });
            }
            Job::Opening { .. } => {}
            Job::Bridge { from, to, sag } => {
                let mid = from.lerp(to, 0.5) - Vec3::Y * sag;
                catwalk(&mut b, &[from, from.lerp(mid, 0.5), mid, mid.lerp(to, 0.5), to], 3.2);
                // later generations propped long spans from below
                let span = plan_dist(from, to);
                if span > 50.0 && sag >= 0.0 {
                    for k in 1..(span / 30.0) as usize + 1 {
                        let q = from.lerp(to, k as f32 / ((span / 30.0) as usize + 1) as f32) - Vec3::Y * (sag + 2.5);
                        if q.y - BAY > 6.0 {
                            block(b.t(Kind::Mid), Vec3::new(q.x, BAY, q.z), to - from, 0.6, 0.6, q.y - BAY);
                        }
                    }
                }
            }
            Job::Deck { v, out, .. } => {
                // hung off the shield's back on brackets
                let a = deck_point(&f, g, pi, 0.0);
                let bq = deck_point(&f, g, pi, 1.0);
                let back = -flat(f.a);
                let path = vec![a, a.lerp(bq, 0.5), bq];
                sweep(b.t(Kind::Mid), &path, true, |_| vec![v2(0.0, 0.0), v2(-out, 0.0), v2(-out, -0.8), v2(0.0, -0.8)]);
                let _ = v;
                let n = (a.distance(bq) / 8.0) as usize + 1;
                for k in 0..=n {
                    let q = a.lerp(bq, k as f32 / n as f32);
                    beam(b.t(Kind::Mid), q + back * (out - 1.0) - Vec3::Y * 0.8, q - Vec3::Y * (out * 0.8), bq - a, 0.5, 0.5);
                    cuboid(b.t(Kind::Mid), q + back * (out - 0.3) + Vec3::Y * 0.6, Vec3::Y.cross(back) * 0.15, Vec3::Y * 0.6, back * 0.15);
                }
            }
            Job::Scaffold { s, reach, w } => {
                // a deck out from the terrace's lip on posts down to whatever is below
                let t = part.serves.unwrap();
                let Job::Terrace { y, .. } = g.parts[t].job else { unreachable!() };
                let lp = lip(&nave, g, t, s, 0.0);
                let out = scaffold_out(&nave, g, t, s);
                let across = out.cross(Vec3::Y);
                cuboid(b.t(Kind::Mid), lp + out * (reach * 0.5) - Vec3::Y * 0.4, out * (reach * 0.5 + 1.0), Vec3::Y * 0.4, across * (w * 0.5));
                for i in 0..3 {
                    for e in [-1.0f32, 1.0] {
                        let q = lp + out * (reach * (0.3 + 0.35 * i as f32)) + across * (e * (w * 0.5 - 0.5));
                        let below = (y - BAY).min(60.0);
                        block(b.t(Kind::Mid), q - Vec3::Y * below, out, 0.5, 0.5, below - 0.8);
                        beam(b.t(Kind::Mid), q - Vec3::Y * 0.8, q - Vec3::Y * (below * 0.4) - out * 4.0, across, 0.3, 0.3);
                    }
                }
            }
            Job::Foundry => {
                // a doorway cut into the bank's plinth (or its base), a ramp up to it, a flue
                let Job::Bank { c, r: rr, plinth, .. } = g.parts[part.serves.unwrap()].job else { unreachable!() };
                let out = flat(nave.c - c);
                let out = if out.length() < 0.5 { h } else { out };
                let face = c + out * (rr + 6.0 + 0.2);
                let floor_y = BAY + plinth.max(0.0);
                cuboid(b.t(Kind::Vessel), face + Vec3::Y * (plinth.max(8.0) * 0.4 + (floor_y - BAY) * 0.0), out * 0.3, Vec3::Y * (plinth.max(8.0) * 0.4), out.cross(Vec3::Y) * 5.0);
                for e in [-1.0f32, 1.0] {
                    let side = out.cross(Vec3::Y) * (e * 5.6);
                    block(b.t(Kind::Mid), face + side + Vec3::new(0.0, BAY - face.y, 0.0), out, 0.8, 0.8, plinth.max(8.0) * 0.85);
                }
                if plinth > 6.0 {
                    let path = vec![face + out * (plinth * 2.2) + Vec3::new(0.0, BAY - face.y, 0.0), face + out * 1.0 + Vec3::new(0.0, floor_y - face.y, 0.0)];
                    catwalk(&mut b, &path, 6.0);
                }
                block(b.t(Kind::Mid), c + out * (rr * 0.6) + Vec3::Y * plinth, out, 1.5, 1.5, 70.0);
            }
            Job::Shack { c, sx, sz, h: sh, yaw } => {
                let (sn, cs) = yaw.sin_cos();
                let rot = |x: f32, z: f32| Vec3::new(x * cs - z * sn, 0.0, x * sn + z * cs);
                let corners = [(-0.5f32, -0.5f32), (0.5, -0.45), (0.45, 0.5), (-0.5, 0.42)];
                let foot: Vec<Vec3> = corners.iter().map(|(x, z)| c + rot(x * sx, z * sz)).collect();
                let head: Vec<Vec3> = corners.iter().map(|(x, z)| c + rot(x * sx * 0.95, z * sz * 0.95) + Vec3::Y * (sh * if *x > 0.0 { 0.65 } else { 1.0 })).collect();
                b.t(Kind::Mid).loft(&[foot, head], true);
            }
        }
    }
    // cables between neighbouring dwellings and up to the wall
    let shacks: Vec<Vec3> = g.parts.iter().filter_map(|p| if let Job::Shack { c, h, .. } = p.job { Some(c + Vec3::Y * h) } else { None }).collect();
    for k in 0..shacks.len().saturating_sub(1) {
        let (a0, a1) = (shacks[k], shacks[k + 1]);
        if hash(k as u32 + 900 + seed) < 0.7 && a0.distance(a1) < 45.0 {
            cable(b.t(Kind::Mid), a0, a1, 2.5);
        }
    }
    (b, f, hatch)
}

// ------------------------------------------------------------------------------------------------- views

/// The built room's triangles bucketed on a plan grid, for casting sight lines against what was really built
/// (the vehicle itself and the floor left out: the views look at the one and stand over the other).
struct Occ {
    tris: Vec<[Vec3; 3]>,
    cells: std::collections::HashMap<(i32, i32), Vec<u32>>,
}

const CELL: f32 = 24.0;

impl Occ {
    fn new(parts: &[(Kind, Tris)]) -> Self {
        let mut occ = Occ { tris: Vec::new(), cells: Default::default() };
        for (k, t) in parts {
            if matches!(k, Kind::Vessel | Kind::Scorch | Kind::Glow | Kind::BoreGlow | Kind::Floor) {
                continue;
            }
            for tri in &t.0 {
                if tri.iter().all(|p| p.y < BAY + 0.6) {
                    continue;
                }
                let i = occ.tris.len() as u32;
                occ.tris.push(*tri);
                let lo = tri[0].min(tri[1]).min(tri[2]);
                let hi = tri[0].max(tri[1]).max(tri[2]);
                for cx in (lo.x / CELL).floor() as i32..=(hi.x / CELL).floor() as i32 {
                    for cz in (lo.z / CELL).floor() as i32..=(hi.z / CELL).floor() as i32 {
                        occ.cells.entry((cx, cz)).or_default().push(i);
                    }
                }
            }
        }
        occ
    }

    /// The distance to the first triangle along a ray (unit dir), up to max.
    fn hit(&self, o: Vec3, d: Vec3, max: f32) -> Option<f32> {
        let mut best = max;
        let (mut cx, mut cz) = ((o.x / CELL).floor() as i32, (o.z / CELL).floor() as i32);
        let step = |v: f32| if v > 0.0 { 1 } else { -1 };
        let (sx, sz) = (step(d.x), step(d.z));
        let next = |c: i32, s: i32, p: f32, v: f32| {
            if v.abs() < 1e-6 {
                f32::MAX
            } else {
                ((c + if s > 0 { 1 } else { 0 }) as f32 * CELL - p) / v
            }
        };
        let (mut tx, mut tz) = (next(cx, sx, o.x, d.x), next(cz, sz, o.z, d.z));
        let (dx, dz) = (if d.x.abs() < 1e-6 { f32::MAX } else { CELL / d.x.abs() }, if d.z.abs() < 1e-6 { f32::MAX } else { CELL / d.z.abs() });
        loop {
            if let Some(list) = self.cells.get(&(cx, cz)) {
                for &i in list {
                    let [a, b, c] = self.tris[i as usize];
                    let (e1, e2) = (b - a, c - a);
                    let p = d.cross(e2);
                    let det = e1.dot(p);
                    if det.abs() < 1e-9 {
                        continue;
                    }
                    let inv = 1.0 / det;
                    let s = o - a;
                    let u = s.dot(p) * inv;
                    if !(0.0..=1.0).contains(&u) {
                        continue;
                    }
                    let q = s.cross(e1);
                    let v = d.dot(q) * inv;
                    if v < 0.0 || u + v > 1.0 {
                        continue;
                    }
                    let t = e2.dot(q) * inv;
                    if t > 0.05 && t < best {
                        best = t;
                    }
                }
            }
            let t1 = tx.min(tz);
            if best <= t1 || t1 >= max {
                break;
            }
            if tx < tz {
                tx += dx;
                cx += sx;
            } else {
                tz += dz;
                cz += sz;
            }
        }
        (best < max).then_some(best)
    }

    /// Whether a point is in sight from an eye, nothing built between (within a margin of the point).
    fn sees(&self, eye: Vec3, q: Vec3, margin: f32) -> bool {
        let v = q - eye;
        let l = v.length();
        l < margin || self.hit(eye, v / l, l - margin).is_none()
    }

    /// The share of a view (16:9, vertical fov) that something built fills closer than near.
    fn crowd(&self, eye: Vec3, to: Vec3, fov: f32, near: f32) -> f32 {
        let fwd = (to - eye).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let ty = (fov.to_radians() * 0.5).tan();
        let tx = ty * 16.0 / 9.0;
        let (nx, ny) = (12, 7);
        let mut n = 0;
        for i in 0..nx {
            for j in 0..ny {
                let x = (i as f32 + 0.5) / nx as f32 * 2.0 - 1.0;
                let y = (j as f32 + 0.5) / ny as f32 * 2.0 - 1.0;
                let d = (fwd + right * (x * tx) + up * (y * ty)).normalize();
                if self.hit(eye, d, near).is_some() {
                    n += 1;
                }
            }
        }
        n as f32 / (nx * ny) as f32
    }
}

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

/// The launch nave for a seed: the part graph placed, decayed, adapted, built; the four views found from it.
pub fn launch_bay(seed: u32) -> Layout {
    let mut plan = place(seed);
    decay(&mut plan, seed);
    adapt(&mut plan, seed);
    let (b, f, hatch) = build(&plan, seed);
    let parts = b.done();
    let occ = Occ::new(&parts);
    let g = &plan.g;
    let nave = plan.nave;
    let Job::Balcony { th: th_b, y: y_b } = g.parts[plan.balcony].job else { unreachable!() };
    let Job::Tunnel { mouth, .. } = g.parts[plan.tunnel].job else { unreachable!() };
    let Job::Vessel { len, tilt, launch_tilt, pivot, .. } = g.parts[plan.vessel].job else { unreachable!() };
    let outline = f.outline();
    let vc = outline.iter().copied().sum::<Vec3>() / outline.len() as f32;
    // what the views can have in front of the vehicle, and what can block them (vertical cylinders)
    let mut layers: Vec<Vec3> = plan.terraces.iter().flat_map(|&t| [lip(&nave, g, t, 0.25, 0.0), lip(&nave, g, t, 0.75, 0.0)]).collect();
    let mut blockers: Vec<(Vec3, f32, f32, f32)> = Vec::new();
    for p in &g.parts {
        match p.job {
            Job::Bank { c, r, h, plinth, flywheel } => {
                let top = plinth + if flywheel { h } else { r * 2.3 + 8.0 };
                layers.push(c + Vec3::Y * top);
                blockers.push((c, r + 2.0, BAY, BAY + top));
            }
            Job::Stack { c, r, h } => {
                layers.push(c + Vec3::Y * (h * 0.5));
                if p.state != State::Toppled {
                    blockers.push((c, r + 5.0, BAY, BAY + h));
                }
            }
            Job::Feed { y, .. } => {
                // its riser off the bank
                if let Job::Bank { c, r, h, plinth, flywheel } = g.parts[p.serves.unwrap()].job {
                    let top = BAY + plinth + if flywheel { h } else { r * 2.3 + 8.0 };
                    blockers.push((c, 5.0, top.min(y), top.max(y)));
                }
            }
            Job::Tower { foot, top } => {
                layers.push(Vec3::new(foot.x, top, foot.z));
                blockers.push((foot, 8.0, BAY, top));
            }
            Job::Arm { from, to, .. } => layers.push(from.lerp(to, 0.5)),
            Job::Module { c, r, len, .. } if p.state != State::Gone => blockers.push((c, r.max(len * 0.5) + 3.0, c.y - r - 3.0, c.y + r + 3.0)),
            Job::Shack { c, sx, sz, h, .. } => {
                layers.push(c);
                blockers.push((c, sx.max(sz) + 2.0, c.y - 1.0, c.y + h + 1.0));
            }
            Job::Scaffold { .. } | Job::Deck { .. } | Job::Bridge { .. } => {}
            _ => {}
        }
    }
    let count_layers = |eye: Vec3, to: Vec3, fov: f32| {
        let dv = eye.distance(vc);
        layers
            .iter()
            .filter(|&&q| {
                let (_, e, ok) = framing(eye, to, fov, &[q]);
                ok && e < 0.95 && eye.distance(q) > 25.0 && eye.distance(q) < dv - 25.0
            })
            .count()
            .min(6)
    };

    // how much of the vehicle's outline an eye sees past the machines
    let seen = |eye: Vec3| outline.iter().filter(|&&q| occ.sees(eye, q, 6.0)).count() as f32 / outline.len() as f32;
    // nothing big right in front of an eye
    let uncluttered = |eye: Vec3, to: Vec3, fov: f32, near: f32| {
        blockers.iter().all(|&(c, r, y0, y1)| {
            let q = Vec3::new(c.x, eye.y.clamp(y0, y1), c.z);
            let (_, e, ok) = framing(eye, to, fov, &[q]);
            eye.distance(q) - r > near || !ok || e > 1.15
        })
    };

    // start: the figure at the balcony's lip, high on the far end. The view runs down the nave over the machines
    // to the vehicle; the eye stands off to the figure's side, back and up, so the figure is small at the edge
    let start = nave.inset(th_b, 16.2, y_b);
    let aim = vc;
    let v = flat(aim - start);
    let right = v.cross(Vec3::Y);
    // stand off to either side, back and up; keep the eye that sees the most of the vehicle with least in its face
    let mut pick = (f32::MIN, start - v * 12.0 + Vec3::Y * 9.0);
    for s in [1.0f32, -1.0] {
        for ang in [20.0f32, 30.0, 40.0, 50.0] {
            for (back, up) in [(10.0, 7.0), (12.0, 9.0), (15.0, 12.0)] {
                let a = ang.to_radians();
                let eye = start - (v * a.cos() + right * (s * a.sin())) * back + Vec3::Y * up;
                if nave.k(eye) > 0.98 {
                    continue;
                }
                let (_, ef, okf) = framing(eye, aim, 58.0, &[start + Vec3::Y * 1.5]);
                if !okf || ef > 0.97 {
                    continue;
                }
                let score = seen(eye) * 6.0 - occ.crowd(eye, aim, 58.0, 70.0) * 8.0 - (ang - 35.0).abs() / 60.0;
                if score > pick.0 {
                    pick = (score, eye);
                }
            }
        }
    }
    let start_eye = pick.1;
    let dist = flat(aim - start_eye).length().max(1.0);
    let drop = (start_eye.y - aim.y).min(dist * 0.32);
    let start_to = start_eye + flat(aim - start_eye) * dist - Vec3::Y * drop;

    // wide: low or mid, from the far end of the nave, looking along it at the vehicle with the bore beyond and the
    // machines between, a little upward so the height reads
    let far = nave.hit(pivot.with_y(0.0), -f.a.with_y(0.0));
    let back = -flat(f.a);
    let wide_to = vc.lerp(mouth, 0.3) + Vec3::Y * 30.0;
    let mut wide = (f32::MIN, pivot + back * (far * 0.8));
    for k in 0..=8 {
        for j in 0..=10 {
            for y in [40.0, 90.0, 140.0, 190.0, 240.0] {
                let along = lerp(far - 25.0, f.rs + 120.0, k as f32 / 8.0);
                let lat = lerp(-0.8, 0.8, j as f32 / 10.0) * nave.rb;
                let eye = Vec3::new(pivot.x, BAY + y, pivot.z) + back * along + nave.ay * lat;
                if nave.k(eye) > 0.95 {
                    continue;
                }
                // hard limits would leave a crowded seed with no view at all: weigh them instead
                let sn = seen(eye);
                let crowd = occ.crowd(eye, wide_to, 68.0, 70.0);
                let near = if uncluttered(eye, wide_to, 68.0, 70.0) { 0.0 } else { 1.5 };
                let (fv, ev, ok) = framing(eye, wide_to, 68.0, &outline);
                if !ok || ev > 0.88 {
                    continue;
                }
                let (_, em, okm) = framing(eye, wide_to, 68.0, &[mouth]);
                let score = -(fv - 0.33).abs() * 8.0
                    + if okm && em < 0.9 { 2.0 } else { 0.0 }
                    + count_layers(eye, wide_to, 68.0) as f32 * 0.5
                    - (y - 90.0).abs() / 120.0
                    + sn * 8.0
                    - crowd * 20.0
                    - near;
                if score > wide.0 {
                    wide = (score, eye);
                }
            }
        }
    }

    // ref: from a mid-height ledge (a terrace's edge), machinery and gantries layered in front of the tall disc,
    // the bore beyond; the vehicle about half the frame's height
    let overhung = |eye: Vec3| {
        let th = nave.theta(eye);
        let inn = nave.depth(eye);
        plan.terraces.iter().any(|&t| {
            let Job::Terrace { th0, th1, y, depth } = g.parts[t].job else { return false };
            let inside = (th - th0).rem_euclid(360.0) <= (th1 - th0).rem_euclid(360.0);
            inside && y > eye.y + 1.0 && inn < depth + 6.0
        })
    };
    let mut cands = Vec::new();
    for &t in &plan.terraces {
        for k in 0..=8 {
            for up in [3.0, 15.0, 30.0] {
                let e = lip(&nave, g, t, k as f32 / 8.0, 0.5) + Vec3::Y * up;
                if (BAY + 30.0..BAY + 260.0).contains(&e.y) {
                    cands.push(e);
                }
            }
        }
    }
    // and mid-height ledges on the walls further off, with the machines between
    for k in 0..120 {
        let th = k as f32 * 3.0;
        for y in [40.0, 80.0, 120.0, 160.0] {
            let e = nave.inset(th, 8.0, BAY + y);
            if plan_dist(e, vc) > 150.0 && plan_dist(e, mouth) > 150.0 {
                cands.push(e);
            }
        }
    }
    let mut best = (f32::MIN, cands.first().copied().unwrap_or(wide.1), vc, 60.0);
    for &eye in &cands {
        if overhung(eye) || !uncluttered(eye, vc, 70.0, 45.0) || occ.crowd(eye, vc, 62.0, 45.0) > 0.12 {
            continue;
        }
        let sn = seen(eye);
        if sn < 0.6 {
            continue;
        }
        for to in [vc, vc.lerp(mouth, 0.2), vc.lerp(hatch, 0.25)] {
            for fov in [55.0f32, 62.0, 70.0] {
                let (fv, ev, ok) = framing(eye, to, fov, &outline);
                if !ok || ev > 0.92 {
                    continue;
                }
                let (_, em, okm) = framing(eye, to, fov, &[mouth]);
                let score = -(fv - 0.5).abs() * 12.0 + if okm && em < 0.95 { 1.5 } else { 0.0 } + count_layers(eye, to, fov) as f32 * 0.8
                    - (fov - 55.0) / 15.0 * 0.4
                    + sn * 4.0;
                if score > best.0 {
                    best = (score, eye, to, fov);
                }
            }
        }
    }

    // plan: north up, framed on the room
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for k in 0..90 {
        let p = nave.at(k as f32 * 4.0, 1.0, 0.0);
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let pcen = (lo + hi) * 0.5;
    let ph = (hi.z - lo.z).max((hi.x - lo.x) * 9.0 / 16.0) + 150.0;

    // the graph, for reading
    let mut notes = String::new();
    let Job::Shield { r: rs, .. } = g.parts[plan.vessel + 1].job else { unreachable!() };
    let adaptations: Vec<&str> = g.parts.iter().filter_map(|p| if let Layer::Adapt(_, u) = p.layer { Some(u) } else { None }).collect();
    let mut uses = adaptations.clone();
    uses.dedup();
    let _ = writeln!(
        notes,
        "launch nave, seed {seed}: {} parts; entry vehicle: shield {:.0} m across, stern to shield {len:.0} m, trunnions {:.0} m \
         up, frozen at {:.1} of {:.1} degrees when SOLUS turned; nave {:.0} x {:.0} m, {:.0} m tall; terraces on the {} wall; \
         ref fov {:.0}",
        g.parts.len(),
        2.0 * rs,
        pivot.y - BAY,
        tilt.to_degrees(),
        launch_tilt.to_degrees(),
        2.0 * nave.ra,
        2.0 * nave.rb,
        ROOF - BAY,
        if plan.sgn > 0.0 { "left" } else { "right" },
        best.3
    );
    let _ = writeln!(notes, "layers: original (decayed state if any), decay, adapt <generation>: <robot use>");
    for (i, p) in g.parts.iter().enumerate() {
        let role = format!("{:?}", p.job);
        let role = role.split([' ', '{', '(']).next().unwrap_or("");
        let serves = p.serves.map(|s| format!("serves #{s}")).unwrap_or_default();
        let layer = match p.layer {
            Layer::Original if p.state == State::Working || p.state == State::Docked => "original".to_string(),
            Layer::Original => format!("original, {:?}", p.state).to_lowercase(),
            Layer::Decay => "decay".to_string(),
            Layer::Adapt(generation, used) => format!("adapt {generation}: {used}"),
        };
        let detail = match p.job {
            Job::Vessel { .. } | Job::Shield { .. } | Job::Pod { .. } | Job::Tunnel { .. } | Job::Bank { .. } | Job::Stack { .. } => {
                format!("{:.1?}", p.job)
            }
            _ => String::new(),
        };
        let _ = writeln!(notes, "#{i:<3} {role:<9} {serves:<11} {layer:<44} {detail}");
    }
    Layout {
        parts,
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
