//! Climbing, in any place with ground at any height: up and down ladders, and pulling up onto ledges (machine tops,
//! pipe bundles, platform and gallery edges: any solid with a flat top in reach).
//!
//! The controls are the ones the fighter already has, so nothing new travels over the network:
//! - **Ladder**: walk into a ladder (on the ground or in a jump) and you take hold. Pushing into it climbs up, pulling
//!   away climbs down; at the top you climb off onto the top, at the bottom you step off onto the floor. Jump lets go,
//!   pushing off backwards. From above, walk out over the ladder's head and you swing onto it facing the wall.
//! - **Mantle**: against a ledge whose lip is within `REACH` of the feet, press jump while walking into it: the
//!   fighter pulls up onto the top, a committed move of 0.5 to 0.9 s by height. A lip too high for that is reached
//!   with the jump itself: in the air, walking into a ledge that comes within `REACH` pulls up the same way.
//! - **Steps** up to `STEP` (0.45 m) are walked up: walking into one, the fighter hops onto it (`step_up`). The
//!   capsule alone stopped at any step, even 0.2 m.
//! - **Dropping down** is walking off. A landing from up to 6 m is safe; a hard one ends in a deeper crouch.
//!
//! **Equipment.** Both hands climb, so for a climb or a mantle the held weapon (sword, gun, any of them) flies onto a
//! mount between the shoulder blades, slung diagonally (`back_mount`), and back to the hand on landing; the projected
//! shield switches off (no collider, and the view fades it out on `mode == "climb"`). A physical shield, when there
//! is one, docks flat on the back at `shield_dock`.
//!
//! While climbing nothing attacks (a queued attack is dropped), and a hit that shoves the fighter knocks them off.
//! The whole move is here, driven only by the inputs and stepped in the sim, so host and mirror agree: the mirror
//! sees `mode == "climb"` and the parts where the climbing pose puts them (pose.rs).
//!
//! What can be climbed is read from the solids (`places::Solid::kind`): `"ladder"` is a ladder, `"noclimb"` is never
//! climbed, and anything else with a flat top deep enough to stand on (`DEEP`) is a ledge. The test place `climb` has
//! one of each (place.rs). The queries (`Sim::ledge`, `Sim::ladder_near`) take a body's centre and heading, not a
//! fighter, so the robots can use them once they walk on ground at any height (they all still assume y = 0).
pub mod gear;
pub mod place;
mod pose;
#[cfg(test)]
mod tests;

use rapier3d::prelude::*;

use crate::core::{DT, GROUP, groups};
use crate::fighter::{G, LEGS, STAND};
use crate::math::{Q4, UP, V3, clamp, ease, wrap, yaw_of};
use crate::places::Solid;
use crate::sim::Sim;

/// How high a lip can be above the feet and still be pulled up onto: arms up, from standing, or from wherever a jump
/// has carried the feet (so a jump reaches higher: see `climb` check for the measured heights).
pub const REACH: f64 = 2.2;
/// A lip lower than this is a step or a jump, not a climb.
pub const LOW: f64 = 0.5;
/// The highest step walked up.
pub const STEP: f64 = 0.45;
/// A top must be this deep to stand on.
pub const DEEP: f64 = 0.6;
/// Up or down a ladder, m/s.
pub const LADDER_V: f64 = 2.2;
/// Rungs are this far apart from the ladder's foot (the view draws them there, the hands and feet hold them there).
pub const RUNG: f64 = 0.3;
/// The rungs of a ladder from `foot` to `top`, counted from 1 at the foot: the topmost is the last one at least 5 cm
/// under its top. A rung's middle is in the ladder's middle (`Ladder::mid`), half its thickness behind the face.
pub fn top_rung(foot: f64, top: f64) -> i64 {
    ((top - 0.05 - foot) / RUNG + 1e-6).floor() as i64
}
/// How hard a shove (m/s of the fighter's `shock`) knocks a climbing fighter off.
pub const KNOCK: f64 = 1.0;
/// The body's centre from a face it hugs: the capsule's radius and a little air.
const HUG: f64 = 0.32;
/// Farthest the body's centre can be from a face (or a ladder) and still take hold.
const NEAR: f64 = 0.65;
/// On a ladder, the feet this close under the top climb off onto it.
const TOPOUT: f64 = 0.35;

