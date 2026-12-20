//! The monofilament whip (design doc: "The monofilament whip"). A prototype on its own: it knows nothing of the
//! fighter or the world. Whoever holds it gives it, each step, the wrist, what the player asks, and the bodies the
//! line can meet (capsules: columns, pipes, cables, enemies' limbs), and reads back the line and what it hit.
//!
//! The tech: the tip weight is a small guided head (a gyro and cold-gas micro-jets) that steers onto the spot the
//! aim laser marks, and the reel pays the line out behind it. The arm still cracks it like a whip, a bend running out
//! along the line, but the head carries the tip onto the aim, and the taut line slides over whatever is in the way
//! instead of catching on it.
//!
//! - Strike (left click): an overhand crack. The line rolls out over the shoulder and comes down still arched, the
//!   tip at the front of the loop and at its fastest, on what is aimed at; the reel pays out as much line as lands
//!   the tip there, from STRIKE_LEAST of the reach to all of it. Nearer than that only the slower inner line reaches
//!   it, and only scratches.
//! - Grab (Q): the head flies to what is aimed at, near or far, and its jets swing it round it in a coil. Holding Q
//!   keeps the hold and drags what is held (a robot by the part the line is round) towards wherever the player now
//!   aims, within the line's length: swung round on the line like a hammer. Letting go lets go at once, so what was
//!   being dragged flies on: a flick and a let-go throws it. A tap (let go before it lands) snaps it towards the
//!   player for TUG seconds. Held round an enemy the line saws, deeper the longer; a thin pipe or cable it lets go of
//!   is cut.
//! - Nothing else snags. (`snag` turns on accidental snags of the middle of the line, kept for an ability or a
//!   filament that wants them; off by default.)
//!
//! A fast thin line passes straight through thin things if it is only tested where its points are at each step, so
//! each step is cut into SUB substeps, each point's path is swept against the bodies, and each piece of line between
//! two points is tested too.
use crate::core::DT;
use crate::math::{V3, clamp, ease, lerp, yaw_dir};

/// Pieces of line; points 0..=N, point 0 at the wrist.
pub const N: usize = 28;
/// Substeps of each sim step, and passes over the lengths of the line in each.
pub const SUB: usize = 12;
const PASSES: usize = 4;
/// Thickness of the line as the bodies see it (m).
pub const ROPE_R: f64 = 0.012;
/// Tip speed (m/s) from which the tip cuts; the line elsewhere scratches from SCRATCH.
pub const CUT: f64 = 24.0;
pub const SCRATCH: f64 = 5.0;
/// The least share of its reach a strike pays out: nearer than this the tip passes beyond what is aimed at.
pub const STRIKE_LEAST: f64 = 0.45;
/// Seconds a caught thing is held at least: a tap of the grab snaps it towards the player this long.
pub const TUG: f64 = 0.2;
/// The pull on what is held: a spring towards where the player aims (1/s^2), its damping (1/s), and the most it
/// asks for (m/s^2); the reel's pull (Kit::pull) against the body's weight may give it far less.
pub const PULL_K: f64 = 55.0;
pub const PULL_C: f64 = 14.0;
pub const PULL_MAX: f64 = 60.0;
/// How far from the aim point a body can be and still be what a grab is aimed at (m).
pub const GRAB_NEAR: f64 = 0.7;
/// How much more line the reel holds than a strike pays out, for a grab's coil.
pub const SPARE: f64 = 1.7;
/// How long a strike winds up, and a grab (s), and how long the lash itself takes at the normal reach (s): a load
/// you can see, then a throw faster than it.
pub const WIND: f64 = 0.2;
pub const WIND_GRAB: f64 = 0.08;
pub const LASH: f64 = 0.28;
/// How much line is out at the top of the wind-up, as a share of the lash's reach.
const WIND_OUT: f64 = 0.3;
/// How far the line bends round from wrist to tip when the tip strikes (rad): a whip is still arched when it
/// cracks, the tip coming over and down at the front of the loop, never stretched out straight.
const ARCH: f64 = 1.9;
/// The straight distance from wrist to tip of a line that bends round ARCH, as a share of its length.
fn chord() -> f64 {
    (ARCH / 2.0).sin() / (ARCH / 2.0)
}
const G: f64 = 9.81;

/// The parts the whip is built from (design doc): grip drive, reel, filament, tip.
#[derive(Clone, Copy, Debug)]
pub struct Kit {
    /// the reel: how far a strike reaches (m), wrist to tip; the line is longer, as it is still arched then
    pub reach: f64,
    /// the grip drive: how fast it lashes (1 normal)
    pub speed: f64,
    /// the filament: thinner (more than 1) cuts deeper
    pub thin: f64,
    /// the tip head's weight, as a multiple of a point of line: more carries more momentum, lashes slower
    pub tip: f64,
    /// the reel motor: the most it pulls on what the line holds (N). Against a robot's weight this decides what a
    /// grab can do: throw a small one, only drag at a big one's limb and slow it; a stronger motor is an upgrade.
    pub pull: f64,
}
impl Default for Kit {
    fn default() -> Kit {
        Kit {
            reach: 4.6,
            speed: 1.0,
            thin: 1.0,
            tip: 5.0,
            pull: 3000.0,
        }
    }
}

/// Something the line can meet: a capsule from a to b, radius r. `id` must stay the same from step to step.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub id: u32,
    pub a: V3,
    pub b: V3,
    pub r: f64,
    /// an enemy's limb or body: tip hits cut it, a held grab saws it
    pub enemy: bool,
    /// a thin pipe or cable: pulled free of a grab, the line cuts it
    pub thin: bool,
    /// what the line must move to move it (kg): a robot's whole weight for any of its parts; infinite for what is
    /// fixed (columns, walls, machines)
    pub mass: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    /// the tip at speed: a thin bright groove
    Cut,
    /// the slow line: a mark and little more
    Scratch,
    /// a grab has coiled round a body
    Grab,
    /// held round an enemy: sawing
    Saw,
    /// pulled free
    Free,
    /// a thin pipe or cable cut by pulling free
    Sever,
    /// held: the line pulls the body this way (`n`), `amount` m/s^2, at the point it holds (`at`)
    Pull,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub kind: HitKind,
    pub on: u32,
    pub at: V3,
    /// out of the body at that point
    pub n: V3,
    /// how much: the speed of a cut or scratch (m/s), seconds of sawing, points coiled, the pull (m/s^2): what the
    /// body's weight lets the reel do to it
    pub amount: f64,
    /// a pull: how hard the line pulls (N), however little that moves it; against a big robot's weight this is the
    /// strain on the limb held, that slows it and staggers it
    pub force: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// in the wrist unit
    Reeled,
    /// winding up: a little line paid out and swung back up over the shoulder, the arm cocked, before the lash
    Wind,
    /// flying out to the aim
    Lash,
    /// out after a lash, settling, or holding (and dragging) what it grabbed
    Out,
    /// coming back into the wrist unit
    Reel,
}

