//! The launch bay: the generator's first space recipe, and the great hall's content (seed 2, the approved grey-box
//! layout D2). The bay is the launch nave of the embassy's entry vehicle.
//!
//! The vehicle is not a rocket: a magnetic launcher throws it out of the ship, nearly sideways through the end wall of
//! a tall nave, so its job is to enter a planet's atmosphere and land the embassy. A huge blunt heat shield leads and
//! stands on its edge facing the bore; the payload (habitat, pods, folded landing legs) sits behind it and tapers to a
//! stern the launcher's sled pushes on.
//!
//! The place is a graph of parts, each with a job, in three layers (see `recipe`):
//!   original: every part with its job, clean and purposeful, placed in the order the jobs depend on each other (the
//!     machine; what serves it: bore, coils, banks, feeds, coolant stacks, gantries, balcony, terraces, ramps; the
//!     ship's frames);
//!   decay: the launch froze when SOLUS turned, centuries ago, and the bay has been in disarray since;
//!   adaptation: what the robots made of it since, in generations, each built on the last: thinner, rougher, boxy and
//!     bracketed on, making walkways, passages and openings the original never had.
//!
//! The sim owns the parts list and derives from it the walkable solids (`route`) and the scene data the renderer
//! turns into meshes (the parts themselves and the walkways). All maths is f64 and seeded, so every machine builds
//! the same bay. Coordinates here are the bay's own frame (the nave's middle at x = z = 0, its floor at `BAY`);
//! `Bay::origin` is where that frame's origin stands in the world, chosen so the control balcony's floor is y = 0
//! (where every fighter starts).

pub mod recipe;
pub mod route;

use crate::math::V3;
use std::f64::consts::PI;
use std::sync::OnceLock;

pub use route::{Walk, WalkKind};

/// The seed of the great hall: the approved grey-box layout D2.
pub const SEED: u32 = 2;

/// The bottom of the void under everything, in the bay's frame.
pub const FLOOR: f64 = -175.0;
/// The roof.
pub const ROOF: f64 = 440.0;
/// The nave's floor.
pub const BAY: f64 = -60.0;
/// How far the stern hangs behind the trunnions.
pub const STERN: f64 = 10.0;
/// The ship's frame stations along its length (z): the ship's spacing, whatever room they cross.
pub const STATIONS: [f64; 11] = [-318.0, -262.0, -205.0, -131.0, -66.0, -9.0, 58.0, 113.0, 189.0, 247.0, 309.0];

// ------------------------------------------------------------------------------------------------- small maths

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// The integer hash behind every seeded choice: the same bits on every machine.
pub fn hash(i: u32) -> f64 {
    let mut x = i.wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xFF_FFFF) as f64 / 16_777_216.0
}

/// The recipe's dice: a counter through `hash`.
pub struct Dice(pub u32);

impl Dice {
    pub fn f(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(1);
        hash(self.0)
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        lerp(a, b, self.f())
    }
    pub fn int(&mut self, a: u32, b: u32) -> u32 {
        a + ((b - a + 1) as f64 * self.f()).min((b - a) as f64) as u32
    }
    pub fn sign(&mut self) -> f64 {
        if self.f() < 0.5 { 1.0 } else { -1.0 }
    }
}

pub const Y: V3 = V3 { x: 0.0, y: 1.0, z: 0.0 };

/// Level and of unit length (zero stays zero).
pub fn flat(v: V3) -> V3 {
    V3::new(v.x, 0.0, v.z).normalize()
}

pub fn plan_dist(a: V3, b: V3) -> f64 {
    (a.x - b.x).hypot(a.z - b.z)
}

/// Turned about the upright by `a` radians, as glam's `Quat::from_rotation_y(a) * v`.
pub fn rot_y(v: V3, a: f64) -> V3 {
    let (s, c) = a.sin_cos();
    V3::new(v.x * c + v.z * s, v.y, -v.x * s + v.z * c)
}