/// `Collider::user_data` of a place's solids (set when the place is built): what climbing may do with them.
pub const LADDER: u128 = 1;
pub const NOCLIMB: u128 = 2;
/// The tag a solid's kind gives its collider.
pub fn tag(kind: &str) -> u128 {
    match kind {
        "ladder" | "grip" => LADDER,
        "noclimb" => NOCLIMB,
        _ => 0,
    }
}

/// A ladder as a solid describes it: turned about y only, thin across its face.
#[derive(Clone, Copy, Debug)]
pub struct Ladder {
    pub mid: V3,
    /// across the ladder, horizontal (either way: which side is its front is the climber's side)
    pub a: V3,
    /// along the rungs
    pub w: V3,
    /// half its thickness
    pub thick: f64,
    /// half its width
    pub half: f64,
    pub top: f64,
    pub foot: f64,
}

pub fn ladder_of(s: &Solid) -> Ladder {
    let q = Q4::from_array(s.q);
    let x = V3::new(1.0, 0.0, 0.0).apply_quaternion(q).set_y(0.0).normalize();
    let z = V3::new(0.0, 0.0, 1.0).apply_quaternion(q).set_y(0.0).normalize();
    let (a, thick, w, half) = if s.h[0] < s.h[2] {
        (x, s.h[0], z, s.h[2])
    } else {
        (z, s.h[2], x, s.h[0])
    };
    Ladder {
        mid: V3::from_array(s.c),
        a,
        w,
        thick,
        half,
        top: s.c[1] + s.h[1],
        foot: s.c[1] - s.h[1],
    }
}

/// A ledge found by `Sim::ledge`.
#[derive(Clone, Copy, Debug)]
pub struct Ledge {
    /// the top's height
    pub lip: f64,
    /// out of the face, horizontal
    pub n: V3,
    /// along the face
    pub w: V3,
    /// the face where it was met, at the lip's height
    pub face: V3,
    /// where the body's centre rises, against the face (y unused)
    pub hug: V3,
    /// where the feet end up on the top
    pub stand: V3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// pulling up onto a top (also climbing off a ladder's head)
    Mantle,
    /// on a ladder
    Ladder,
    /// from a ladder's top, swinging out onto it
    Mount,
}

/// A climb under way.
#[derive(Clone, Copy, Debug)]
pub struct Climb {
    pub how: How,
    /// out of the face climbed (the fighter faces the other way)
    pub n: V3,
    /// along the face
    pub w: V3,
    /// a ladder: the middle of its front; a ledge: the face at the lip (y unused for a ladder)
    pub face: V3,
    /// the top's height
    pub lip: f64,
    /// a ladder's foot, its half width and half thickness
    pub foot: f64,
    pub half: f64,
    pub thick: f64,
    /// a timed move (mantle, mount): where the body's centre started, rises, and ends
    pub from: V3,
    pub hug: V3,
    pub stand: V3,
    pub t: f64,
    pub dur: f64,
    /// how far the lip was above the feet when the mantle began, and whether in the air
    pub rise: f64,
    pub air: bool,
    /// came off a ladder's head (the hands start on the rungs)
    pub off_ladder: bool,
    /// metres climbed on the ladder, and the way going this step (+1 up, -1 down, 0 holding)
    pub travel: f64,
    pub dir: f64,
    /// where the body's centre was asked to be last step (to notice being stuck)
    pub want: V3,
    /// where the hands and feet are (left, right), for the pose
    pub hands: [V3; 2],
    pub feet: [V3; 2],
}