/// What the player asks this step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ask {
    /// strike at this point (pressed this step)
    pub strike: Option<V3>,
    /// grab what is at this point (pressed this step)
    pub grab: Option<V3>,
    /// the grab is held: keeps the hold, drags what is held towards `aim` (and saws an enemy)
    pub hold: bool,
    /// where the player aims now
    pub aim: Option<V3>,
    /// let go now
    pub yank: bool,
}

/// Where a stuck point is on its body: along the axis (0 to 1), and out from it in the body's own frame.
#[derive(Clone, Copy, Debug)]
struct Pin {
    on: u32,
    t: f64,
    off: [f64; 3],
}

#[derive(Clone, Debug)]
pub struct Whip {
    pub kit: Kit,
    /// accidental snags of the middle of the line (an ability later); off
    pub snag: bool,
    pub p: Vec<V3>,
    pp: Vec<V3>,
    pin: Vec<Option<Pin>>,
    /// how much line is out, as a share of a strike's reach (more than 1 while a grab coils)
    pub ext: f64,
    /// how far this lash reaches out, as a share of the reach
    out: f64,
    pub phase: Phase,
    pub t: f64,
    aim: f64,
    aim_y: f64,
    /// the point aimed at, and for a grab the body it is on and where along it: the head homes on it while it flies,
    /// so a lash thrown on the move, or at something moving, still arrives
    at: V3,
    home: Option<(u32, f64)>,
    /// which way this lash comes round; each lash from the other side
    side: f64,
    /// this lash is a grab at these bodies, the one aimed at first: what is near the aim point, so a grab at a
    /// torso takes the arm in front of it instead of sliding off it (empty: a strike, or a grab at nothing)
    pub target: Vec<u32>,
    grabbing: bool,
    /// a lash asked for while the line is busy: it goes once the line is back
    queued: Option<(V3, bool)>,
    /// what this lash has already cut or scratched
    struck: Vec<(u32, HitKind)>,
    /// what happened this step
    pub hits: Vec<Hit>,
    /// the tip's speed this step (m/s)
    pub tip_speed: f64,
    /// where the held points were last step, to damp the pull
    held: Vec<(u32, V3)>,
    /// the height of the deck under the wrist, set by whoever holds it each step: the line lies on it
    pub floor: f64,
}

fn frame(d: V3) -> (V3, V3) {
    let h = if d.x.abs() < 0.9 { V3::new(1.0, 0.0, 0.0) } else { V3::new(0.0, 1.0, 0.0) };
    let e1 = h.cross(d).normalize();
    (e1, d.cross(e1))
}
/// The closest points of segments p1-q1 and p2-q2, as fractions along each.
fn closest(p1: V3, q1: V3, p2: V3, q2: V3) -> (f64, f64) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.dot(d1), d2.dot(d2), d2.dot(r));
    if a < 1e-12 && e < 1e-12 {
        return (0.0, 0.0);
    }
    if a < 1e-12 {
        return (0.0, clamp(f / e, 0.0, 1.0));
    }
    let c = d1.dot(r);
    if e < 1e-12 {
        return (clamp(-c / a, 0.0, 1.0), 0.0);
    }
    let b = d1.dot(d2);
    let den = a * e - b * b;
    let mut s = if den > 1e-12 { clamp((b * f - c * e) / den, 0.0, 1.0) } else { 0.0 };
    let mut t = (b * s + f) / e;
    if t < 0.0 {
        t = 0.0;
        s = clamp(-c / a, 0.0, 1.0);
    } else if t > 1.0 {
        t = 1.0;
        s = clamp((b - c) / a, 0.0, 1.0);
    }
    (s, t)
}
fn on_axis(b: &Body, p: V3) -> (f64, V3) {
    let d = b.b - b.a;
    let l = d.length_sq();
    let t = if l < 1e-12 { 0.0 } else { clamp((p - b.a).dot(d) / l, 0.0, 1.0) };
    (t, b.a.lerp(b.b, t))
}
/// How far the point at s along piece i moved this substep (how far a piece can have passed through something).
fn was_far(before: &[V3], i: usize, s: f64, now: V3) -> f64 {
    before[i].lerp(before[i + 1], s).distance_to(now)
}
/// How far p is from a body's surface (negative inside).
fn gap(b: &Body, p: V3) -> f64 {
    on_axis(b, p).1.distance_to(p) - b.r
}

impl Whip {
    pub fn new(kit: Kit, wrist: V3) -> Whip {
        Whip {
            kit,
            snag: false,
            p: vec![wrist; N + 1],
            pp: vec![wrist; N + 1],
            pin: vec![None; N + 1],
            ext: 0.0,
            out: 1.0,
            phase: Phase::Reeled,
            t: 0.0,
            aim: 0.0,
            aim_y: 1.1,
            at: wrist,
            home: None,
            side: 1.0,
            target: Vec::new(),
            grabbing: false,
            queued: None,
            struck: Vec::new(),
            hits: Vec::new(),
            tip_speed: 0.0,
            held: Vec::new(),
            floor: 0.0,
        }
    }
    /// The line is out far enough to be seen.
    pub fn shown(&self) -> bool {
        self.ext > 0.02
    }
    pub fn tip(&self) -> V3 {
        self.p[N]
    }
    /// This lash is a grab.
    pub fn grabbing(&self) -> bool {
        self.grabbing
    }
    /// How long the wind-up before a lash takes (s): a strike loads up; a grab is quicker.
    pub fn wind_time(&self) -> f64 {
        (if self.grabbing { WIND_GRAB } else { WIND }) / self.kit.speed
    }
    /// How far the swing has got, for the arm that throws it: the wind-up (0 to 1 as it loads) and the throw (0 as it
    /// sets off, 1 once the line is out; it falls back to 0 as the line reels in). A held grab is 1.
    pub fn swing(&self) -> (f64, f64) {
        match self.phase {
            Phase::Reeled => (0.0, 0.0),
            Phase::Wind => (clamp(self.t / self.wind_time(), 0.0, 1.0), 0.0),
            Phase::Lash => {
                let lt = self.lash_time() * (0.6 + 0.4 * self.out);
                (0.0, clamp(self.t / lt, 0.0, 1.0))
            }
            Phase::Out => (0.0, 1.0),
            Phase::Reel => (0.0, clamp(self.ext / self.out.max(0.3), 0.0, 1.0)),
        }
    }
    /// The nearest point the line holds, while it holds something.
    pub fn held_at(&self) -> Option<V3> {
        self.pin.iter().zip(&self.p).find(|(p, _)| p.is_some()).map(|(_, &q)| q)
    }
    /// Where the line is going (the point aimed at), while it winds up, flies or is out.
    pub fn aimed(&self) -> V3 {
        self.at
    }
    /// How long one lash takes (s).
    pub fn lash_time(&self) -> f64 {
        LASH / self.kit.speed * (1.0 + 0.04 * (self.kit.tip - 5.0)) * (self.kit.reach / 4.6).sqrt()
    }
    /// The ids of what the line holds.
    pub fn caught(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.pin.iter().flatten().map(|p| p.on).collect();
        v.sort();
        v.dedup();
        v
    }
    fn pins_on(&self, id: u32) -> usize {
        self.pin.iter().flatten().filter(|p| p.on == id).count()
    }
    /// The length of the line (m).
    pub fn length(&self) -> f64 {
        self.kit.reach / chord()
    }
    fn piece(&self) -> f64 {
        self.length() / N as f64
    }