/// Two directions square to `a` and to each other.
pub fn basis(a: V3) -> (V3, V3) {
    let u = if a.y.abs() < 0.9 { a.cross(Y) } else { a.cross(V3::new(1.0, 0.0, 0.0)) }.normalize();
    (u, a.cross(u).normalize())
}

/// The angle a - b brought into -PI..PI.
pub fn wrap(a: f64) -> f64 {
    (a + PI).rem_euclid(2.0 * PI) - PI
}

// ------------------------------------------------------------------------------------------------- the graph

/// What a part is for, and the parameters its job sets.
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    // the machine
    /// lands the embassy on a planet: trunnion point, launch direction in plan, stern-to-shield length, frozen tilt
    /// and full launch tilt (both from upright)
    Vessel { pivot: V3, h: V3, len: f64, tilt: f64, launch_tilt: f64 },
    /// takes the heat of entry, leading: radius, how far the dish bulges forward
    Shield { r: f64, dish: f64 },
    /// a payload module behind the shield: angle round the axis, offset from it, radius, span along the axis
    Pod { phi: f64, off: f64, r: f64, d0: f64, d1: f64, habitat: bool },
    /// a landing leg folded against the payload: angle round the axis
    Leg { phi: f64 },
    /// the stern: thrust plate, socket and lugs the launcher's sled takes hold of
    Sled,
    /// holds the vehicle at the stern from below and behind, and swings it from upright to the launch tilt
    Cradle { arm: f64 },
    // what serves it
    /// the room: a tall hull space of the ship, long along the launch line
    Nave,
    /// the bore the vehicle launches through, on the full-tilt line through the trunnions, as wide as the shield
    Tunnel { mouth: V3, dir: V3, r: f64 },
    /// a launch coil at distance d along the bore, l long
    Coil { d: f64, l: f64 },
    /// stores the launch energy and feeds the coils: base centre, radius, height, flywheel stack or loop, plinth
    Bank { c: V3, r: f64, h: f64, flywheel: bool, plinth: f64 },
    /// carries a bank's charge to the bore collar: the side wall it runs along, its height there
    Feed { side: f64, y: f64 },
    /// takes the coils' heat out: base, radius, height
    Stack { c: V3, r: f64, h: f64 },
    /// a service port on the payload: distance along the axis, angle round it, how far its housing stands out
    Port { d: f64, phi: f64, loading: bool, pod: f64 },
    /// a gantry tower beside the vehicle carrying a service arm: foot, top
    Tower { foot: V3, top: f64 },
    /// a swinging service arm from its tower (or the loading terrace) to the port, in its docked pose
    Arm { from: V3, to: V3, bow: V3 },
    /// where the launch was run from: angle on the wall, height
    Balcony { th: f64, y: f64 },
    /// stages cargo: wall stretch (degrees), height, how deep it reaches
    Terrace { th0: f64, th1: f64, y: f64, depth: f64 },
    /// a cargo module for the vehicle: centre, axis, radius, length
    Module { c: V3, axis: V3, r: f64, len: f64 },
    /// freight ramp along the wall: from point to point
    Ramp { from: V3, to: V3 },
    /// a hull frame of the ship crossing the nave at station z
    Frame { z: f64 },
    // decay
    /// what fell
    Debris { c: V3, r: f64 },
    // adaptation
    /// a doorway cut into a pod's hull: distance along the axis, angle round it
    Opening { pod: usize, d: f64, phi: f64 },
    /// a walkway between two points, improvised
    Bridge { from: V3, to: V3, sag: f64 },
    /// a deck hung off the shield's back: height across the disc (w), lateral middle, half width, how far out
    Deck { v: f64, mid: f64, half: f64, out: f64 },
    /// a deck pushed out from a terrace's lip on posts: where along it, how far out, how wide
    Scaffold { s: f64, reach: f64, w: f64 },
    /// a doorway and ramp cut into a dead bank
    Foundry,
    /// a dwelling
    Shack { c: V3, sx: f64, sz: f64, h: f64, yaw: f64 },
}