/// The fighter's climbing state (`Fighter::climb`).
#[derive(Clone, Debug, Default)]
pub struct Climbing {
    pub now: Option<Climb>,
    /// seconds since letting go (no taking hold of a ladder again at once)
    pub off: f64,
    /// fastest fall so far in this flight, m/s downward; and whether the flight began as a jump
    pub fall: f64,
    pub jumped: bool,
    /// a hop up a step under way: seconds left of it, and the speed it carries forward over the edge
    pub hop: f64,
    pub hop_v: V3,
    /// the step's top
    pub hop_top: f64,
    /// the ship's getting-up pieces (gear.rs): seconds before a pulse pad throws again; a pulse flight's heading and
    /// how long it has flown; floating in a lift
    pub pulse: f64,
    pub fly: Option<V3>,
    pub fly_t: f64,
    pub float: bool,
}

fn solid_ground() -> QueryFilter<'static> {
    QueryFilter::default().groups(groups(0xffff, GROUP::GROUND))
}

impl Sim {
    fn tag_of(&self, c: ColliderHandle) -> u128 {
        self.world.colliders.get(c).map_or(0, |c| c.user_data)
    }
    /// Is a body (the fighter's capsule, a little slimmer) free of every solid with its centre at p?
    fn room_for(&self, p: V3) -> bool {
        let body = Capsule::new_y(0.72, 0.28);
        let at = Pose::from_parts(p.r(), Q4::IDENTITY.r());
        self.world.intersect_shape(at, &body, solid_ground()).next().is_none()
    }

    /// A ledge a body with its centre at `root` (feet STAND below) could pull itself onto going `dir`: a face close
    /// ahead, its lip LOW to REACH above the feet, a flat top at least DEEP deep, room to stand there and to rise by
    /// the face. Never a noclimb solid.
    pub fn ledge(&self, root: V3, dir: V3) -> Option<Ledge> {
        if !self.deep {
            return None;
        }
        let d = dir.set_y(0.0);
        if d.length_sq() < 1e-6 {
            return None;
        }
        let d = d.normalize();
        let feet = root.y - STAND;
        let filter = solid_ground();
        // the face: the nearest wall straight ahead, from the shins to above the head
        let mut near: Option<(f64, V3, V3)> = None;
        for h in [0.3, 0.6, 1.0, 1.45, 1.9] {
            let o = V3::new(root.x, feet + h, root.z);
            let Some((c, hit)) = self
                .world
                .cast_ray_and_get_normal(&Ray::new(o.r(), d.r()), NEAR as f32, true, filter)
            else {
                continue;
            };
            let t = hit.time_of_impact as f64;
            let n = V3::from(hit.normal);
            if t <= 1e-4 || n.y.abs() > 0.35 {
                continue;
            }
            if self.tag_of(c) == NOCLIMB {
                return None;
            }
            if near.is_none_or(|(t0, _, _)| t < t0) {
                near = Some((t, o.add_scaled(d, t), n.set_y(0.0).normalize()));
            }
        }
        let (t, at, n) = near?;
        if n.dot(d) > -0.5 {
            return None;
        }
        let inward = n.negate();
        // the top: straight down from above the reach, just behind the face and again a stand's depth in
        let hi = feet + REACH + 0.5;
        let down = |p: V3| -> Option<(f64, ColliderHandle)> {
            let len = hi - (feet + LOW - 0.3);
            let ray = Ray::new(V3::new(p.x, hi, p.z).r(), Vector::new(0.0, -1.0, 0.0));
            let (c, hit) = self.world.cast_ray_and_get_normal(&ray, len as f32, true, filter)?;
            let toi = hit.time_of_impact as f64;
            if toi <= 1e-4 {
                return Some((hi, c)); // inside something already: the top is out of reach
            }
            (hit.normal.y > 0.7).then_some((hi - toi, c))
        };
        let (lip, c) = down(at.add_scaled(inward, 0.3))?;
        if self.tag_of(c) == NOCLIMB || !(LOW..=REACH + 0.02).contains(&(lip - feet)) {
            return None;
        }
        let (back, _) = down(at.add_scaled(inward, DEEP + 0.02))?;
        if (back - lip).abs() > 0.12 {
            return None;
        }
        let gap = t * d.dot(inward);
        let hug = root.set_y(0.0).add_scaled(inward, gap - HUG);
        let stand = at.add_scaled(inward, 0.45).set_y(lip);
        // room on the top, and room for the body raised by the face
        let up = lip + STAND + 0.04;
        if !self.room_for(stand.set_y(up)) || !self.room_for(hug.set_y(up)) {
            return None;
        }
        Some(Ledge {
            lip,
            n,
            w: UP.cross(n).normalize(),
            face: at.set_y(lip),
            hug,
            stand,
        })
    }