    /// Where the line should be at this point of the lash, an overhand crack: the line starts up and back over the
    /// shoulder and is thrown forward and down on to the aim. Built piece by piece from the wrist, each piece pitched
    /// in the upright plane through the aim, the outer pieces later than the inner, so a loop rolls out along the
    /// line and the tip comes over last and fastest. It ends as an arch, not a straight line: the inner line rising
    /// a little from the wrist, the outer line coming down, so the tip falls on the aim from above at the front of
    /// the loop. It starts a little to the side (over the shoulder) and carries on a little past the aim, so the tip
    /// comes down through the aim near its fastest.
    fn lash_pose(&self, wrist: V3, u: f64) -> Vec<V3> {
        let s = self.piece() * self.ext.min(self.out);
        // pitch: 0 is level towards the aim, up is +pi/2, behind is past it
        let (back, over, aside) = (2.05, 0.12, 0.3);
        let to = self.at - wrist;
        let level = (to.x * to.x + to.z * to.z).sqrt().max(0.3);
        let aim_pitch = clamp((self.aim_y - wrist.y).atan2(level), -1.2, 0.8) - over;
        let mut out = Vec::with_capacity(N + 1);
        let mut q = wrist;
        out.push(q);
        for i in 1..=N {
            let f = i as f64 / N as f64;
            let lag = 0.6 * f;
            let g = ease(clamp((u - lag) / (1.0 - lag), 0.0, 1.0));
            // the arch: a circular bend whose chord points at the aim
            let arched = aim_pitch + ARCH * (0.5 - (i as f64 - 0.5) / N as f64);
            let pitch = lerp(back, arched, g);
            let yaw = self.aim + self.side * aside * (1.0 - g);
            let d = yaw_dir(yaw).scale(pitch.cos()) + V3::new(0.0, pitch.sin(), 0.0);
            q = q + d.scale(s);
            out.push(q);
        }
        out
    }

    /// The wind-up: the little line out swings up from hanging by the wrist to the lash's start, up and back over
    /// the shoulder, the outer line trailing, so the lash rolls out of it.
    fn wind_pose(&self, wrist: V3, u: f64) -> Vec<V3> {
        let s = self.piece() * self.ext;
        let g = ease(clamp(u, 0.0, 1.0));
        let mut out = Vec::with_capacity(N + 1);
        let mut q = wrist;
        out.push(q);
        for i in 1..=N {
            let f = i as f64 / N as f64;
            // hanging down and a little forward at first; up and back at the top, the outer line trailing lower
            let pitch = lerp(-1.2, 2.05 + 0.5 * f, ease(clamp(g * 1.15 - 0.15 * f, 0.0, 1.0)));
            let yaw = self.aim + self.side * 0.3;
            let d = yaw_dir(yaw).scale(pitch.cos()) + V3::new(0.0, pitch.sin(), 0.0);
            q = q + d.scale(s);
            out.push(q);
        }
        out
    }

    fn start_lash(&mut self, wrist: V3, at: V3, grab: bool, bodies: &[Body]) {
        self.at = at;
        self.home = None;
        self.side = -self.side;
        self.phase = Phase::Wind;
        self.t = 0.0;
        self.struck.clear();
        for i in 0..=N {
            self.pin[i] = None;
        }
        self.grabbing = grab;
        self.target.clear();
        self.out = 1.0;
        if grab {
            // the bodies near enough the aim point, nearest first
            let mut near: Vec<(u32, f64)> = bodies.iter().map(|b| (b.id, gap(b, at))).filter(|&(_, g)| g < GRAB_NEAR).collect();
            near.sort_by(|a, b| a.1.total_cmp(&b.1));
            self.target = near.into_iter().map(|(id, _)| id).collect();
            self.home = self.target.first().and_then(|id| bodies.iter().find(|b| b.id == *id)).map(|b| (b.id, on_axis(b, at).0));
        }
        self.home_on(wrist, bodies);
    }

    /// Turns the lash on to the point aimed at, from where the wrist is now. A grab follows the body it is aimed at,
    /// and pays out only as much line as reaches a little past it, so the head swings round it however near.
    fn home_on(&mut self, wrist: V3, bodies: &[Body]) {
        if let Some((id, t)) = self.home
            && let Some(b) = bodies.iter().find(|b| b.id == id)
        {
            self.at = b.a.lerp(b.b, t);
        }
        let d = (self.at - wrist).set_y(0.0);
        if d.length_sq() > 1e-6 {
            self.aim = d.x.atan2(d.z);
        }
        self.aim_y = clamp(self.at.y, self.floor + 0.2, self.floor + 2.4);
        let far = (self.at - wrist).length();
        self.out = if self.grabbing {
            clamp((far + 0.35) / self.kit.reach, 0.3, 1.0)
        } else {
            // a strike pays out as much line as lands the tip on the aim, down to STRIKE_LEAST of the reach; nearer
            // than that only the slower line further in reaches it
            clamp(far / self.kit.reach, STRIKE_LEAST, 1.0)
        };
    }