impl Job {
    /// The part's role, as a word.
    pub fn role(&self) -> &'static str {
        match self {
            Job::Vessel { .. } => "vessel",
            Job::Shield { .. } => "shield",
            Job::Pod { .. } => "pod",
            Job::Leg { .. } => "leg",
            Job::Sled => "sled",
            Job::Cradle { .. } => "cradle",
            Job::Nave => "nave",
            Job::Tunnel { .. } => "tunnel",
            Job::Coil { .. } => "coil",
            Job::Bank { .. } => "bank",
            Job::Feed { .. } => "feed",
            Job::Stack { .. } => "stack",
            Job::Port { .. } => "port",
            Job::Tower { .. } => "tower",
            Job::Arm { .. } => "arm",
            Job::Balcony { .. } => "balcony",
            Job::Terrace { .. } => "terrace",
            Job::Module { .. } => "module",
            Job::Ramp { .. } => "ramp",
            Job::Frame { .. } => "frame",
            Job::Debris { .. } => "debris",
            Job::Opening { .. } => "opening",
            Job::Bridge { .. } => "bridge",
            Job::Deck { .. } => "deck",
            Job::Scaffold { .. } => "scaffold",
            Job::Foundry => "foundry",
            Job::Shack { .. } => "shack",
        }
    }
    /// Every number of the job, in order (for the fingerprint).
    pub fn numbers(&self) -> Vec<f64> {
        let v = |p: &V3| [p.x, p.y, p.z];
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        match self {
            Job::Vessel { pivot, h, len, tilt, launch_tilt } => {
                [v(pivot).as_slice(), &v(h), &[*len, *tilt, *launch_tilt]].concat()
            }
            Job::Shield { r, dish } => vec![*r, *dish],
            Job::Pod { phi, off, r, d0, d1, habitat } => vec![*phi, *off, *r, *d0, *d1, b(*habitat)],
            Job::Leg { phi } => vec![*phi],
            Job::Sled | Job::Nave | Job::Foundry => vec![],
            Job::Cradle { arm } => vec![*arm],
            Job::Tunnel { mouth, dir, r } => [v(mouth).as_slice(), &v(dir), &[*r]].concat(),
            Job::Coil { d, l } => vec![*d, *l],
            Job::Bank { c, r, h, flywheel, plinth } => [v(c).as_slice(), &[*r, *h, b(*flywheel), *plinth]].concat(),
            Job::Feed { side, y } => vec![*side, *y],
            Job::Stack { c, r, h } => [v(c).as_slice(), &[*r, *h]].concat(),
            Job::Port { d, phi, loading, pod } => vec![*d, *phi, b(*loading), *pod],
            Job::Tower { foot, top } => [v(foot).as_slice(), &[*top]].concat(),
            Job::Arm { from, to, bow } => [v(from), v(to), v(bow)].concat(),
            Job::Balcony { th, y } => vec![*th, *y],
            Job::Terrace { th0, th1, y, depth } => vec![*th0, *th1, *y, *depth],
            Job::Module { c, axis, r, len } => [v(c).as_slice(), &v(axis), &[*r, *len]].concat(),
            Job::Ramp { from, to } => [v(from), v(to)].concat(),
            Job::Frame { z } => vec![*z],
            Job::Debris { c, r } => [v(c).as_slice(), &[*r]].concat(),
            Job::Opening { pod, d, phi } => vec![*pod as f64, *d, *phi],
            Job::Bridge { from, to, sag } => [v(from).as_slice(), &v(to), &[*sag]].concat(),
            Job::Deck { v: vv, mid, half, out } => vec![*vv, *mid, *half, *out],
            Job::Scaffold { s, reach, w } => vec![*s, *reach, *w],
            Job::Shack { c, sx, sz, h, yaw } => [v(c).as_slice(), &[*sx, *sz, *h, *yaw]].concat(),
        }
    }
}

/// What time did to a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Working,
    Dead,
    Docked,
    Swung(f64),
    Collapsed,
    Fallen,
    Toppled,
    Gone,
    Broken,
}