    /// A ladder a body with its centre at `root` takes hold of going `dir`: Some((which solid, from the top)). From
    /// below or partway up: near its front, walking into it. From the top: standing on its top just behind it,
    /// walking out over its head.
    pub fn ladder_near(&self, root: V3, dir: V3) -> Option<(usize, Ladder, V3, bool)> {
        if !self.deep {
            return None;
        }
        let d = dir.set_y(0.0);
        if d.length_sq() < 1e-6 {
            return None;
        }
        let d = d.normalize();
        let feet = root.y - STAND;
        for (i, s) in self.deep_solids.iter().enumerate() {
            if s.kind != "ladder" && s.kind != "grip" {
                continue;
            }
            let l = ladder_of(s);
            let rel = (root - l.mid).set_y(0.0);
            let along = rel.dot(l.a);
            let side = if along >= 0.0 { 1.0 } else { -1.0 };
            let off = along.abs() - l.thick;
            // a body's width either side: once on, it is drawn to the middle
            if rel.dot(l.w).abs() > l.half + 0.35 {
                continue;
            }
            if feet < l.top - 0.6 && feet > l.foot - 0.4 && off > -0.05 && off < NEAR {
                let n = l.a.scale(side);
                if d.dot(n.negate()) > 0.5 {
                    return Some((i, l, n, false));
                }
            }
            if (feet - l.top).abs() < 0.25 && off > 0.0 && off < 0.9 {
                let n = l.a.scale(-side);
                if d.dot(n) > 0.6 {
                    return Some((i, l, n, true));
                }
            }
        }
        None
    }

    /// One step of climbing for the bound fighter, before the physics. True when it is climbing (or just took hold):
    /// then step_fighter does nothing else this step. Only in places with ground at any height.
    pub fn step_climb(&mut self, v: V3) -> bool {
        if !self.deep {
            return false;
        }
        let w = self.who;
        self.crew[w].f.climb.off += DT;
        if self.crew[w].f.climb.now.is_none() {
            if self.step_gear(v) {
                return true; // floating in a lift, or flying off a pulse pad
            }
            self.watch_fall(v);
            if self.take_hold() {
                return true;
            }
            self.hop_on(v);
            self.step_up(v);
            return false;
        }
        let f = &mut self.crew[w].f;
        if f.shock.length() > KNOCK {
            // hit: knocked off, away from the face
            let c = f.climb.now.expect("climbing");
            let push = f.shock.scale(0.8).add_scaled(c.n, 1.5);
            let p = f.pos;
            self.let_go(Some(push));
            self.emit("knocked", ev!["p" => p]);
            return false;
        }
        // nothing to attack with: both hands are busy
        if f.queued.is_some_and(|q| q.skill != "jump") {
            f.queued = None;
        }
        let how = f.climb.now.expect("climbing").how;
        match how {
            How::Mantle => self.step_mantle(),
            How::Ladder => self.step_ladder(),
            How::Mount => self.step_mount(),
        }
        let f = &mut self.crew[w].f;
        if let Some(c) = f.climb.now {
            // face the wall; the weapon on the back
            let fy = yaw_of(c.n.negate());
            f.face_v += (clamp(wrap(fy - f.facing) * 16.0, -13.0, 13.0) - f.face_v) * 0.16;
            f.facing += f.face_v * DT;
            f.aim_yaw = f.facing;
        }
        self.move_shield(DT);
        self.hold_sword();
        true
    }