    fn free_all(&mut self, bodies: &[Body], pulled: bool) {
        for id in self.caught() {
            let n = self.pins_on(id);
            let Some(b) = bodies.iter().find(|b| b.id == id) else { continue };
            let at = self.pinned_point(id).unwrap_or(b.a);
            let (_, c) = on_axis(b, at);
            let kind = if pulled && b.thin { HitKind::Sever } else { HitKind::Free };
            self.hits.push(Hit { kind, on: id, at, n: (at - c).normalize(), amount: n as f64, force: 0.0 });
        }
        for i in 0..=N {
            self.pin[i] = None;
        }
    }
    fn pinned_point(&self, id: u32) -> Option<V3> {
        self.pin.iter().zip(&self.p).find(|(p, _)| p.is_some_and(|p| p.on == id)).map(|(_, &q)| q)
    }

    /// One sim step.
    pub fn step(&mut self, wrist: V3, ask: Ask, bodies: &[Body]) {
        self.hits.clear();
        self.t += DT;
        let want = ask.grab.map(|p| (p, true)).or(ask.strike.map(|p| (p, false)));
        if let Some((at, grab)) = want {
            match self.phase {
                Phase::Reeled | Phase::Reel => self.start_lash(wrist, at, grab, bodies),
                Phase::Out if self.pin.iter().all(Option::is_none) => self.start_lash(wrist, at, grab, bodies),
                _ => self.queued = Some((at, grab)),
            }
        }
        let caught = self.pin.iter().any(Option::is_some);
        let lt = self.lash_time() * (0.6 + 0.4 * self.out);
        match self.phase {
            Phase::Reeled => {
                self.ext = 0.0;
                if let Some((at, grab)) = self.queued.take() {
                    self.start_lash(wrist, at, grab, bodies);
                }
            }
            Phase::Wind => {
                self.home_on(wrist, bodies);
                let wt = self.wind_time();
                self.ext = self.ext.max(self.out * WIND_OUT * ease(self.t / wt));
                if self.t >= wt {
                    self.phase = Phase::Lash;
                    self.t = 0.0;
                }
            }
            Phase::Lash => {
                self.home_on(wrist, bodies);
                // paid out as it flies, never more than reaches the aim from where the hand is now: the hand comes
                // forward out of the wind-up, so what reached from behind the shoulder is too much
                self.ext = self.ext.max(self.out * ease(self.t / (0.45 * lt))).min(self.out.max(self.ext.min(WIND_OUT)));
                if self.t >= lt {
                    self.phase = Phase::Out;
                    self.t = 0.0;
                }
            }
            Phase::Out => {
                if caught {
                    // a grab: held while asked (and at least TUG), dragged, then let go at once
                    if ask.yank || self.queued.is_some() || (!ask.hold && self.t >= TUG) {
                        self.free_all(bodies, true);
                        self.held.clear();
                        self.phase = Phase::Reel;
                        self.t = 0.0;
                    } else {
                        // the reel keeps the line just taut to the nearest held point
                        if let Some(i0) = self.pin.iter().position(Option::is_some)
                            && i0 > 0
                        {
                            let need = self.p[i0].distance_to(wrist) * 1.03 / i0 as f64 / self.piece();
                            self.ext = clamp(need, 0.1, SPARE);
                        }
                        let mut held = Vec::new();
                        for id in self.caught() {
                            let Some(b) = bodies.iter().find(|b| b.id == id) else { continue };
                            let n = self.pins_on(id);
                            let at = self.pinned_point(id).unwrap_or(b.a);
                            held.push((id, at));
                            // dragged towards the aim, or snapped towards the player by a tap; never nearer than a
                            // metre nor further than the line reaches
                            let mut d = if ask.hold { ask.aim.unwrap_or(at) - wrist } else { V3::ZERO };
                            if d.length() < 1e-6 {
                                d = at - wrist;
                            }
                            let r = if ask.hold { clamp(d.length(), 1.0, self.length() * 0.9) } else { 1.0 };
                            // dragged level, at the height it is held, not down into the deck nor up off it
                            let mut goal = wrist + d.normalize().scale(r);
                            goal.y = at.y;
                            let v = self.held.iter().find(|h| h.0 == id).map(|h| (at - h.1) / DT).unwrap_or(V3::ZERO);
                            // what it asks for, then what the motor can do against the weight
                            let asked = (goal - at).scale(PULL_K) - v.scale(PULL_C);
                            let want = asked.length();
                            if want > 1e-6 {
                                let most = if b.mass.is_finite() && b.mass > 0.0 { (self.kit.pull / b.mass).min(PULL_MAX) } else { 0.0 };
                                let force = if b.mass.is_finite() { (want * b.mass).min(self.kit.pull) } else { self.kit.pull };
                                let n = asked.scale(1.0 / want);
                                self.hits.push(Hit { kind: HitKind::Pull, on: id, at, n, amount: want.min(most), force });
                            }
                            if b.enemy {
                                let at = self.pinned_point(id).unwrap_or(b.a);
                                let (_, c) = on_axis(b, at);
                                self.hits.push(Hit {
                                    kind: HitKind::Saw,
                                    on: id,
                                    at,
                                    n: (at - c).normalize(),
                                    amount: DT * self.kit.thin * (n as f64 / 4.0).min(1.5),
                                    force: 0.0,
                                });
                            }
                        }
                        self.held = held;
                    }
                } else if self.t > 0.1 || ask.yank || self.queued.is_some() {
                    self.phase = Phase::Reel;
                    self.t = 0.0;
                }
            }
            Phase::Reel => {
                self.ext = (self.ext - DT / 0.2).max(0.0);
                if self.ext <= 0.0 {
                    self.phase = Phase::Reeled;
                    self.t = 0.0;
                    if let Some((at, grab)) = self.queued.take() {
                        self.start_lash(wrist, at, grab, bodies);
                    }
                }
            }
        }
        if self.phase == Phase::Reeled {
            for i in 0..=N {
                self.p[i] = wrist;
                self.pp[i] = wrist;
            }
            self.tip_speed = 0.0;
            return;
        }
        let pose = match self.phase {
            Phase::Wind => Some(self.wind_pose(wrist, self.t / self.wind_time())),
            Phase::Lash => Some(self.lash_pose(wrist, self.t / lt)),
            Phase::Out if !caught => Some(self.lash_pose(wrist, 1.0)),
            _ => None,
        };
        let first_pin = self.pin.iter().position(Option::is_some).unwrap_or(N + 1);
        let h = DT / SUB as f64;
        let tip_w = 1.0 / self.kit.tip;
        let tip0 = self.p[N];
        let w0 = self.p[0];
        for k in 0..SUB {
            let before = self.p.clone();
            let rest = self.piece() * self.ext;
            let wrist_k = w0.lerp(wrist, (k + 1) as f64 / SUB as f64);
            for i in 1..=N {
                if self.pin[i].is_some() {
                    continue;
                }
                let v = (self.p[i] - self.pp[i]).scale(0.995);
                self.pp[i] = self.p[i];
                self.p[i] = self.p[i] + v;
                self.p[i].y -= G * h * h * if matches!(self.phase, Phase::Lash | Phase::Wind) { 0.2 } else { 1.0 };
            }
            // driven towards the pose, the inner line hardest; nothing beyond a pin is driven
            if let Some(pose) = &pose {
                for i in 1..=N.min(first_pin.saturating_sub(1)) {
                    let f = i as f64 / N as f64;
                    let kk = 0.32 * (1.0 - 0.6 * f);
                    self.p[i] = self.p[i].lerp(pose[i], kk);
                }
                // the guided head steers the tip on to the pose's tip, the aim
                if self.phase == Phase::Lash && first_pin > N {
                    self.p[N] = self.p[N].lerp(pose[N], 0.08);
                }
            }
            for i in 1..=N {
                if let Some(pn) = self.pin[i] {
                    if let Some(b) = bodies.iter().find(|b| b.id == pn.on) {
                        let d = (b.b - b.a).normalize();
                        let (e1, e2) = frame(d);
                        let c = b.a.lerp(b.b, pn.t);
                        self.p[i] = c + e1.scale(pn.off[0]) + e2.scale(pn.off[1]) + d.scale(pn.off[2]);
                        self.pp[i] = self.p[i];
                    } else {
                        self.pin[i] = None;
                    }
                }
            }
            self.p[0] = wrist_k;
            self.pp[0] = wrist_k;
            let w = |i: usize, pin: &Vec<Option<Pin>>| -> f64 {
                if i == 0 || pin[i].is_some() {
                    0.0
                } else if i == N {
                    tip_w
                } else {
                    1.0
                }
            };
            for _ in 0..PASSES {
                for i in 0..N {
                    let (wa, wb) = (w(i, &self.pin), w(i + 1, &self.pin));
                    if wa + wb == 0.0 {
                        continue;
                    }
                    let d = self.p[i + 1] - self.p[i];
                    let l = d.length();
                    if l < 1e-9 {
                        continue;
                    }
                    // a line pulls but does not push: only too long is corrected
                    let err = l - rest;
                    if err <= 0.0 {
                        continue;
                    }
                    let c = d.scale(err / l / (wa + wb));
                    self.p[i] = self.p[i] + c.scale(wa);
                    self.p[i + 1] = self.p[i + 1] - c.scale(wb);
                }
            }
            self.collide(bodies, h, &before);
            for i in 1..=N {
                if self.p[i].y < self.floor + ROPE_R {
                    self.p[i].y = self.floor + ROPE_R;
                    let v = self.p[i] - self.pp[i];
                    self.pp[i] = self.p[i] - V3::new(v.x * 0.7, v.y.min(0.0) * -0.2, v.z * 0.7);
                }
            }
            // a grab: once the head, or the outer line just behind it, reaches its target, it swings round it in a coil
            if self.grabbing
                && self.phase == Phase::Lash
                && self.pin.iter().all(Option::is_none)
                && let Some((b, i)) = self.target.iter().find_map(|id| {
                    let b = bodies.iter().find(|b| b.id == *id)?;
                    (N * 2 / 3..=N).rev().find(|&i| gap(b, self.p[i]) < 0.1 + ROPE_R).map(|i| (*b, i))
                })
            {
                self.coil(&b, i, wrist);
            }
        }
        self.tip_speed = self.p[N].distance_to(tip0) / DT;
        // the grab coiled: hold it out until the player lets go
        if self.phase == Phase::Lash && self.pin.iter().any(Option::is_some) {
            self.phase = Phase::Out;
            self.t = 0.0;
        }
        // stretched past what the line can take (the enemy walked off with it): it comes free
        if let Some(i) = self.pin.iter().position(Option::is_some) {
            let span = self.p[0].distance_to(self.p[i]);
            if span > self.length() * SPARE * 0.95 {
                self.free_all(bodies, false);
                self.phase = Phase::Reel;
                self.t = 0.0;
            }
        }
    }