/// Which layer of the place's story a part belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layer {
    Original,
    Decay,
    /// built by the robots, in a generation (1 the oldest), for a use of theirs
    Adapt(u8, &'static str),
}

#[derive(Clone, Debug)]
pub struct Part {
    pub job: Job,
    /// the part whose job this one's serves
    pub serves: Option<usize>,
    pub state: State,
    pub layer: Layer,
}

#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub parts: Vec<Part>,
}

impl Graph {
    pub fn add(&mut self, job: Job, serves: Option<usize>) -> usize {
        self.parts.push(Part { job, serves, state: State::Working, layer: Layer::Original });
        self.parts.len() - 1
    }
    pub fn decay(&mut self, job: Job, serves: Option<usize>) -> usize {
        let i = self.add(job, serves);
        self.parts[i].layer = Layer::Decay;
        self.parts[i].state = State::Fallen;
        i
    }
    pub fn adapt(&mut self, job: Job, serves: Option<usize>, generation: u8, used: &'static str) -> usize {
        let i = self.add(job, serves);
        self.parts[i].layer = Layer::Adapt(generation, used);
        i
    }
    pub fn find(&self, f: impl Fn(&Job) -> bool) -> Vec<usize> {
        (0..self.parts.len()).filter(|&i| f(&self.parts[i].job)).collect()
    }
}

// ------------------------------------------------------------------------------------------------- the nave

/// The nave: a rounded rectangle in plan (a superellipse, exponent n), long along ax.
#[derive(Clone, Copy, Debug)]
pub struct Nave {
    pub c: V3,
    pub ax: V3,
    pub ay: V3,
    pub ra: f64,
    pub rb: f64,
    pub n: f64,
}