    /// The torso's place: its centre and turn (local +x left, +y up the spine, +z forward).
    fn torso(&self) -> (V3, Q4) {
        let f = &self.crew[self.who].f;
        let id = f.parts.get("torso").expect("fighter part");
        (self.parts[id].p, self.parts[id].q)
    }
    /// Where a held weapon rides while both hands climb: on a mount between the shoulder blades, the grip low by the
    /// right shoulder blade and the blade up over the left shoulder, clear of the arms, the wall and the ladder.
    pub fn back_mount(&self, grip_len: f64) -> crate::fighter::Target {
        let (p, q) = self.torso();
        let grip = p + V3::new(-0.2, 0.28, -0.36).apply_quaternion(q);
        let d = V3::new(0.55, 0.83, -0.08).normalize().apply_quaternion(q);
        crate::fighter::Target {
            grip,
            d,
            com: grip.add_scaled(d, grip_len),
        }
    }
    /// Where a physical shield docks while climbing: flat on the back, face out (+z of the returned turn points away
    /// from the back). Nothing carries one yet; the projected shield simply switches off.
    pub fn shield_dock(&self) -> (V3, Q4) {
        let (p, q) = self.torso();
        (
            p + V3::new(0.0, 0.4, -0.34).apply_quaternion(q),
            q.multiply(Q4::from_axis_angle(UP, std::f64::consts::PI)),
        )
    }

    /// The fastest fall of this flight, and the landing: a hard one bends the knees deeper.
    fn watch_fall(&mut self, v: V3) {
        let w = self.who;
        let f = &mut self.crew[w].f;
        if f.lift > 0.06 {
            f.climb.fall = f.climb.fall.max(-v.y);
            f.climb.jumped |= f.jumped;
            return;
        }
        let (fall, jumped) = (f.climb.fall, f.climb.jumped);
        f.climb.fall = 0.0;
        f.climb.jumped = false;
        if fall > 7.0 {
            f.low = (f.low + (fall - 7.0) * 0.025).min(0.42);
        }
        if fall > 13.0 && !jumped {
            let p = f.pos.set_y(f.gy);
            self.emit("land", ev!["p" => p, "hard" => true]); // from 3 m up; a jump's landing is told by step_fighter
        }
    }

    /// Takes hold of a ladder walked into, or a ledge a jump has brought within reach.
    fn take_hold(&mut self) -> bool {
        let w = self.who;
        let f = &self.crew[w].f;
        if f.wish.length_sq() < 0.01 || !["guard", "recover", "windup"].contains(&f.mode) {
            return false;
        }
        let wish = f.wish;
        let (airborne, jumped, off) = (f.lift > 0.06, f.jumped, f.climb.off);
        let root = V3::from(self.world.bodies[f.root].translation());
        if off > 0.45
            && let Some((_, l, n, top)) = self.ladder_near(root, wish)
        {
            self.begin_ladder(l, n, top, root);
            return true;
        }
        if jumped
            && airborne
            && let Some(l) = self.ledge(root, wish)
        {
            self.begin_mantle(l, true, false);
            return true;
        }
        false
    }