    /// The head swings round body b: the points of the line from `from` back laid in a coil round it (anything beyond
    /// swings on round it), and enough line paid out behind them to reach back to the wrist.
    fn coil(&mut self, b: &Body, from: usize, wrist: V3) {
        let d = (b.b - b.a).normalize();
        let (e1, e2) = frame(d);
        let tip = self.p[from];
        let (t0, c0) = on_axis(b, tip);
        let r = b.r + ROPE_R;
        let s = self.piece() * self.ext.max(0.3);
        let chord = s.min(2.0 * r * 0.97);
        let step = 2.0 * (chord / (2.0 * r)).asin();
        let rise = (s * s - chord * chord).max(0.0).sqrt();
        let turns = 1.6;
        let k = ((turns * std::f64::consts::TAU / step).round() as usize).clamp(3, 10).min(from - 1);
        let o = tip - c0;
        let a0 = o.dot(e2).atan2(o.dot(e1));
        // round the way the line was going
        let v = self.p[from] - self.pp[from];
        let tangent = e1.scale(-a0.sin()) + e2.scale(a0.cos());
        let way = if v.dot(tangent) >= 0.0 { 1.0 } else { -1.0 };
        let up = if t0 < 0.5 { 1.0 } else { -1.0 };
        for j in 0..k {
            let a = a0 - way * step * j as f64;
            let c = c0 + d.scale(up * rise * j as f64 * 0.5);
            let at = c + e1.scale(r * a.cos()) + e2.scale(r * a.sin());
            self.stick(from - j, b, at);
        }
        // pay out enough line for the rest to reach the wrist
        let free = (from + 1 - k) as f64;
        let need = self.p[from + 1 - k].distance_to(wrist) * 1.02 / free / self.piece();
        self.ext = clamp(self.ext.max(need), 0.0, SPARE);
        self.hits.push(Hit { kind: HitKind::Grab, on: b.id, at: tip, n: o.normalize(), amount: k as f64, force: 0.0 });
    }