impl Nave {
    /// The point at angle th (degrees, a parameter round the wall) scaled by k, at height y.
    pub fn at(&self, th: f64, k: f64, y: f64) -> V3 {
        let (s, c) = th.to_radians().sin_cos();
        let e = 2.0 / self.n;
        self.c
            + self.ax * (self.ra * k * c.signum() * c.abs().powf(e))
            + self.ay * (self.rb * k * s.signum() * s.abs().powf(e))
            + Y * y
    }
    pub fn local(&self, p: V3) -> (f64, f64) {
        let d = p - self.c;
        (d.dot(self.ax), d.dot(self.ay))
    }
    pub fn theta(&self, p: V3) -> f64 {
        let (x, z) = self.local(p);
        let e = self.n / 2.0;
        let (cx, sz) = (x.signum() * (x / self.ra).abs().powf(e), z.signum() * (z / self.rb).abs().powf(e));
        sz.atan2(cx).to_degrees()
    }
    /// 1 on the wall, less inside
    pub fn k(&self, p: V3) -> f64 {
        let (x, z) = self.local(p);
        ((x / self.ra).abs().powf(self.n) + (z / self.rb).abs().powf(self.n)).powf(1.0 / self.n)
    }
    pub fn radius(&self, th: f64) -> f64 {
        (self.at(th, 1.0, 0.0) - self.c).length()
    }
    /// How far from p along plan direction d the wall is (the last crossing out).
    pub fn hit(&self, p: V3, d: V3) -> f64 {
        let d = flat(d);
        let inside = |t: f64| self.k(p + d * t) < 1.0;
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
    /// How many degrees of th make m metres of wall at th.
    pub fn span(&self, th: f64, m: f64) -> f64 {
        m / (self.at(th + 0.5, 1.0, 0.0) - self.at(th - 0.5, 1.0, 0.0)).length().max(1e-3)
    }
    /// The wall's inward normal at th.
    pub fn inward(&self, th: f64) -> V3 {
        let t = self.at(th + 0.3, 1.0, 0.0) - self.at(th - 0.3, 1.0, 0.0);
        let n = flat(Y.cross(t));
        if n.dot(self.c - self.at(th, 1.0, 0.0)) < 0.0 { -n } else { n }
    }
    /// The point d metres in from the wall at th, at height y.
    pub fn inset(&self, th: f64, d: f64, y: f64) -> V3 {
        self.at(th, 1.0, y) + self.inward(th) * d
    }
    /// How far in from the wall a point is (roughly).
    pub fn depth(&self, p: V3) -> f64 {
        (1.0 - self.k(p)) * self.radius(self.theta(p))
    }
    pub fn arc(&self, th0: f64, th1: f64, n: usize, d: impl Fn(f64) -> f64, y: impl Fn(f64) -> f64) -> Vec<V3> {
        (0..=n)
            .map(|i| {
                let s = i as f64 / n as f64;
                self.inset(lerp(th0, th1, s), d(s), y(s))
            })
            .collect()
    }
}

/// A payload pod's radius along its span: rounded ends.
pub fn pod_profile(s: f64) -> f64 {
    (PI * s).sin().max(0.0).powf(0.18)
}

/// How far the shield's back reaches behind its base plane, at radius rho.
pub fn shield_back(rs: f64, rho: f64) -> f64 {
    9.0 + rs * 0.16 * (1.0 - rho / rs).max(0.0)
}

/// A rounded width profile along 0..1: a at the start, swelling to m at `peak`, easing to b at the end.
pub fn lobe(s: f64, a: f64, m: f64, peak: f64, b: f64) -> f64 {
    if s < peak {
        a + (m - a) * (0.5 * PI * s / peak).sin().powf(0.6)
    } else {
        b + (m - b) * (0.5 * PI * (1.0 - s) / (1.0 - peak)).sin().powf(0.6)
    }
}

/// How far a terrace reaches out from the wall, s along it.
pub fn terrace_w(s: f64, depth: f64) -> f64 {
    lobe(s, depth * 0.3, depth, 0.5, depth * 0.35)
}

#[derive(Clone, Copy, Debug)]
pub struct PodShape {
    pub phi: f64,
    pub off: f64,
    pub r: f64,
    pub d0: f64,
    pub d1: f64,
}

/// The vehicle's frame: the stern, the axis towards the shield, the two directions round it (u is the trunnion axis,
/// w is up-ish when the vehicle lies near level), and what the payload envelope is made of.
#[derive(Clone, Debug)]
pub struct VFrame {
    pub base: V3,
    pub a: V3,
    pub u: V3,
    pub w: V3,
    pub len: f64,
    pub rs: f64,
    pub dish: f64,
    pub pods: Vec<PodShape>,
}

impl VFrame {
    pub fn of(g: &Graph) -> VFrame {
        let mut f = None;
        let (mut rs, mut dish) = (0.0, 0.0);
        let mut pods = Vec::new();
        for p in &g.parts {
            match p.job {
                Job::Vessel { pivot, h, len, tilt, .. } => {
                    let a = (h * tilt.sin() + Y * tilt.cos()).normalize();
                    let u = Y.cross(h).normalize();
                    f = Some((pivot - a * STERN, a, u, a.cross(u).normalize(), len));
                }
                Job::Shield { r, dish: d } => (rs, dish) = (r, d),
                Job::Pod { phi, off, r, d0, d1, .. } if p.state != State::Gone => {
                    pods.push(PodShape { phi, off, r, d0, d1 })
                }
                _ => {}
            }
        }
        let (base, a, u, w, len) = f.expect("no vessel");
        VFrame { base, a, u, w, len, rs, dish, pods }
    }
    pub fn axis(&self, d: f64) -> V3 {
        self.base + self.a * d
    }
    pub fn round(&self, phi: f64) -> V3 {
        self.u * phi.cos() + self.w * phi.sin()
    }
    /// the payload's spine, thickening towards the shield
    pub fn spine(&self, d: f64) -> f64 {
        self.rs * (0.17 + 0.15 * (d / self.len).clamp(0.0, 1.0))
    }
    pub fn back(&self, rho: f64) -> f64 {
        shield_back(self.rs, rho)
    }
    /// How far out from the axis the payload reaches at d, towards phi.
    pub fn env(&self, d: f64, phi: f64) -> f64 {
        let dir = (phi.cos(), phi.sin());
        let mut e = self.spine(d);
        for p in &self.pods {
            if d <= p.d0 || d >= p.d1 {
                continue;
            }
            let rr = p.r * pod_profile((d - p.d0) / (p.d1 - p.d0));
            let o = (p.phi.cos() * p.off, p.phi.sin() * p.off);
            let t = o.0 * dir.0 + o.1 * dir.1;
            let q = o.0 * o.0 + o.1 * o.1 - t * t;
            if rr * rr > q {
                e = e.max(t + (rr * rr - q).sqrt());
            }
        }
        e
    }
    pub fn surface(&self, d: f64, phi: f64, out: f64) -> V3 {
        self.axis(d) + self.round(phi) * (self.env(d, phi) + out)
    }
    /// the shield's centre (its base plane on the axis)
    pub fn shield(&self) -> V3 {
        self.axis(self.len)
    }
    /// the points that frame the vehicle in a view: the shield's rim and face, the stern
    pub fn outline(&self) -> Vec<V3> {
        let mut v: Vec<V3> =
            (0..16).map(|k| self.shield() + self.round(2.0 * PI * k as f64 / 16.0) * self.rs).collect();
        v.push(self.axis(self.len + self.dish));
        v.push(self.axis(-STERN));
        v
    }
}

// ------------------------------------------------------------------------------------------------- the bay

/// The whole bay: the part graph and what the recipe kept to find its parts again.
#[derive(Clone, Debug)]
pub struct Bay {
    pub seed: u32,
    pub g: Graph,
    pub nave: Nave,
    pub vessel: usize,
    pub tunnel: usize,
    /// top to bottom; the last is the loading terrace
    pub terraces: Vec<usize>,
    pub balcony: usize,
    /// which long wall the terraces climb (along nave.ay)
    pub sgn: f64,
    /// where the bay's frame origin stands in the world: the control balcony's floor is the world's y = 0
    pub origin: V3,
    /// the walkable surfaces of the route and round it, in the bay's frame
    pub walks: Vec<Walk>,
}

impl Bay {
    pub fn build(seed: u32) -> Bay {
        let mut bay = recipe::place(seed);
        recipe::decay(&mut bay, seed);
        recipe::adapt(&mut bay, seed);
        let Job::Balcony { y, .. } = bay.g.parts[bay.balcony].job else { unreachable!() };
        bay.origin = V3::new(0.0, -y, 0.0);
        let (walks, fallen) = route::walks(&bay);
        bay.walks = walks;
        // a freight ramp that keeps no head room over the others is one that came down
        for i in fallen {
            bay.g.parts[i].state = State::Collapsed;
        }
        bay
    }
    pub fn frame(&self) -> VFrame {
        VFrame::of(&self.g)
    }
    /// A point of the bay's frame in the world.
    pub fn world(&self, p: V3) -> V3 {
        p + self.origin
    }
    /// A point on a terrace's lip, s along it, `inset` back from the edge.
    pub fn lip(&self, t: usize, s: f64, inset: f64) -> V3 {
        lip(&self.nave, &self.g, t, s, inset)
    }
    /// The part whose job matches, the first.
    pub fn first(&self, f: impl Fn(&Job) -> bool) -> Option<usize> {
        self.g.find(f).first().copied()
    }
}

/// A point on a terrace's lip, s along it, `inset` back from the edge.
pub fn lip(nave: &Nave, g: &Graph, t: usize, s: f64, inset: f64) -> V3 {
    let Job::Terrace { th0, th1, y, depth } = g.parts[t].job else { unreachable!() };
    let th = lerp(th0, th1, s);
    nave.inset(th, terrace_w(s, depth) - inset, y)
}

/// The great hall's bay, built once.
pub fn hall() -> &'static Bay {
    static BAY: OnceLock<Bay> = OnceLock::new();
    BAY.get_or_init(|| Bay::build(SEED))
}