    /// Walking into a step no higher than STEP: a short hop up onto it, forward over its edge. Not onto noclimb.
    fn step_up(&mut self, v: V3) {
        let w = self.who;
        let f = &self.crew[w].f;
        if f.lift > 0.06 || f.climb.hop > 0.0 || f.wish.length_sq() < 0.04 || f.mode == "dodge" || f.mode == "climb" {
            return;
        }
        let d = f.wish.set_y(0.0).normalize();
        let root = V3::from(self.world.bodies[f.root].translation());
        let feet = root.y - STAND;
        let filter = solid_ground();
        let o = V3::new(root.x, feet + 0.04, root.z);
        let Some((c, hit)) = self
            .world
            .cast_ray_and_get_normal(&Ray::new(o.r(), d.r()), 0.45, true, filter)
        else {
            return;
        };
        let t = hit.time_of_impact as f64;
        let n = V3::from(hit.normal).set_y(0.0);
        if t <= 1e-4 || hit.normal.y.abs() > 0.35 || n.normalize().dot(d) > -0.4 || self.tag_of(c) == NOCLIMB {
            return;
        }
        let inward = n.normalize().negate();
        let edge = o.add_scaled(d, t);
        let from = V3::new(0.0, feet + STEP + 0.05, 0.0);
        let p = edge.add_scaled(inward, 0.12).set_y(from.y);
        let Some((c, hit)) = self.world.cast_ray_and_get_normal(
            &Ray::new(p.r(), Vector::new(0.0, -1.0, 0.0)),
            (STEP + 0.05) as f32,
            true,
            filter,
        ) else {
            return;
        };
        let toi = hit.time_of_impact as f64;
        let rise = from.y - toi - feet;
        if toi <= 1e-4 || hit.normal.y < 0.7 || rise < 0.03 || self.tag_of(c) == NOCLIMB {
            return;
        }
        if !self.room_for(edge.add_scaled(inward, 0.3).set_y(feet + rise + STAND + 0.04)) {
            return;
        }
        // up a little past the step's height, and far enough forward over the flight to land on it
        let g = G * self.g_now.max(0.2);
        let up = (2.0 * g * (rise + 0.12)).sqrt();
        let fly = 2.0 * up / g;
        let ahead = v.set_y(0.0).dot(d).clamp(2.0, crate::fighter::RUN);
        let f = &mut self.crew[w].f;
        f.climb.hop = fly;
        f.climb.hop_v = d.scale(ahead);
        f.climb.hop_top = feet + rise;
        let root = f.root;
        // straight up while the step's face is in the way: pressing on its edge would throw the body off it
        let toward = (t - 0.31).max(0.0) / (fly * 0.4);
        self.world.bodies[root].set_linvel(d.scale(toward.min(ahead)).set_y(up).r(), true);
    }

    /// During a hop up a step, the feet keep carrying the body forward: the face stops it until it is high enough,
    /// then it goes over.
    fn hop_on(&mut self, v: V3) {
        let w = self.who;
        let f = &mut self.crew[w].f;
        if f.climb.hop <= 0.0 {
            return;
        }
        f.climb.hop -= DT;
        let root = f.root;
        let feet = V3::from(self.world.bodies[root].translation()).y - STAND;
        if feet > f.climb.hop_top + 0.01 {
            let hv = f.climb.hop_v;
            f.climb.hop = f.climb.hop.min(0.1);
            if v.set_y(0.0).dot(hv.normalize()) < hv.length() {
                self.world.bodies[root].set_linvel(hv.set_y(v.y).r(), true);
            }
        }
    }

    /// The jump button, standing against a ledge in reach: pull up onto it instead of jumping. True if it began.
    pub fn try_mantle(&mut self) -> bool {
        let w = self.who;
        let f = &self.crew[w].f;
        if !self.deep || f.wish.length_sq() < 0.01 {
            return false;
        }
        let root = V3::from(self.world.bodies[f.root].translation());
        match self.ledge(root, f.wish) {
            Some(l) => {
                self.begin_mantle(l, false, false);
                true
            }
            None => false,
        }
    }

    fn start_climb(&mut self, c: Climb) {
        let w = self.who;
        let f = &mut self.crew[w].f;
        f.climb.now = Some(c);
        f.mode = "climb";
        f.t = 0.0;
        f.queued = None;
        f.jumped = false;
        f.plan = None;
        f.threat = None;
        f.coming = None;
        f.climb.fall = 0.0;
        f.climb.jumped = false;
        let b = &mut self.world.bodies[f.root];
        b.set_gravity_scale(0.0, true);
        b.set_linvel(Vector::ZERO, true);
    }

    fn limbs_now(&self, root: V3, w: V3) -> ([V3; 2], [V3; 2]) {
        let f = &self.crew[self.who].f;
        let hand = |s: f64| root.add_scaled(w, s * 0.35).set_y(root.y + 0.1);
        ([hand(1.0), hand(-1.0)], [f.gait.feet[0].p, f.gait.feet[1].p])
    }