    /// Every point and piece of line against every body: hits, and sliding round.
    fn collide(&mut self, bodies: &[Body], h: f64, before: &[V3]) {
        let lashing = matches!(self.phase, Phase::Lash | Phase::Out);
        // the box round the line, now and before: what is wholly outside it cannot be touched
        let (mut lo, mut hi) = (self.p[0], self.p[0]);
        for q in self.p.iter().chain(before.iter()).chain(self.pp.iter()) {
            lo = V3::new(lo.x.min(q.x), lo.y.min(q.y), lo.z.min(q.z));
            hi = V3::new(hi.x.max(q.x), hi.y.max(q.y), hi.z.max(q.z));
        }
        for b in bodies {
            let rr = b.r + ROPE_R;
            let (blo, bhi) = (
                V3::new(b.a.x.min(b.b.x), b.a.y.min(b.b.y), b.a.z.min(b.b.z)),
                V3::new(b.a.x.max(b.b.x), b.a.y.max(b.b.y), b.a.z.max(b.b.z)),
            );
            if blo.x - rr > hi.x || bhi.x + rr < lo.x || blo.y - rr > hi.y || bhi.y + rr < lo.y || blo.z - rr > hi.z || bhi.z + rr < lo.z {
                continue;
            }
            // what a grab is aimed at is left to the head and its coil
            let aimed = self.grabbing && self.target.contains(&b.id);
            for i in 1..=N {
                if self.pin[i].is_some() {
                    continue;
                }
                let (from, to) = (self.pp[i], self.p[i]);
                let (s, t) = closest(from, to, b.a, b.b);
                let c = from.lerp(to, s);
                let q = b.a.lerp(b.b, t);
                let d = c - q;
                let dist = d.length();
                if dist >= rr {
                    continue;
                }
                // pushed back out on the side it came from, not the side nearest its path (which may be the far side)
                let d0 = from - on_axis(b, from).1;
                let n = if d0.length() > rr * 0.5 {
                    d0.normalize()
                } else if dist > 1e-6 {
                    d / dist
                } else {
                    let o = (from - q).set_y(0.0);
                    if o.length_sq() > 1e-9 { o.normalize() } else { V3::new(1.0, 0.0, 0.0) }
                };
                let at = q + n.scale(rr);
                let speed = (to - from).length() / h;
                if lashing && !aimed {
                    let kind = if i >= N - 1 && speed >= CUT {
                        Some(HitKind::Cut)
                    } else if speed >= SCRATCH {
                        Some(HitKind::Scratch)
                    } else {
                        None
                    };
                    if let Some(kind) = kind
                        && !self.struck.contains(&(b.id, kind))
                        && !self.struck.contains(&(b.id, HitKind::Cut))
                    {
                        self.struck.push((b.id, kind));
                        self.hits.push(Hit { kind, on: b.id, at, n, amount: speed, force: 0.0 });
                    }
                }
                let snags = self.snag && lashing && (3..=N - 3).contains(&i);
                if snags {
                    self.stick(i, b, at);
                } else {
                    // slide: keep the speed along the surface, lose what went into it
                    let v = to - from;
                    let vn = v.dot(n);
                    self.p[i] = at;
                    self.pp[i] = at - (v - n.scale(vn.min(0.0)));
                }
            }
            // the pieces between the points, swept: a piece is kept on the side of the body it was on before this
            // substep, so a line coming down across a thin cable cannot pass through it between two points
            for i in 0..N {
                let (pa, pb) = (self.p[i], self.p[i + 1]);
                let (s, t) = closest(pa, pb, b.a, b.b);
                if s <= 0.0 || s >= 1.0 {
                    continue;
                }
                let c = pa.lerp(pb, s);
                let q = b.a.lerp(b.b, t);
                let d = c - q;
                // which side of the body's axis the piece is on, along the common normal of the two (the side flips
                // exactly when one passes through the other); it is kept on the side it was on before this substep
                let m = (b.b - b.a).cross(pb - pa);
                // (past either end of the body the line can go round it, so there only its distance counts)
                let (n, depth) = if m.length() > 1e-9 && t > 0.0 && t < 1.0 {
                    let m = m.normalize();
                    let was = before[i].lerp(before[i + 1], s) - q;
                    let (side0, side1) = (was.dot(m), d.dot(m));
                    let sg = if side0.abs() > 1e-6 { side0.signum() } else { side1.signum() };
                    (m.scale(sg), rr - side1 * sg)
                } else {
                    let dist = d.length();
                    (if dist > 1e-6 { d / dist } else { (pa - q).normalize() }, rr - dist)
                };
                if depth <= 0.0 || d.length() > rr + was_far(before, i, s, c) {
                    continue;
                }
                // both ends moved so the point of contact clears by the whole depth
                let wa = if i > 0 && self.pin[i].is_none() { 1.0 - s } else { 0.0 };
                let wb = if self.pin[i + 1].is_none() { s } else { 0.0 };
                let den = wa * wa + wb * wb;
                if den < 1e-9 {
                    continue;
                }
                let push = n.scale(depth / den);
                self.p[i] = self.p[i] + push.scale(wa);
                self.p[i + 1] = self.p[i + 1] + push.scale(wb);
            }
        }
    }