    fn begin_mantle(&mut self, l: Ledge, air: bool, off_ladder: bool) {
        let w = self.who;
        let root = V3::from(self.world.bodies[self.crew[w].f.root].translation());
        let rise = l.lip - (root.y - STAND);
        let (mut hands, mut feet) = self.limbs_now(root, l.w);
        if let Some(c) = self.crew[w].f.climb.now {
            (hands, feet) = (c.hands, c.feet);
        }
        let (foot, half, thick, travel) = self.crew[w]
            .f
            .climb
            .now
            .map_or((0.0, 0.0, 0.0, 0.0), |c| (c.foot, c.half, c.thick, c.travel));
        self.start_climb(Climb {
            how: How::Mantle,
            n: l.n,
            w: l.w,
            face: l.face,
            lip: l.lip,
            foot,
            half,
            thick,
            from: root,
            hug: l.hug,
            stand: l.stand,
            t: 0.0,
            dur: clamp(0.42 + 0.19 * rise, 0.5, 0.9),
            rise,
            air,
            off_ladder,
            travel,
            dir: 0.0,
            want: root,
            hands,
            feet,
        });
        let p = l.face;
        self.emit("mantle", ev!["p" => p, "h" => rise, "air" => air]);
    }

    fn begin_ladder(&mut self, l: Ladder, n: V3, top: bool, root: V3) {
        let (hands, feet) = self.limbs_now(root, l.w);
        let face = l.mid.set_y(0.0).add_scaled(n, l.thick);
        self.start_climb(Climb {
            how: if top { How::Mount } else { How::Ladder },
            n,
            w: l.w,
            face,
            lip: l.top,
            foot: l.foot,
            half: l.half,
            thick: l.thick,
            from: root,
            hug: face.add_scaled(n, HUG),
            stand: root,
            t: 0.0,
            dur: 0.75,
            rise: 0.0,
            air: false,
            off_ladder: false,
            travel: 0.0,
            dir: 0.0,
            want: root,
            hands,
            feet,
        });
        let p = face.set_y(root.y);
        self.emit("ladder", ev!["p" => p, "top" => top]);
    }

    /// Lets go of whatever is climbed: gravity again, and the body's speed set to vel (None: as it is).
    pub fn let_go(&mut self, vel: Option<V3>) {
        let w = self.who;
        let f = &mut self.crew[w].f;
        f.climb.fly = None;
        if f.climb.float {
            f.climb.float = false;
            self.world.bodies[f.root].set_gravity_scale((G / 9.81) as f32, true);
        }
        if f.climb.now.take().is_none() {
            return;
        }
        f.climb.off = 0.0;
        if f.mode == "climb" {
            f.mode = "guard";
            f.t = 0.0;
        }
        f.flew = true; // the feet are set down afresh where they land
        let b = &mut self.world.bodies[f.root];
        b.set_gravity_scale((G / 9.81) as f32, true);
        if let Some(v) = vel {
            b.set_linvel(v.r(), true);
        }
    }

    /// Sends the body's centre toward p this step; false (and lets go) if something has held it back.
    fn drive_to(&mut self, p: V3) -> bool {
        let w = self.who;
        let root = self.crew[w].f.root;
        let rp = V3::from(self.world.bodies[root].translation());
        let c = self.crew[w].f.climb.now.as_mut().expect("climbing");
        if rp.distance_to(c.want) > 0.3 {
            self.let_go(Some(V3::ZERO));
            let p = rp;
            self.emit("letgo", ev!["p" => p]);
            return false;
        }
        c.want = p;
        self.world.bodies[root].set_linvel(((p - rp) / DT).r(), true);
        true
    }

    fn step_mantle(&mut self) {
        let w = self.who;
        let c = self.crew[w].f.climb.now.as_mut().expect("climbing");
        c.t += DT;
        let u = (c.t / c.dur).min(1.0);
        let top = c.lip + STAND + 0.04;
        // up by the face, then forward onto the top
        let p = if u < 0.6 {
            let k = (u / 0.15).min(1.0);
            let e = ease(u / 0.6);
            c.from
                .set_y(0.0)
                .lerp(c.hug.set_y(0.0), k)
                .set_y(c.from.y + (top - c.from.y) * e)
        } else {
            c.hug
                .set_y(0.0)
                .lerp(c.stand.set_y(0.0), ease((u - 0.6) / 0.4))
                .set_y(top)
        };
        let (done, stand, lip) = (c.t >= c.dur, c.stand, c.lip);
        if !self.drive_to(p) || !done {
            return;
        }
        self.let_go(Some(V3::ZERO));
        let f = &mut self.crew[w].f;
        f.flew = false;
        f.gy = lip;
        f.gait.floor = lip;
        let facing = f.facing;
        f.gait.place(stand, facing, LEGS.width, 0.0);
        self.emit("climbed", ev!["p" => stand]);
    }

    fn step_mount(&mut self) {
        let w = self.who;
        let c = self.crew[w].f.climb.now.as_mut().expect("climbing");
        c.t += DT;
        let u = (c.t / c.dur).min(1.0);
        // out over the ladder's head at the top's height, then down until the hands hold its top
        let low = c.lip + STAND - 1.25;
        let out = c.hug.set_y(0.0);
        let p = if u < 0.45 {
            c.from.set_y(0.0).lerp(out, ease(u / 0.45)).set_y(c.from.y + 0.03)
        } else {
            out.set_y(c.from.y + 0.03 + (low - c.from.y - 0.03) * ease((u - 0.45) / 0.55))
        };
        if c.t >= c.dur {
            c.how = How::Ladder;
            c.t = 0.0;
        }
        self.drive_to(p);
    }

    fn step_ladder(&mut self) {
        let w = self.who;
        let f = &self.crew[w].f;
        let root = f.root;
        let rp = V3::from(self.world.bodies[root].translation());
        let c = f.climb.now.expect("climbing");
        if f.queued.is_some_and(|q| q.skill == "jump") {
            // jump: push off backwards
            let v = c.n.scale(3.2).set_y(4.0);
            self.let_go(Some(v));
            let f = &mut self.crew[w].f;
            f.queued = None;
            f.jumped = true;
            f.dove = false;
            let p = f.pos;
            self.emit("jump", ev!["p" => p]);
            return;
        }
        let k = f.wish.set_y(0.0).dot(c.n.negate());
        let mut dir = if k > 0.3 {
            1.0
        } else if k < -0.3 {
            -1.0
        } else {
            0.0
        };
        let feet = rp.y - STAND;
        if dir < 0.0 && feet - self.ground_at(rp.x, rp.z, rp.y - 0.6) < 0.05 {
            self.let_go(Some(V3::ZERO)); // down at the floor: step off
            return;
        }
        if dir > 0.0 && feet >= c.lip - TOPOUT {
            // at the top: climb off onto it, if there is room to stand
            let wall = c.face.add_scaled(c.n, -2.0 * c.thick);
            let stand = wall.add_scaled(c.n, -0.45).set_y(c.lip);
            if self.room_for(stand.set_y(c.lip + STAND + 0.04)) {
                let l = Ledge {
                    lip: c.lip,
                    n: c.n,
                    w: c.w,
                    face: wall.set_y(c.lip),
                    hug: rp.set_y(0.0),
                    stand,
                };
                self.begin_mantle(l, false, true);
                return;
            }
            dir = 0.0;
        }
        let up = rp.y + dir * LADDER_V * DT;
        let p = rp.set_y(0.0).lerp(c.hug.set_y(0.0), 0.1).set_y(up);
        let c = self.crew[w].f.climb.now.as_mut().expect("climbing");
        c.dir = dir;
        c.travel += dir.abs() * LADDER_V * DT;
        c.t += DT;
        self.drive_to(p);
    }
}