    fn stick(&mut self, i: usize, b: &Body, at: V3) {
        let d = (b.b - b.a).normalize();
        let (e1, e2) = frame(d);
        let (t, c) = on_axis(b, at);
        let o = at - c;
        self.pin[i] = Some(Pin { on: b.id, t, off: [o.dot(e1), o.dot(e2), o.dot(d)] });
        self.p[i] = at;
        self.pp[i] = at;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WRIST: V3 = V3 { x: 0.0, y: 1.25, z: 0.0 };

    fn strike(w: &mut Whip, at: V3, bodies: &[Body], steps: usize) -> Vec<Hit> {
        let mut all = Vec::new();
        for k in 0..steps {
            w.step(WRIST, Ask { strike: (k == 0).then_some(at), ..Ask::default() }, bodies);
            all.extend(w.hits.iter().copied());
        }
        all
    }
    fn post(id: u32, x: f64, z: f64, r: f64, enemy: bool) -> Body {
        Body { id, a: V3::new(x, 0.0, z), b: V3::new(x, 2.2, z), r, enemy, thin: false, mass: f64::INFINITY }
    }

    #[test]
    fn a_strike_comes_over_the_top_reaches_full_length_and_comes_back() {
        let mut w = Whip::new(Kit::default(), WRIST);
        let (mut far, mut top, mut high): (f64, f64, f64) = (0.0, 0.0, 0.0);
        let mut high_first = None;
        for k in 0..120 {
            w.step(WRIST, Ask { strike: (k == 0).then_some(V3::new(0.0, 1.1, 5.0)), ..Ask::default() }, &[]);
            far = far.max(w.tip().distance_to(WRIST));
            top = top.max(w.tip_speed);
            high = high.max(w.tip().y);
            // overhand: high over the head before it is far out in front
            if high_first.is_none() && w.tip().z > 3.5 {
                high_first = Some(high);
            }
        }
        assert!(high_first.is_some_and(|h| h > WRIST.y + 1.2), "the tip came in low: {high_first:?}");
        assert!(far > 4.2, "reached {far}");
        assert!(top > CUT, "tip speed {top}");
        assert_eq!(w.phase, Phase::Reeled);
    }

    #[test]
    fn the_tip_cuts_what_is_aimed_at_full_reach_and_the_inner_line_only_scratches() {
        for x in [-1.5, 0.0, 1.5] {
            let at = V3::new(x, 1.1, 4.3);
            let mut w = Whip::new(Kit::default(), WRIST);
            let hits = strike(&mut w, at, &[post(1, x, 4.3, 0.22, true)], 80);
            assert!(hits.iter().any(|h| h.kind == HitKind::Cut && h.on == 1), "aimed at {x}: {hits:?}");
        }
        let mut w = Whip::new(Kit::default(), WRIST);
        let hits = strike(&mut w, V3::new(0.0, 1.1, 1.6), &[post(2, 0.0, 1.6, 0.22, true)], 80);
        assert!(!hits.iter().any(|h| h.kind == HitKind::Cut), "{hits:?}");
    }

    #[test]
    fn a_strike_lands_the_tip_on_what_is_aimed_at_from_near_to_full_reach() {
        for z in [3.0, 3.4, 3.8, 4.2, 4.5] {
            let mut w = Whip::new(Kit::default(), WRIST);
            let hits = strike(&mut w, V3::new(0.6, 1.1, z), &[post(1, 0.6, z, 0.22, true)], 80);
            assert!(hits.iter().any(|h| h.kind == HitKind::Cut && h.on == 1), "aimed at {z} m: {hits:?}");
        }
    }

    #[test]
    fn when_the_tip_cuts_the_line_is_still_arched() {
        let at = V3::new(0.0, 1.1, 4.4);
        let mut w = Whip::new(Kit::default(), WRIST);
        let post = [post(1, 0.0, 4.4, 0.22, true)];
        let mut seen = None;
        for k in 0..80 {
            w.step(WRIST, Ask { strike: (k == 0).then_some(at), ..Ask::default() }, &post);
            if seen.is_none() && w.hits.iter().any(|h| h.kind == HitKind::Cut) {
                // how far the tip is from the wrist, as a share of the line; and how high the middle stands over the
                // straight line from the wrist to the tip
                let straight = w.tip().distance_to(WRIST) / w.length();
                let mid = w.p[N / 2];
                let (a, b) = (WRIST, w.tip());
                let u = clamp((mid - a).dot(b - a) / (b - a).length_sq(), 0.0, 1.0);
                seen = Some((straight, mid.y - a.lerp(b, u).y));
            }
        }
        let (straight, rise) = seen.expect("never cut");
        assert!(straight < 0.92, "stretched out straight: {straight}");
        assert!(rise > 0.25, "not arched: the middle {rise} m over the chord");
    }

    #[test]
    fn a_strike_never_snags() {
        // columns all round the way to the aim
        let cols: Vec<Body> = (0..6).map(|i| post(10 + i, -1.6 + i as f64 * 0.65, 2.0 + (i % 2) as f64, 0.2, false)).collect();
        let mut w = Whip::new(Kit::default(), WRIST);
        for k in 0..90 {
            w.step(WRIST, Ask { strike: (k == 0).then_some(V3::new(0.0, 1.1, 5.0)), hold: true, ..Ask::default() }, &cols);
            assert!(w.caught().is_empty(), "caught at step {k}");
        }
    }

    #[test]
    fn a_grab_coils_round_what_is_aimed_at_holds_and_saws_and_lets_go() {
        for (x, z) in [(0.0, 2.0), (1.2, 3.4), (-0.5, 4.2)] {
            let dummy = [post(5, x, z, 0.2, true), post(6, x + 1.0, z - 0.8, 0.24, false)];
            let mut w = Whip::new(Kit::default(), WRIST);
            let mut saw = 0.0;
            let mut grabbed = None;
            for k in 0..150 {
                let ask = Ask { grab: (k == 0).then_some(V3::new(x, 1.2, z)), hold: k < 110, ..Ask::default() };
                w.step(WRIST, ask, &dummy);
                for h in &w.hits {
                    match h.kind {
                        HitKind::Saw => saw += h.amount,
                        HitKind::Grab => grabbed = Some((h.on, k)),
                        _ => {}
                    }
                }
                if k == 100 {
                    assert_eq!(w.caught(), vec![5], "at {x},{z}");
                }
            }
            assert_eq!(grabbed.map(|g| g.0), Some(5), "at {x},{z}");
            assert!(saw > 0.3, "sawed {saw} at {x},{z}");
            assert!(w.caught().is_empty());
        }
    }

    #[test]
    fn a_grab_at_a_robot_takes_what_is_in_the_way_never_slides_off_it() {
        // a torso with an arm each side, the wrist off to one side as a figure holds it
        for (x, z, wx) in [(0.0, 4.4, 0.36), (0.0, 4.4, -0.36), (1.0, 3.0, 0.36)] {
            let wrist = V3::new(wx, 1.25, 0.0);
            let y = |h: f64| V3::new(x, h, z);
            let parts = [
                Body { id: 1, a: y(0.55), b: y(1.45), r: 0.2, enemy: true, thin: false, mass: 80.0 },
                Body { id: 2, a: y(1.5) + V3::new(-0.3, 0.0, 0.0), b: y(0.85) + V3::new(-0.42, 0.0, -0.1), r: 0.065, enemy: true, thin: false, mass: 80.0 },
                Body { id: 3, a: y(1.5) + V3::new(0.3, 0.0, 0.0), b: y(0.85) + V3::new(0.42, 0.0, -0.1), r: 0.065, enemy: true, thin: false, mass: 80.0 },
            ];
            let mut w = Whip::new(Kit::default(), wrist);
            let mut grabbed = None;
            for k in 0..90 {
                w.step(wrist, Ask { grab: (k == 0).then_some(y(1.0)), hold: true, ..Ask::default() }, &parts);
                if let Some(h) = w.hits.iter().find(|h| h.kind == HitKind::Grab) {
                    grabbed = Some(h.on);
                }
                assert!(!w.hits.iter().any(|h| matches!(h.kind, HitKind::Cut | HitKind::Scratch)), "a grab cut at {x},{z}");
            }
            assert!(grabbed.is_some(), "no grab at {x},{z} from {wx}");
            assert!(!w.caught().is_empty(), "let go at {x},{z} from {wx}");
        }
    }

    #[test]
    fn letting_go_lets_go_at_once_and_cuts_a_cable() {
        let cable = [Body { id: 9, a: V3::new(0.5, 0.0, 3.0), b: V3::new(0.5, 3.0, 3.0), r: 0.02, enemy: false, thin: true, mass: f64::INFINITY }];
        let mut w = Whip::new(Kit::default(), WRIST);
        let mut held_from = None;
        let mut cut = None;
        for k in 0..120 {
            let ask = Ask { grab: (k == 0).then_some(V3::new(0.5, 1.2, 3.0)), hold: k < 50, ..Ask::default() };
            w.step(WRIST, ask, &cable);
            if held_from.is_none() && !w.caught().is_empty() {
                held_from = Some(k);
            }
            if w.hits.iter().any(|h| h.kind == HitKind::Sever) {
                cut = Some(k);
            }
        }
        assert!(held_from.is_some(), "never held the cable");
        // held at least TUG once caught, then cut the step it is let go
        let held_from = held_from.unwrap();
        let let_go = 50.max(held_from + (TUG / DT).ceil() as usize);
        assert!(cut.is_some_and(|c| c.abs_diff(let_go) <= 1), "let go at step {let_go}, cut at {cut:?}");
    }

    /// A robot's torso the test moves itself, as the game would: the pull, damped by the line, and the deck under it.
    fn drag(aims: impl Fn(usize) -> (V3, bool), steps: usize) -> (Vec<V3>, Vec<V3>) {
        let (path, vels, _) = drag_as(Kit::default(), 80.0, aims, steps);
        (path, vels)
    }
    /// The same with a reel and a weight of its own; also the hardest the line pulled (N).
    fn drag_as(kit: Kit, mass: f64, aims: impl Fn(usize) -> (V3, bool), steps: usize) -> (Vec<V3>, Vec<V3>, f64) {
        let mut at = V3::new(0.0, 0.0, 3.5);
        let mut vel = V3::ZERO;
        let mut w = Whip::new(kit, WRIST);
        let (mut path, mut vels, mut most) = (Vec::new(), Vec::new(), 0.0f64);
        for k in 0..steps {
            let body = [Body { id: 1, a: at + V3::new(0.0, 0.55, 0.0), b: at + V3::new(0.0, 1.45, 0.0), r: 0.2, enemy: true, thin: false, mass }];
            let (aim, hold) = aims(k);
            w.step(WRIST, Ask { grab: (k == 0).then_some(V3::new(0.0, 1.0, 3.5)), hold, aim: Some(aim), ..Ask::default() }, &body);
            let mut acc = V3::ZERO;
            for h in w.hits.iter().filter(|h| h.kind == HitKind::Pull) {
                acc = acc + h.n.scale(h.amount);
                most = most.max(h.force);
            }
            // its feet hold it: the pull has to beat the friction of its weight on the deck (half g) to move it
            acc.y = 0.0;
            let grip = 0.5 * G;
            let push = acc.length();
            if push > grip {
                vel = vel + acc.scale((push - grip) / push * DT);
            } else {
                let slow = vel.length();
                vel = if slow > grip * DT { vel.scale(1.0 - grip * DT / slow) } else { V3::ZERO };
            }
            at = at + vel.scale(DT);
            path.push(at);
            vels.push(vel);
        }
        (path, vels, most)
    }

    #[test]
    fn a_big_robot_barely_moves_but_feels_the_whole_pull_and_a_stronger_reel_moves_it() {
        let side = V3::new(3.0, 1.0, 1.5);
        let start = V3::new(0.0, 0.0, 3.5);
        let (path, _, most) = drag_as(Kit::default(), 1500.0, |_| (side, true), 200);
        let moved = path[199].distance_to(start);
        assert!(moved < 1.0, "a 1500 kg robot was dragged {moved} m");
        assert!(most > 2900.0, "the line pulled only {most} N on it");
        let strong = Kit { pull: 30000.0, ..Kit::default() };
        let (path, _, _) = drag_as(strong, 1500.0, |_| (side, true), 200);
        let moved_strong = path[199].distance_to(start);
        assert!(moved_strong > moved + 1.0, "a stronger reel moved it {moved_strong} m, the standard {moved} m");
    }

    #[test]
    fn held_it_is_dragged_where_the_player_aims_and_a_let_go_throws_it() {
        // held, the aim swung out to the side: it follows, inside the line's reach
        let side = V3::new(3.0, 1.0, 1.5);
        let (path, _) = drag(|_| (side, true), 200);
        let end = path[199];
        assert!(end.set_y(0.0).distance_to(side.set_y(0.0)) < 0.6, "dragged to {end:?}, aimed at {side:?}");
        // swung to the side and let go mid-swing: it flies on that way after the line lets go
        let (path, vels) = drag(|k| (side, k < 75), 160);
        assert!(vels[80].x > 2.0, "let go at {:?}", vels[80]);
        assert!(path[159].x > path[80].x + 0.5, "did not fly on: {:?} then {:?}", path[80], path[159]);
    }

    #[test]
    fn a_tap_snaps_it_towards_the_player() {
        let (path, _) = drag(|_| (V3::new(0.0, 1.0, 3.5), false), 120);
        assert!(path[119].z < 3.0, "a tap left it at {:?}", path[119]);
    }

    #[test]
    fn a_thin_cable_does_not_let_the_line_through() {
        let cable = [Body { id: 9, a: V3::new(-3.0, 1.15, 2.0), b: V3::new(3.0, 1.15, 2.0), r: 0.015, enemy: false, thin: true, mass: f64::INFINITY }];
        let mut w = Whip::new(Kit::default(), WRIST);
        let (mut flips, mut side, mut crossings) = (0, 0.0f64, 0);
        for k in 0..60 {
            w.step(WRIST, Ask { strike: (k == 0).then_some(V3::new(0.0, 1.15, 5.0)), ..Ask::default() }, &cable);
            let cross = w.p.windows(2).find(|s| (s[0].z - 2.0) * (s[1].z - 2.0) < 0.0).map(|s| {
                let u = (2.0 - s[0].z) / (s[1].z - s[0].z);
                lerp(s[0].y, s[1].y, u) - 1.15
            });
            if let Some(y) = cross {
                crossings += 1;
                let now = y.signum();
                if side != 0.0 && now != side {
                    flips += 1;
                }
                side = now;
            }
        }
        assert!(crossings > 0, "the line never reached the cable");
        assert_eq!(flips, 0, "the line passed through the cable");
    }
}
