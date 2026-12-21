//! The fighter (src/fighter.js). You give the intent (move, aim, attack); it works out how to carry that out when
//! something gets in the way.
//!
//! Every function of fighter.js is here, in the JS order: making a fighter, input (steer, use_skill), the stroke choice
//! (pick_stroke), aiming at real cubes (spot_on), where the weapon wants to be (sword_target), noticing limbs (foresee,
//! crossing), the step (step_fighter, step_moves), the thrust's line (line_up), room to swing (room_ahead), the
//! landing's shove (quake), the shield (blocking, move_shield), the sword arm (hold_sword, drop_sword), shoves and
//! falls (shocked, spring_off, fall, step_fallen) and the pose (pose_fighter).
use std::f64::consts::PI;

use rapier3d::prelude::*;

use crate::arms::{self, HARM, How};
use crate::core::{DT, GROUP, LimbId, Named, Owner, PartId, groups};
use crate::gait::{Gait, Legs};
use crate::math::{
    KneeMem, Q4, UP, V3, Z, approach, clamp, follow, frame, knee, limit, turn_x, wrap, yaw_dir, yaw_dir_y, yaw_of,
    yaw_q,
};
use crate::graft::Feet;
use crate::ragdoll::{self, Parent, SKELETON};
use crate::sim::Sim;

pub const FIGHTER_KG: f64 = 105.0;
pub const STAND: f64 = 1.05;
/// gravity on the fighter's body (m/s²): heavier than the world's, so steps land firmly
pub const G: f64 = 28.0;
pub const REACH: f64 = 1.9;
/// From the shoulder to the sword hand with the arm out in a cut: nearly straight (upper arm 0.47, forearm 0.6).
pub const ARM: f64 = 0.95;
/// From the shoulder to the sword hand with the arm raised for a cut: the elbow open to about 140 degrees.
const RAISED: f64 = 1.02;
/// How far the sword shoulder lifts with the arm raised.
const LIFT: f64 = 0.06;
pub const LEAP: f64 = 0.75;
/// m/s upward: about 1.1 m high at normal gravity, higher as gravity weakens
pub const JUMP: f64 = 7.85;
/// m/s downward from the booster, once a jump (Space again in the air)
pub const DIVE: f64 = 6.0;
/// m/s² of steering in the air (suit thrusters): enough to aim a landing, not to fly
pub const AIR: f64 = 9.0;
pub const RUN: f64 = 6.6;
pub const HITS: u32 = GROUP::LIMB | GROUP::MONSTER | GROUP::DEBRIS | GROUP::MOB;

pub const LEGS: Legs = Legs {
    stride: |v| 1.0 + 0.37 * v,
    plant: |v| clamp(0.66 - 0.058 * v, 0.28, 0.62),
    lift: |v| 0.12 + 0.04 * v,
    width: 0.27,
    narrow: 0.12,
    start: 0.6,
    full: 3.0,
    reach: 0.95,
    loose: 0.3,
    quick: 0.2,
    toe: 0.95,
    heel: 0.35,
    ball: 0.24,
    back: 0.12,
    sole: 0.135,
    drive: 1.0,
};

// The shape of a strike: draw back, gather for a beat, then speed builds all the way into the target and dies just
// past it.
pub const DRAW: f64 = 0.16;
pub const GATHER: f64 = 0.1;
pub const SLOW: f64 = 5.0;
pub const FAST: f64 = 24.0;
pub const BRAKE: f64 = 330.0;
/// Sword and shield: the shield is in the way of a wide sweep, so the cuts are light ones across the front, high on
/// one side to low on the other, each coming back the other way so they cross in front of the shield.
pub mod cross {
    /// how far round to one side the blade is drawn before a cut, and how far past the aim it follows through (rad)
    pub const DRAW: f64 = 0.95;
    pub const FOLLOW: f64 = 0.75;
    /// the hand's height (m) where the cut crosses the aim, and how much it drops per radian of the cut: it comes
    /// down from high on one side to low on the other; the blade's pitch the same way
    pub const MID_H: f64 = 1.15;
    pub const DROP_H: f64 = 1.0;
    /// after the aim it drops more slowly, staying in the band where robots are
    pub const DROP_AFTER: f64 = 0.3;
    pub const DROP_PITCH: f64 = 0.6;
    /// drawn up to, on either side: the hand's height and the blade's pitch; and how high above the shoulder (m)
    /// the raised arm holds the hand
    pub const HIGH_H: f64 = 2.2;
    pub const HIGH_PITCH: f64 = 1.1;
    pub const HIGH_UP: f64 = 0.72;
    /// how much of the blade's direction follows the forearm through a cut (the wrist kept nearly straight)
    pub const WRIST: f64 = 0.85;
    /// blade speed (rad/s, before the sword's weight): sets off quicker than a full cut, tops out lower
    pub const SLOW: f64 = 8.0;
    pub const FAST: f64 = 17.0;
    /// the draw is this much quicker than a full cut's
    pub const QUICK: f64 = 0.85;
    /// harm against a full cut's
    pub const HARM: f64 = 0.75;
    /// shoulder to sword hand through the cut (m; the arm is 1.07 long): nearly straight, the elbow open
    pub const REACH: f64 = 1.05;
    /// the arm straightens fully with this much room ahead (m), and stays bent with less than ROOM_MIN
    pub const ROOM_MIN: f64 = 0.4;
    pub const ROOM_FULL: f64 = 0.75;
    /// where the shield is held through a cut: tucked in on the left, out of the blade's way
    pub const SHIELD_YAW: f64 = 1.0;
    pub const SHIELD_DIST: f64 = 0.52;
}
/// A cut with sword and shield (`cross`): flat strokes only, the shield whole.
pub fn crossing(f: &Fighter) -> bool {
    f.arm == "sword" && f.sh.broken <= 0.0 && !f.over
}
/// How fast a hammer's sweep sets off (rad/s, before its weight is taken into account): it comes round out of the
/// draw without stopping, faster than a sword's SLOW.
pub const HAMMER_START: f64 = 11.0;
pub const SETTLE: f64 = 0.13;
/// The thrust: how far forward of the body the hand goes at full stretch (beyond 0.5 m), and how far it comes in
/// toward the middle line from the right hip, so the arm is driven straight out in front.
pub const THRUST_REACH: f64 = 1.25;
pub const THRUST_IN: f64 = 0.24;
/// how much space a sword needs in front of the fighter to swing properly
pub const ROOM: f64 = 1.35;

/// Every skill a button can ask for (JS strings; kept static so a queued skill is a `&'static str`).
const SKILLS: [&str; 7] = ["attack", "block", "thrust", "slam", "bash", "dodge", "jump"];

/// The shield: where it is held around the body, and what it has taken.
#[derive(Clone, Debug)]
pub struct Shield {
    pub yaw: f64,
    pub dist: f64,
    pub h: f64,
    pub p: V3,
    pub q: Q4,
    pub pp: V3,
    pub pq: Q4,
    pub hit: f64,
    pub hit_at: V3,
    pub up: bool,
    pub strain: f64,
    pub broken: f64,
    /// a box on the fighter's root body
    pub col: ColliderHandle,
}

/// The weapon in hand (JS `S`): one free body the arms steer, whichever weapon it is.
#[derive(Clone, Debug)]
pub struct Sword {
    pub kind: &'static str,
    pub mass: f64,
    /// `S.I` of the JS
    pub inertia: f64,
    pub p: V3,
    pub q: Q4,
    pub pp: V3,
    pub pq: Q4,
    pub tp: Option<V3>,
    pub td: Option<V3>,
    pub rb: RigidBodyHandle,
    pub col: ColliderHandle,
}

/// A committed move meeting something: what, how hard in all, and the hardest single hit.
#[derive(Clone, Debug)]
pub struct Clash {
    pub mode: &'static str,
    pub what: String,
    /// `J` of the JS
    pub j: f64,
    /// 0 until the first hit (JS undefined)
    pub top: f64,
}

/// A skill asked for and waiting for the fighter to be ready, and how long it has waited.
#[derive(Clone, Copy, Debug)]
pub struct Queued {
    pub skill: &'static str,
    pub t: f64,
}

/// Something coming at the fighter (foresee): in how long, from which compass direction, at what height, and which
/// piece. `seg` is that piece's body (a limb segment, a loose piece, or a robot's root): the JS `T.seg` was only ever
/// read for its body.
#[derive(Clone, Copy, Debug)]
pub struct Threat {
    pub t: f64,
    pub yaw: f64,
    pub h: f64,
    pub seg: RigidBodyHandle,
    pub limb: Option<LimbId>,
    /// what a player calls it: claw | tail | wing | leg | debris | robot
    pub name: &'static str,
    /// which way round it travels
    pub sg: f64,
}

/// The loaded beam (arms.js `F.beam`): its start, end and direction, its width, whether it ends on something, and how
/// many steps it has burned.
#[derive(Clone, Debug, Default)]
pub struct Beam {
    pub n: u32,
    pub a: V3,
    pub b: V3,
    pub d: V3,
    pub r: f64,
    pub hit: bool,
}

/// What an arm remembers between steps (JS `F.limbs.L` / `.R`): the elbow's side, and the last turn of the upper arm
/// and forearm, so they follow smoothly.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArmMem {
    pub knee: KneeMem,
    pub u: Option<Q4>,
    pub f: Option<Q4>,
}

/// Where the weapon wants to be: the rear hand, the weapon's direction, and its balance point.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub grip: V3,
    pub d: V3,
    pub com: V3,
}

/// The thrust's line (line_up): the point to strike, how far ahead it is, and its score (lower is better).
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub w: V3,
    pub f: f64,
    pub score: f64,
}

/// One fighter's state (JS `F`). Fields keep the JS names in snake_case; JS "unset" is None, false or 0.
#[derive(Clone, Debug)]
pub struct Fighter {
    pub i: usize,
    pub pos: V3,
    /// how high the body is carried above standing on y = 0 (below 0 only in the deep room)
    pub air: f64,
    /// the ground's height under the fighter
    pub gy: f64,
    /// how high above that ground: in the air when more than a few cm
    pub lift: f64,
    pub facing: f64,
    pub face_v: f64,
    pub up: bool,
    pub rest: f64,
    pub wish: V3,
    pub aim: V3,
    pub aim_yaw: f64,
    pub queued: Option<Queued>,
    pub hot: f64,
    pub mode: &'static str,
    pub t: f64,
    pub arm: &'static str,
    pub point: Option<V3>,
    pub beam: Option<Beam>,
    pub shot: f64,
    pub gd: V3,
    pub phi: f64,
    pub pitch: f64,
    pub h: f64,
    pub w: f64,
    pub dir: f64,
    pub end: f64,
    pub aim_h: f64,
    pub leap_id: u32,
    pub rolled: f64,
    pub kg: f64,
    pub course: V3,
    pub clash: Option<Clash>,
    pub quiet: f64,
    pub load: f64,
    pub holding: bool,
    pub spent: bool,
    pub jar: f64,
    pub give: f64,
    pub after: f64,
    pub tuck: f64,
    pub tucked: f64,
    /// 0..1, how far a free run has taken over: body up and over the feet, arms swinging, the blade carried upright
    pub carry: f64,
    /// 0..1, how far the sword arm is reaching out through a cut: a swordsman cuts at the full length of the arm;
    /// close in (`room`) the elbow stays bent
    pub stretch: f64,
    /// 0..1, how far the sword arm is raised up and out for a cut being wound up: from the right, high by the right
    /// side with the blade cocked back; overhead, high over the right shoulder
    pub cock: f64,
    /// clear room ahead as the last windup or swing measured it (9: nothing near)
    pub room: f64,
    pub weight: f64,
    pub over: bool,
    pub flat: bool,
    pub mark: Option<PartId>,
    pub arc: f64,
    pub hum: bool,
    pub eager: f64,
    pub shock: V3,
    pub lean: V3,
    pub contact: f64,
    pub coming: Option<Threat>,
    pub threat: Option<Threat>,
    pub plan: Option<&'static str>,
    pub calm: f64,
    pub seen: f64,
    pub look: V3,
    pub grip: f64,
    pub rise: f64,
    pub gait: Gait,
    /// what each arm remembers, left then right (JS `F.limbs`, emptied when the fighter stands up again)
    pub limbs: [ArmMem; 2],
    pub parts: Named,
    pub joints: Vec<ImpulseJointHandle>,
    /// where each part lay when the ragdoll got up, to blend from while rising (JS `F.from`)
    pub from: Vec<(String, V3, Q4)>,
    pub met: bool,
    pub tw: f64,
    pub low: f64,
    pub sh: Shield,
    pub root: RigidBodyHandle,
    pub col: ColliderHandle,
    // ---- set along the way in the JS
    pub block: bool,
    pub brushed: u32,
    pub leant: u32,
    pub fell: bool,
    pub struck: bool,
    pub jab: f64,
    pub jab_h: f64,
    pub jw: f64,
    pub stroke: Option<&'static str>,
    pub answer: Option<&'static str>,
    pub mach_struck: bool,
    pub held: f64,
    pub stamp: u32,
    pub tilt: f64,
    pub soften: f64,
    pub torn: f64,
    pub dive: f64,
    pub dove: bool,
    pub jumped: bool,
    pub land: Option<V3>,
    pub dash: Option<V3>,
    /// the lean last step, smoothed (JS `F.ls`)
    pub ls: Option<V3>,
    /// the feet were tucked up in the air last step (JS kept it on the gait as `gait.flew`)
    pub flew: bool,
    /// on a ladder or pulling up onto a ledge (crate::climb)
    pub climb: crate::climb::Climbing,
}

/// One member of the crew (JS `{ i, F, S }`), plus the root's speed before the physics step (JS `c.before`).
#[derive(Clone, Debug)]
pub struct Crew {
    pub i: usize,
    pub f: Fighter,
    pub s: Sword,
    pub before: V3,
}

/// JS Math.sign: 0 (or NaN) stays as it is.
fn js_sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}
/// JS `Math.sign(x) || or`.
fn sign_or(x: f64, or: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        or
    }
}

/// Begins a move the player asked for (the `start` of stepFighter).
fn start(f: &mut Fighter, mode: &'static str) {
    f.mode = mode;
    f.t = 0.0;
    f.w = 0.0;
    f.met = false;
    f.queued = None;
    f.shot = 0.0;
    f.hot = if arms::arm(f.arm).hip { 1.4 } else { 0.7 };
    f.load = 0.0;
}
/// Changes mode (the `go` of stepMoves). stamp: each blow strikes a robot once.
fn go(f: &mut Fighter, mode: &'static str) {
    f.mode = mode;
    f.t = 0.0;
    f.w = 0.0;
    f.met = false;
    if ["swing", "chop", "thrust", "leap", "bash"].contains(&mode) {
        f.stamp += 1;
    }
}
/// Draws a weapon arm back to `side` radians round from where the body faces, without wrapping: it goes round that
/// side however the body turns meanwhile, never the short way through the front.
fn draw_back(f: &mut Fighter, side: f64, pitch: f64, h: f64, k: f64) {
    let rel = wrap(f.phi - f.facing);
    f.w = clamp((side - rel) * k, -19.0, 19.0);
    f.phi += f.w * DT;
    f.pitch += (pitch - f.pitch) * (k * DT).min(1.0);
    f.h += (h - f.h) * (k * DT).min(1.0);
}
/// Turns the sword arm toward a yaw, pitch and height, at rate k (the `ease` of stepMoves).
fn ease_arm(f: &mut Fighter, phi: f64, pitch: f64, h: f64, k: f64) {
    f.w = clamp(wrap(phi - f.phi) * k, -19.0, 19.0);
    f.phi += f.w * DT;
    f.pitch += (pitch - f.pitch) * (k * DT).min(1.0);
    f.h += (h - f.h) * (k * DT).min(1.0);
}
/// The shield plate (half 0.42 wide, 0.6 tall, 0.05 thick) held at yaw, dist out and h up from a body at pos: is p
/// inside it, grown by margin?
pub fn in_shield(p: V3, pos: V3, air: f64, yaw: f64, dist: f64, h: f64, margin: f64) -> bool {
    let c = pos.add_scaled(yaw_dir(yaw), dist).set_y(h + air);
    let l = (p - c).apply_quaternion(yaw_q(yaw).multiply(turn_x(-0.1)).invert());
    l.x.abs() < 0.42 + margin && l.y.abs() < 0.6 + margin && l.z.abs() < 0.05 + margin
}

/// A running arm's swing, -1 back to +1 forward, for the right arm (the left swings the other way): it follows the
/// left foot, as arms swing against the legs. Zero unless running free (`carry`).
fn swing(f: &Fighter) -> f64 {
    let reach = (f.gait.feet[0].p - f.gait.feet[1].p).dot(yaw_dir(f.facing));
    clamp(reach / 0.8, -1.0, 1.0) * f.carry
}

/// A blow is done: settle into recover (the `rest` of stepMoves).
fn rest(f: &mut Fighter) {
    f.flat = f.mode == "swing" && !f.over;
    f.struck = ["swing", "chop", "leap"].contains(&f.mode);
    f.rest = sign_or(wrap(f.phi - f.facing), f.rest);
    go(f, "recover");
}
/// The swing sets off: overhead, or round the long way from the side it was drawn back to (the `launch` of stepMoves).
fn launch(f: &mut Fighter) {
    if f.over {
        go(f, "swing");
        f.arc = f.pitch + 0.42;
        f.hum = false;
        return;
    }
    if crossing(f) {
        // across the front the short way, from the side it was drawn to, a little past the aim
        let dir = -f.rest;
        let arc = (wrap(f.aim_yaw + dir * cross::FOLLOW - f.phi) * dir).max(0.5);
        go(f, "swing");
        f.spent = false;
        f.dir = dir;
        f.arc = arc;
        f.end = f.phi + dir * arc;
        f.hum = false;
        return;
    }
    let a = wrap(f.aim_yaw - f.phi);
    let d = -f.rest;
    let mut turn = a;
    if js_sign(turn) != d {
        turn += d * 2.0 * PI;
    }
    if turn.abs() > 4.0 {
        turn = a;
    }
    go(f, "swing");
    f.spent = false;
    f.dir = sign_or(turn, 1.0);
    f.arc = turn.abs() + 1.6;
    f.end = f.phi + f.dir * f.arc;
    f.hum = false;
}
/// The cubes of a grid, every `step`-th along each axis (the triple loops of the JS).
fn cubes(g: &crate::voxels::Grid, step: usize) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
    (0..g.nz).step_by(step).flat_map(move |z| {
        (0..g.ny).step_by(step).flat_map(move |y| {
            (0..g.nx)
                .step_by(step)
                .filter(move |&x| g.get(x as i64, y as i64, z as i64) != 0)
                .map(move |x| (x, y, z))
        })
    })
}
/// One cube's middle in the part's frame.
fn local(g: &crate::voxels::Grid, (x, y, z): (usize, usize, usize)) -> V3 {
    V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64))
}

impl Sim {
    /// Builds fighter i of n, adds it to the crew and binds it (JS makeFighter set this.F and this.S; reset then
    /// pushed { i, F, S }).
    pub fn make_fighter(&mut self, i: usize, n: usize) {
        let starts: Vec<(f64, f64)> = if let Some(map) = &self.map {
            map.rooms
                .iter()
                .flat_map(|r| r.players.iter().map(|s| (s.x, s.z)))
                .collect()
        } else if let Some(place) = &self.place {
            let s = (place.start)();
            vec![(s.x, s.z)]
        } else {
            Vec::new()
        };
        let at = if starts.is_empty() {
            None
        } else {
            Some(starts[i % starts.len()])
        }; // in the ship: the map's start spots (all face north for now)
        let z0 = at.map_or(8.0, |a| a.1);
        let x0 = match at {
            // a place has one start: the crew stands side by side along x, not on top of each other
            Some(a) if self.map.is_none() => a.0 + (i / starts.len()) as f64 * 2.4,
            Some(a) => a.0 + (i / starts.len()) as f64 * 0.8,
            None => (i as f64 - (n as f64 - 1.0) / 2.0) * 2.4, // side by side, facing the giant
        };
        let min = CoefficientCombineRule::Min;
        let root = self.world.insert_body(
            RigidBodyBuilder::dynamic()
                .translation(Vector::new(x0 as f32, STAND as f32, z0 as f32))
                .can_sleep(false)
                .gravity_scale((G / 9.81) as f32)
                .lock_rotations(),
        );
        let col = self.world.insert_collider(
            ColliderBuilder::capsule_y(0.75, 0.3)
                .mass(FIGHTER_KG as f32)
                .friction(0.0)
                .friction_combine_rule(min)
                .restitution_combine_rule(min)
                .collision_groups(groups(GROUP::FIGHTER, HITS | GROUP::GROUND)),
            Some(root),
        );
        let sh_col = self.world.insert_collider(
            ColliderBuilder::cuboid(0.42, 0.6, 0.05)
                .density(0.0)
                .friction(0.1)
                .friction_combine_rule(min)
                .restitution(0.25)
                .collision_groups(groups(GROUP::FIGHTER, HITS)),
            Some(root),
        );
        let arm = self.arm;
        let f = Fighter {
            i,
            pos: V3::new(x0, 0.0, z0),
            air: 0.0,
            gy: 0.0,
            lift: 0.0,
            facing: PI,
            face_v: 0.0,
            up: true,
            rest: -1.0,
            wish: V3::ZERO,
            aim: V3::ZERO,
            aim_yaw: PI,
            queued: None,
            hot: 0.0,
            mode: "guard",
            t: 0.0,
            arm,
            point: None,
            beam: None,
            shot: 0.0,
            gd: V3::new(0.0, 0.0, -1.0),
            phi: PI - 0.65,
            pitch: 0.85,
            h: 1.2,
            w: 0.0,
            dir: 1.0,
            end: 0.0,
            aim_h: 1.0,
            leap_id: 0,
            rolled: 0.0,
            kg: FIGHTER_KG,
            course: V3::ZERO,
            clash: None,
            quiet: 1.0,
            load: 0.0,
            holding: false,
            spent: false,
            jar: 0.0,
            give: 1.0,
            after: 0.0,
            tuck: 0.0,
            tucked: 0.0,
            carry: 0.0,
            stretch: 0.0,
            cock: 0.0,
            room: 9.0,
            weight: 0.0,
            over: false,
            flat: true,
            mark: None,
            arc: 3.0,
            hum: false,
            eager: 0.0,
            shock: V3::ZERO,
            lean: V3::ZERO,
            contact: 0.0,
            coming: None,
            threat: None,
            plan: None,
            calm: 0.0,
            seen: 0.0,
            look: V3::new(0.0, 1.0, 0.0),
            grip: 1.0,
            rise: 1.0,
            gait: Gait::new(LEGS, V3::new(x0, 0.0, z0), PI),
            limbs: Default::default(),
            parts: Named::default(),
            joints: Vec::new(),
            from: Vec::new(),
            met: false,
            tw: 0.0,
            low: 0.0,
            sh: Shield {
                yaw: PI + 0.7,
                dist: 0.5,
                h: 1.0,
                p: V3::ZERO,
                q: Q4::IDENTITY,
                pp: V3::ZERO,
                pq: Q4::IDENTITY,
                hit: 0.0,
                hit_at: V3::ZERO,
                up: false,
                strain: 0.0,
                broken: 0.0,
                col: sh_col,
            },
            root,
            col,
            block: false,
            brushed: 0,
            leant: 0,
            fell: false,
            struck: false,
            jab: 0.0,
            jab_h: 0.0,
            jw: 0.0,
            stroke: None,
            answer: None,
            mach_struck: false,
            held: 0.0,
            stamp: 0,
            tilt: 0.0,
            soften: 0.0,
            torn: 0.0,
            dive: 0.0,
            dove: false,
            jumped: false,
            land: None,
            dash: None,
            ls: None,
            flew: false,
            climb: Default::default(),
        };
        let mut parts = Named::default();
        let g = crate::voxels::fighter_grids();
        for (k, grid) in g.parts() {
            let p = self.parts.make(grid.clone(), Owner::F, k);
            self.parts[p].fi = Some(i);
            parts.insert(k, p);
            self.parts.add(p);
        }
        let m = if arm == "sword" {
            self.cfg.sword_mass
        } else {
            arms::arm(arm).mass
        };
        let s = Sword {
            kind: arm,
            mass: m,
            inertia: m * 0.26,
            p: V3::ZERO,
            q: Q4::IDENTITY,
            pp: V3::ZERO,
            pq: Q4::IDENTITY,
            tp: None,
            td: None,
            rb: RigidBodyHandle::invalid(),
            col: ColliderHandle::invalid(),
        };
        self.crew.push(Crew {
            i,
            f: Fighter { parts, ..f },
            s,
            before: V3::ZERO,
        });
        self.bind(i);
        let tgt = self.sword_target();
        let w = self.who;
        let s = &mut self.crew[w].s;
        s.p = tgt.com;
        s.q = Q4::from_unit_vectors(Z, tgt.d);
        s.pp = s.p;
        s.pq = s.q;
        let (sp, sq, si) = (s.p, s.q, s.inertia);
        let rb = self.world.insert_body(
            RigidBodyBuilder::dynamic()
                .pose(Pose::from_parts(sp.r(), sq.r()))
                .gravity_scale(0.0)
                .can_sleep(false)
                .additional_mass_properties(MassProperties::new(
                    Vector::ZERO,
                    m as f32,
                    Vector::new(si as f32, si as f32, (si * 0.3) as f32),
                )),
        );
        let col = self.world.insert_collider(
            ColliderBuilder::capsule_y(0.75, 0.05)
                .rotation(Vector::new((PI / 2.0) as f32, 0.0, 0.0)) // turnX(PI / 2) as an axis-angle
                .density(0.0)
                .collision_groups(groups(GROUP::DEBRIS, 0)),
            Some(rb),
        );
        let s = &mut self.crew[w].s;
        s.rb = rb;
        s.col = col;
        self.move_shield(1.0);
        self.pose_fighter();
        let sh = &mut self.crew[w].f.sh;
        sh.pp = sh.p;
        sh.pq = sh.q;
    }

    /// Player input: where to walk, where the mouse points, block, hold, the part to keep in mind, and the exact point
    /// under the mouse (hip weapons).
    #[allow(clippy::too_many_arguments)]
    pub fn steer(&mut self, wish: V3, aim: V3, block: bool, holding: bool, mark: Option<PartId>, point: Option<V3>) {
        let f = self.f_mut();
        f.mark = mark;
        f.point = point;
        f.holding = holding;
        f.wish = wish;
        f.aim = aim;
        f.block = block && arms::arm(f.arm).skills.contains(&"block");
    }
    /// A skill asked for: attack | block | thrust | slam | bash | dodge | jump (JS `use`). E with mines sets them off at
    /// once, even from the ground; a weapon without that skill ignores the button.
    pub fn use_skill(&mut self, skill: &str) {
        let f = self.f();
        if f.arm == "mines" && skill == "bash" {
            return self.detonate();
        }
        // the whip lashes and grabs by itself (whips.rs): no swing of the body to wait for
        if f.arm == "whip" && (skill == "attack" || skill == "grab") {
            if f.up {
                self.whip_use(skill);
            }
            return;
        }
        let Some(&skill) = SKILLS.iter().find(|&&s| s == skill) else {
            return;
        };
        if f.up && arms::arm(f.arm).skills.contains(&skill) {
            self.f_mut().queued = Some(Queued { skill, t: 0.0 });
        }
    }

    /// Across or down? Look at the thing being attacked: how much of it would each stroke pass through, and which
    /// stroke cuts across it instead of along it. A tail lying on the ground, or an arm held out sideways: down. A leg,
    /// a body, anything standing: across.
    pub fn pick_stroke(&self) -> bool {
        let f = self.f();
        let way: &str = f.stroke.unwrap_or(self.cfg.stroke.as_str()); // each player can set their own
        if way != "auto" {
            return way == "down";
        }
        let mut p = f.mark.filter(|&m| self.parts.has(m));
        if p.is_none() {
            let mut best = 1.5;
            for (id, q) in self.parts.iter() {
                if q.owner != Owner::M && !q.z.is_some_and(|z| self.mobs.get(z).alive) {
                    continue;
                }
                let c = q.mid();
                let d = (c.x - f.aim.x).hypot(c.z - f.aim.z) + c.y * 0.05;
                if d < best {
                    best = d;
                    p = Some(id);
                }
            }
        }
        let Some(p) = p else { return false };
        let part = &self.parts[p];
        if let Some(z) = part.z {
            let z = self.mobs.get(z);
            return z.crawl || z.rag; // a robot on its feet: across. One on the ground: down
        }
        let g = &part.grid;
        let u = yaw_dir(f.aim_yaw);
        let side = yaw_dir(f.aim_yaw + PI / 2.0);
        let step = ((g.mat.len() as f64 / 500.0).cbrt().round() as usize).max(1);
        let (mut across, mut down, mut low, mut n) = (0.0, 0.0, 0.0, 0.0);
        for c in cubes(g, step) {
            let w = part.world(local(g, c));
            let d = (w - f.pos).set_y(0.0);
            let r = d.length();
            let l = d.dot(side).abs();
            n += 1.0;
            if w.y < 0.75 {
                low += 1.0;
            }
            if r > 2.9 || d.dot(u) < 0.0 {
                continue;
            }
            if w.y > 0.8 && w.y < 1.5 {
                across += 1.0;
            }
            if l < 0.35 && w.y < 2.4 {
                down += 1.0;
            }
        }
        if across == 0.0 && down == 0.0 {
            return low > n * 0.6; // out of reach for now: judge by how it lies
        }
        if part.limb.is_some() {
            let a = Z.apply_quaternion(part.q);
            across *= 1.0 - 0.8 * a.dot(side).abs();
            down *= 1.0 - 0.8 * a.y.abs();
        }
        down > across * 1.6 + 1.0
    }

    /// Where to aim when told to hit a part: the nearest bit of it, a little inside its skin. Out of reach up there:
    /// the body standing below it.
    pub fn spot_on(&self, p: PartId) -> V3 {
        let part = &self.parts[p];
        if let Some(z) = part.z {
            let z = self.mobs.get(z);
            return if z.rag { part.p } else { z.pos }.set_y(0.0);
        }
        let f = self.f();
        let m = &self.monster;
        let low = part.mid().y < 3.4;
        if !low || (p == m.body && m.down <= 0.0) {
            return m.pos.set_y(0.0);
        }
        let g = &part.grid;
        let step = ((g.mat.len() as f64 / 400.0).cbrt().round() as usize).max(1);
        let mut all = Vec::new();
        let mut near = 1e9f64;
        for c in cubes(g, step) {
            let w = part.world(local(g, c));
            if w.y > 2.2 {
                continue;
            }
            let r = (w.x - f.pos.x).hypot(w.z - f.pos.z);
            all.push((w, r));
            near = near.min(r);
        }
        let mut c = V3::ZERO;
        let mut n = 0.0;
        for (w, r) in all {
            if r < near + 0.45 {
                c += w;
                n += 1.0;
            }
        }
        (if n > 0.0 { c / n } else { part.mid() }).set_y(0.0)
    }

    /// Where the weapon wants to be: its middle and its direction. Hip weapons point the muzzle at whatever is being
    /// aimed at; the others are carried upright by the right side, tip leaning back, and a thrust brings the point out.
    /// The ablation laser, a cannon over the right forearm (ablate.rs). Aimed, the arm is held out straight from the
    /// shoulder along the line of fire, so the barrel looks down the arm; at rest the forearm is carried level and
    /// forward by the hip, the cannon pointing a little down and in.
    fn laser_target(&mut self, on: bool, aim: V3) -> Target {
        let a = arms::arm("gun");
        let torso = self.f().parts.get("torso").map(|id| (self.parts[id].p, self.parts[id].q));
        let f = self.f_mut();
        let (fwd, right) = (yaw_dir(f.facing), yaw_dir(f.facing - PI / 2.0));
        let d = if on { aim } else { fwd.add_scaled(UP, -0.22).add_scaled(right, -0.12).normalize() };
        f.gd = f.gd.lerp(d, 0.16).normalize();
        let gd = f.gd;
        let grip = match torso {
            Some((tp, tq)) if on => {
                let sh = tp + V3::new(-0.47, 0.56, 0.0).apply_quaternion(tq); // the right shoulder
                sh.add_scaled(gd, 0.84).add_scaled(UP, -0.06)
            }
            _ => f
                .pos
                .add_scaled(right, 0.36)
                .add_scaled(fwd, 0.22)
                .set_y(1.02 + f.air - f.low * 0.7),
        };
        Target { grip, d: gd, com: grip.add_scaled(gd, a.grip) }
    }

    pub fn sword_target(&mut self) -> Target {
        let a = arms::arm(self.f().arm);
        if self.f().climb.now.is_some() {
            return self.back_mount(a.grip); // both hands climb
        }
        if self.f().arm == "whip" {
            return self.whip_target(); // wound up over the shoulder and thrown (whips.rs)
        }
        if a.hip && !self.blocking() {
            // held at the hip, muzzle on whatever is being aimed at
            let f = self.f();
            let on = f.hot > 0.0 || ["fire", "charge", "beam"].contains(&f.mode);
            let mut grip = f.pos.add_scaled(yaw_dir(f.facing - 0.8), 0.4);
            grip.y = 1.12 + f.air - f.low * 0.7;
            let mut d = if on {
                if f.arm == "mines" {
                    (self.mine_aim() - grip).set_y(0.0).normalize().set_y(0.3).normalize()
                } else {
                    (self.gun_aim() - grip.set_y(grip.y + 0.05)).normalize()
                }
            } else {
                yaw_dir_y(f.facing + 0.95, 0.55).normalize()
            };
            let off = wrap(yaw_of(d) - f.facing);
            if on && off.abs() > 0.8 {
                d = yaw_dir(f.facing + clamp(off, -0.8, 0.8))
                    .scale(d.x.hypot(d.z))
                    .set_y(d.y);
            }
            d.y = clamp(d.y, -0.75, 0.75);
            if self.f().arm == "gun" {
                return self.laser_target(on, d);
            }
            let f = self.f_mut();
            f.gd = f.gd.lerp(d, if f.mode == "beam" { 0.035 } else { 0.13 }).normalize();
            let gd = f.gd;
            let t = Target {
                grip,
                d: gd,
                com: grip.add_scaled(gd, a.grip),
            };
            return self.sized_target(self.who, t, -1.0);
        }
        let torso = self
            .f()
            .parts
            .get("torso")
            .map(|id| (self.parts[id].p, self.parts[id].q));
        // a body of another size (crate::graft): everything here is worked out at full size, and sized_target shrinks
        // it about the feet; so its torso is taken as it would stand at full size
        let bk = self.sizes(self.who).body;
        let torso = if bk == 1.0 {
            torso
        } else {
            let f = self.f();
            let foot = V3::new(f.pos.x, f.air, f.pos.z);
            torso.map(|(tp, tq)| (foot + (tp - foot).scale(1.0 / bk), tq))
        };
        let f = self.f_mut();
        let th = clamp(wrap(f.phi - f.facing) * 0.6 - 0.12, -1.25, 1.1);
        let mut grip = f.pos.add_scaled(
            yaw_dir(f.facing + th + (-1.45 - th) * f.tucked),
            (if a.hands > 1 { 0.6 } else { 0.72 }) - f.tucked * 0.14,
        );
        let pitch = f.pitch + ((if (f.phi - f.facing).cos() > 0.0 { 1.85 } else { 1.3 }) - f.pitch) * f.tucked;
        grip.y = f.h + f.air; // carried upright by the right side, tip leaning back
        let mut d = yaw_dir(f.phi).scale(pitch.cos());
        d.y = pitch.sin();
        // through a cut the arm reaches out to its full length, at the same height, so the blade goes round wide;
        // close in, or winding up, the elbow stays bent
        let cutting = ["swing", "chop"].contains(&f.mode) || (f.mode == "recover" && f.struck && f.t < SETTLE);
        // a light cut with sword and shield (cross) is made on a straight arm, close in too
        let light = crossing(f);
        let want = if (cutting || (light && f.mode == "windup")) && a.hands == 1 {
            if light {
                clamp((f.room - cross::ROOM_MIN) / (cross::ROOM_FULL - cross::ROOM_MIN), 0.0, 1.0)
            } else {
                clamp((f.room - 0.75) / 0.6, 0.0, 1.0)
            }
        } else {
            0.0
        };
        f.stretch += (want - f.stretch) * if light { 0.35 } else { 0.2 };
        let reach = if light { cross::REACH } else { ARM };
        // out along the line from the right shoulder until the arm is `reach` long, by k
        let push = |grip: V3, k: f64, lift: f64| -> V3 {
            let Some((tp, tq)) = torso else { return grip };
            if k <= 0.001 {
                return grip;
            }
            let sh = tp + V3::new(-0.47, 0.56 + lift, 0.0).apply_quaternion(tq); // the right shoulder
            let dy = clamp(grip.y - sh.y, -0.9 * reach, 0.9 * reach);
            let out = (grip - sh).set_y(0.0);
            let far = (reach * reach - dy * dy).sqrt();
            if out.length() < far {
                let full = sh.add_scaled(out.normalize(), far).set_y(grip.y);
                grip.lerp(full, k)
            } else {
                grip
            }
        };
        if !light {
            grip = push(grip, f.stretch, 0.0);
        }
        // winding up, the arm goes up and out with the elbow open and the shoulder lifted, so the cut starts wide
        // and high: from the right, out by the right side, the blade cocked back behind; overhead, up over the right
        // shoulder. Gone again early in the swing, into the reach above
        let cross = crossing(f);
        let wind = f.mode == "windup" && a.hands == 1 && (f.over || f.rest < 0.0 || cross);
        f.cock += ((if wind { 1.0 } else { 0.0 }) - f.cock) * if wind { 0.22 } else { 0.18 };
        if let Some((tp, tq)) = torso
            && f.cock > 0.001
        {
            let sh = tp + V3::new(-0.47, 0.56 + LIFT * f.cock, 0.0).apply_quaternion(tq);
            let (yaw, up) = if f.over {
                (f.facing - 0.45, 0.72)
            } else if cross {
                (f.facing + f.rest * 0.85, cross::HIGH_UP) // up high at the front corner, either side: the shield is in the way of a draw round behind
            } else {
                (f.facing - PI / 2.0 - 0.25, 0.42)
            };
            let high = sh
                .add_scaled(yaw_dir(yaw), (RAISED * RAISED - up * up).sqrt())
                .set_y(sh.y + up);
            grip = grip.lerp(high, f.cock);
        }
        if light {
            // a light cut: whatever the blend between the raised arm and the cut, the arm stays straight, and the
            // wrist nearly so: the blade carries on the line of the forearm
            grip = push(grip, f.stretch, LIFT * f.cock);
            if let Some((tp, tq)) = torso {
                let sh = tp + V3::new(-0.47, 0.56 + LIFT * f.cock, 0.0).apply_quaternion(tq);
                let along = grip - sh;
                if along.length() > 0.3 {
                    d = d.lerp(along.normalize(), cross::WRIST * f.stretch).normalize();
                }
            }
        }
        let jab = match f.mode {
            "draw" => -1.0,
            "thrust" => 1.0,
            _ => 0.0,
        };
        f.jab += (jab - f.jab) * if jab > 0.0 { 0.4 } else { 0.25 };
        f.jw += ((if jab != 0.0 { 1.0 } else { 0.0 }) - f.jw) * 0.3; // a thrust: back by the right hip, then out at arm's length, point first
        if f.jw > 0.01 {
            let u = yaw_dir(f.aim_yaw);
            let mut g = f
                .pos
                .add_scaled(u, 0.5 + THRUST_REACH * f.jab) // the point goes out at the arm's full length
                .add_scaled(yaw_dir(f.aim_yaw - PI / 2.0), 0.3 - THRUST_IN * f.jab.max(0.0));
            let h = if f.jab_h != 0.0 { f.jab_h } else { 1.2 };
            g.y = clamp(h, 0.85, 1.45) + f.air - f.low * 0.3;
            grip = grip.lerp(g, f.jw);
            d = d
                .lerp(
                    u.set_y(clamp((h - clamp(h, 0.85, 1.45)) / 1.8, -0.45, 0.35))
                        .normalize(),
                    f.jw,
                )
                .normalize();
        }
        let c = f.carry * (1.0 - f.jw);
        if c > 0.001 {
            // running free: carried in front, ready, bobbing a little with the stride. A sword out ahead of the
            // body, blade up and forward; a two-handed weapon across the chest, its head up by the left shoulder
            let (fwd, right, sw) = (yaw_dir(f.facing), yaw_dir(f.facing - PI / 2.0), swing(f) * (1.0 - f.jw));
            let two = a.hands > 1;
            let run = f
                .pos
                .add_scaled(right, if two { 0.16 } else { 0.24 })
                .add_scaled(fwd, 0.42 + 0.05 * sw)
                .set_y(if two { 0.95 } else { 1.08 } + f.air + 0.04 * sw.max(0.0));
            grip = grip.lerp(run, c);
            let carry = if two {
                UP.scale(0.65).add_scaled(fwd, 0.5).add_scaled(right, -0.5)
            } else {
                UP.scale(0.7).add_scaled(fwd, 0.68).add_scaled(right, -0.12)
            };
            d = d.lerp(carry.normalize(), c).normalize();
        }
        let t = Target {
            grip,
            d,
            com: grip.add_scaled(d, a.grip),
        };
        self.sized_target(self.who, t, -1.0) // a body of another size holds it lower and nearer, or reaches further
    }

    /// Looking ahead. Any limb: where will it cross a spot I can reach, and when?
    pub fn foresee(&mut self) -> Option<Threat> {
        let mut best = self.mob_threat().map(|m| Threat {
            t: m.t,
            yaw: m.yaw,
            h: m.h,
            seg: m.rb,
            limb: None,
            name: m.name,
            sg: m.sg,
        });
        if !self.monster.alive {
            return best;
        }
        let fpos = self.f().pos;
        let fair = self.f().air;
        let mpos = self.monster.pos;
        let dd = (fpos - mpos).set_y(0.0);
        let dist = dd.length();
        let a_f = yaw_of(dd);
        let spot = |sg: f64, r: f64| {
            fpos.add_scaled(yaw_dir(a_f + PI), r * 1.05f64.cos())
                .add_scaled(yaw_dir(a_f + PI / 2.0), -sg * r * 1.05f64.sin())
        };
        struct Info {
            s: PartId,
            c: V3,
            r: f64,
            a: f64,
            w: f64,
        }
        for li in 0..self.monster.limbs.len() {
            let info: Vec<Info> = self.monster.limbs[li]
                .all
                .iter()
                .filter(|&&s| self.parts[s].attached)
                .map(|&s| {
                    let p = &self.parts[s];
                    let c = p.p.add_scaled(Z.apply_quaternion(p.q), p.len * 0.5);
                    let v = V3::from(self.world.bodies[p.rb.expect("attached segment body")].linvel());
                    let r = (c - mpos).set_y(0.0);
                    Info {
                        s,
                        c,
                        r: r.length(),
                        a: yaw_of(r),
                        w: (r.z * v.x - r.x * v.z) / r.length_sq().max(0.3),
                    }
                })
                .collect();
            if info.is_empty() {
                continue;
            }
            let w = info.iter().map(|i| i.w).sum::<f64>() / info.len() as f64;
            {
                let l = &mut self.monster.limbs[li];
                l.al = l.al * 0.85 + clamp((w - l.lw) / DT, -60.0, 60.0) * 0.15;
                l.lw = w;
            }
            let l = &self.monster.limbs[li];
            let act = self.monster.act.as_ref().filter(|a| a.limb == li);
            let last = info.last().expect("a segment");
            let sg = match act {
                Some(a) => a.dir,
                None => sign_or(w, 1.0),
            };
            let mut t: Option<Threat> = None;
            if let Some(a) = act
                && a.eta > -0.12
                && dist < 6.2
            {
                // read the wind-up, the way a fighter reads shoulders
                let near = (last.c - fpos).set_y(0.0);
                t = Some(Threat {
                    t: a.eta.max(0.0),
                    yaw: if near.length() < 2.2 && a.phase == "go" {
                        yaw_of(near)
                    } else {
                        yaw_of(spot(sg, 1.2) - fpos)
                    },
                    h: if a.kind == "swat" { fair + 1.2 } else { 1.35 },
                    seg: self.parts[last.s].rb.expect("segment body"),
                    limb: None,
                    name: "",
                    sg: 0.0,
                });
            } else if let Some(a) = act
                && a.phase == "go"
                && l.kind != "arm"
                && w.abs() > 1.2
                && last.r + 1.0 + (if l.kind == "wing" { 0.9 } else { 0.0 }) > dist - 0.45
            {
                // time the sweep
                let p = spot(sg, REACH);
                let q = p - mpos;
                let a_q = yaw_of(q);
                let r_q = q.x.hypot(q.z);
                let near =
                    info.iter().skip(1).fold(
                        &info[0],
                        |x, i| if (i.r - r_q).abs() < (x.r - r_q).abs() { i } else { x },
                    );
                let mut gap = wrap((a_q - near.a) * sg);
                if gap < -0.75 {
                    gap += 2.0 * PI;
                }
                if gap <= 0.0 {
                    t = Some(Threat {
                        t: 0.0,
                        yaw: yaw_of(near.c - fpos),
                        h: near.c.y,
                        seg: self.parts[near.s].rb.expect("segment body"),
                        limb: None,
                        name: "",
                        sg: 0.0,
                    });
                } else {
                    let al = clamp(l.al * sg, -15.0, 15.0);
                    let (mut tt, mut g, mut sp) = (0.0, 0.0, near.w.abs());
                    while g < gap && tt < 0.75 {
                        tt += 0.01;
                        if tt < 0.2 {
                            sp = (sp + al * 0.01).max(0.5);
                        }
                        g += sp * 0.01;
                    }
                    if tt < 0.75 {
                        t = Some(Threat {
                            t: tt,
                            yaw: yaw_of(p - fpos),
                            h: near.c.y,
                            seg: self.parts[near.s].rb.expect("segment body"),
                            limb: None,
                            name: "",
                            sg: 0.0,
                        });
                    }
                }
            }
            if t.is_none() {
                for i in &info {
                    let x = self.crossing(i.s, i.c, i.r, i.a, i.w);
                    if let Some(x) = x
                        && t.is_none_or(|t| x.t < t.t)
                    {
                        t = Some(x);
                    }
                }
            }
            if let Some(mut t) = t
                && best.is_none_or(|b| t.t < b.t)
            {
                t.limb = Some(li);
                t.name = l.name;
                t.sg = sg;
                best = Some(t);
            }
        }
        for (id, p) in self.parts.iter() {
            if !p.attached
                && let Some(rb) = p.rb
                && p.owner != Owner::F
                && p.z.is_none()
                && p.mass > 3.0
            {
                let c = V3::from(self.world.bodies[rb].center_of_mass());
                if let Some(x) = self.crossing(id, c, 0.0, 0.0, 0.0)
                    && best.is_none_or(|b| x.t < b.t)
                {
                    best = Some(Threat {
                        name: "debris",
                        sg: 1.0,
                        ..x
                    });
                }
            }
        }
        best
    }
    /// Will this piece reach me soon, the way it is moving now? Limbs swing around the monster (r, a, w: how far out,
    /// at what angle and how fast it turns), loose pieces (r = 0) fly straight.
    pub fn crossing(&self, s: PartId, c: V3, r: f64, a: f64, w: f64) -> Option<Threat> {
        let f = self.f();
        let m = &self.monster;
        let part = &self.parts[s];
        let rb = part.rb?;
        let v = V3::from(self.world.bodies[rb].linvel());
        let fv = V3::from(self.world.bodies[f.root].linvel());
        if v.length() < if f.lift > 0.2 { 1.6 } else { 2.8 } {
            return None;
        }
        let round = r != 0.0;
        let u = if round { yaw_dir(a) } else { V3::ZERO };
        let vr = if round { v.set_y(0.0).dot(u) } else { 0.0 };
        let (h0, h1) = (part.b.half[0], part.b.half[1]);
        let mut t = 0.0;
        while t <= 0.4 {
            let q = if round {
                (yaw_dir(a + w * t).scale(r + vr * t) + m.pos).set_y(c.y + v.y * t)
            } else {
                c.add_scaled(v, t).set_y(c.y + v.y * t - 4.9 * t * t)
            };
            let y = f.air + fv.y * t;
            let dx = q.x - f.pos.x - fv.x * t;
            let dz = q.z - f.pos.z - fv.z * t;
            if dx.hypot(dz) < 0.45 + h0 && q.y > y + 0.3 - h1 * 0.5 && q.y < y + 2.0 + h1 * 0.5 {
                return Some(Threat {
                    t,
                    yaw: dx.atan2(dz),
                    h: q.y,
                    seg: rb,
                    limb: None,
                    name: "",
                    sg: 0.0,
                });
            }
            t += 0.04;
        }
        None
    }

    /// One step of the bound fighter, before the physics.
    pub fn step_fighter(&mut self) {
        let w = self.who;
        let (reaction, footing, force) = (self.cfg.reaction, self.cfg.footing, self.cfg.force);
        {
            let f = &mut self.crew[w].f;
            f.t += DT;
            f.contact -= DT;
            f.hot -= DT;
            f.rolled -= DT;
            f.sh.hit -= DT;
            f.sh.broken -= DT;
            f.sh.strain *= (-DT / 0.3).exp();
            f.after -= DT;
            f.tuck -= DT;
            f.eager -= DT;
        }
        let striking = self.striking();
        let f = &mut self.crew[w].f;
        f.tucked += ((if f.tuck > 0.0 && !striking && f.mode != "windup" {
            1.0
        } else {
            0.0
        }) - f.tucked)
            * 0.12;
        let free_run = f.mode == "guard"
            && !f.block
            && f.threat.is_none()
            && f.hot <= 0.0
            && !f.sh.up
            && f.lift < 0.06
            && f.gait.going
            && f.climb.now.is_none();
        let carry = if free_run {
            clamp((f.gait.v - 1.5) / 3.5, 0.0, 1.0)
        } else {
            0.0
        };
        f.carry += (carry - f.carry) * 0.1;
        f.give = 1.0 + (f.give - 1.0) * (-DT / 0.3).exp();
        f.shock *= (-DT / 0.22).exp();
        if !f.up {
            f.coming = None;
            let sc = f.sh.col;
            self.world.colliders[sc].set_collision_groups(groups(0, 0));
            return self.step_fallen();
        }
        let root = f.root;
        let (rp, v) = {
            let b = &self.world.bodies[root];
            (V3::from(b.translation()), V3::from(b.linvel()))
        };
        let gy = if self.deep {
            Some(self.ground_at(rp.x, rp.z, rp.y - 0.6))
        } else {
            None
        };
        let f = &mut self.crew[w].f;
        f.pos = V3::new(rp.x, 0.0, rp.z);
        if let Some(gy) = gy {
            f.gy = gy;
            f.gait.floor = gy;
            f.air = rp.y - STAND;
        } else {
            f.air = (rp.y - STAND).max(0.0);
        }
        f.lift = f.air - f.gy;
        if f.jumped && f.lift <= 0.06 && v.y <= 0.5 {
            f.jumped = false;
            let p = f.pos;
            self.emit("land", ev!["p" => p, "hard" => v.y < -9.0]);
        }
        if self.step_climb(v) {
            return; // on a ladder or pulling up onto a ledge: nothing else this step
        }
        // a flyer up on its vanes is not jumping: it fights and turns in the air as on the ground (crate::graft)
        let (can_fly, flying) = (self.sizes(w).lift > 0.0, self.flying(w));
        let f = &self.crew[w].f;
        let airborne = f.lift > 0.06 && !flying;
        let walking = f.wish.set_y(0.0).length_sq() > 0.01;
        let free = ["guard", "windup", "recover"].contains(&f.mode);

        // --- judgement: notice first, decide second
        let t0 = self.foresee();
        let f = &mut self.crew[w].f;
        f.coming = t0;
        f.seen = if t0.is_some() {
            f.seen + DT
        } else {
            (f.seen - DT * 4.0).max(0.0)
        };
        let tt = t0.filter(|_| f.seen >= reaction && f.mode != "dodge");
        f.threat = tt;
        if let Some(t) = tt {
            f.calm = 0.0;
            if f.plan.is_none() {
                // Time to meet it with the blade? Otherwise get the shield to that side.
                let plan = if arms::arm(f.arm).hip {
                    "watch"
                } else if !f.block && free && !airborne && f.grip >= 1.0 && f.eager > 0.0 && t.t > 0.45 {
                    "chop"
                } else {
                    "shield"
                };
                f.plan = Some(plan);
                let side = if wrap(t.yaw - f.facing) > 0.0 { "left" } else { "right" };
                let head = f.parts.get("head").expect("fighter head");
                self.log
                    .plan
                    .push(format!("{plan} {}{}", t.name, if airborne { " in air" } else { "" }));
                let hp = self.parts[head].p;
                self.emit(
                    "notice",
                    ev!["what" => t.name, "plan" => plan, "side" => side, "air" => airborne, "p" => hp],
                );
            }
        } else {
            f.calm += DT;
            if f.calm > 0.18 {
                f.plan = None;
            }
        }

        // --- intent
        let f = &mut self.crew[w].f;
        // a flyer's Space takes off instead of jumping, and its C drops instead of dodging while it is up
        if f.queued.is_some_and(|q| (can_fly && q.skill == "jump") || (flying && q.skill == "dodge")) {
            f.queued = None;
        }
        let f = &self.crew[w].f;
        if free && !airborne && f.rise >= 1.0 && f.queued.is_some_and(|q| q.skill == "jump") {
            self.try_mantle(); // against a ledge in reach, jump pulls up onto it instead (crate::climb)
        }
        let f = &mut self.crew[w].f;
        let aim_d = (f.aim - f.pos).set_y(0.0);
        if ["guard", "recover", "windup", "brace", "charge", "fire", "beam", "draw"].contains(&f.mode)
            && aim_d.length() > 0.2
        {
            f.aim_yaw = yaw_of(aim_d);
        }
        if let Some(mut q) = f.queued {
            q.t += DT;
            f.queued = Some(q);
            let ok = !airborne && f.rise >= 1.0;
            let moving = ["raise", "charge", "fire", "beam"].contains(&f.mode);
            if q.skill == "jump" && airborne && f.jumped && !f.dove {
                self.world.bodies[root].set_linvel(V3::new(v.x, v.y.min(-DIVE), v.z).r(), true); // a booster back down: weak gravity cannot strand you
                let f = &mut self.crew[w].f;
                f.queued = None;
                f.dove = true;
                let p = f.pos;
                self.emit("dive", ev!["p" => p]);
            } else if ok && q.skill == "jump" && (free || moving) {
                self.world.bodies[root].set_linvel(V3::new(v.x, JUMP, v.z).r(), true);
                let f = &mut self.crew[w].f;
                f.queued = None;
                f.jumped = true;
                f.dove = false;
                let p = f.pos;
                self.emit("jump", ev!["p" => p]);
            } else if ok
                && q.skill == "dodge"
                && f.rolled <= 0.0
                && (free || moving || (f.mode == "swing" && f.t > 0.15))
            {
                f.dash = Some(if walking {
                    f.wish.normalize()
                } else {
                    yaw_dir(f.aim_yaw + PI)
                });
                start(f, "dodge");
                f.rolled = 0.65;
                f.plan = None;
                let p = f.pos;
                self.emit("dodge", ev!["p" => p]);
            } else if ok
                && f.grip >= 1.0
                && (f.mode == "guard" || (f.mode == "recover" && f.t > if f.struck { SETTLE } else { 0.05 }))
            {
                if q.skill == "attack" {
                    f.eager = 1.0;
                    let over = self.pick_stroke();
                    self.crew[w].f.over = over;
                }
                let f = &mut self.crew[w].f;
                let hip = arms::arm(f.arm).hip;
                match q.skill {
                    "attack" => start(
                        f,
                        if hip {
                            "fire"
                        } else if f.block && f.arm == "sword" {
                            "brace"
                        } else {
                            "windup"
                        },
                    ),
                    "slam" => {
                        start(f, "crouch");
                        f.land = Some(f.aim);
                    }
                    "thrust" => {
                        f.spent = false;
                        start(f, "draw");
                    }
                    "bash" => {
                        f.spent = false;
                        start(f, if f.arm == "sword" { "brace" } else { "charge" });
                    }
                    _ => {}
                }
            }
            if q.t > 0.45 {
                self.crew[w].f.queued = None;
            }
        }
        if self.crew[w].f.climb.now.is_some() {
            self.move_shield(DT);
            self.hold_sword();
            return; // the jump began a mantle
        }

        // --- feet: on the ground they can push, but only so hard. In the air there is nothing to push on.
        let legs = self.legs_k(w); // a nano-matter leg drags (crate::graft)
        let f = &self.crew[w].f;
        let pace = match f.mode {
            "guard" => 1.0,
            "recover" => 0.9,
            "windup" => 0.75,
            "swing" => 0.6,
            "raise" => 0.5,
            "chop" => 0.3,
            "brace" => 0.4,
            "charge" => 0.45,
            "fire" => 0.75,
            "beam" => 0.18,
            "draw" => 0.25,
            _ => 0.0,
        };
        let mut want = f
            .wish
            .set_y(0.0)
            .scale((RUN * legs * pace * if f.plan == Some("shield") || f.block { 0.65 } else { 1.0 }) / (1.0 + 0.55 * f.held));
        let room = if f.mode == "windup" || f.mode == "swing" {
            self.room_ahead()
        } else {
            9.0
        };
        if ["windup", "swing", "guard"].contains(&self.crew[w].f.mode) {
            self.crew[w].f.room = room;
        }
        let f = &self.crew[w].f;
        let tight = room < if f.over { 0.55 } else { ROOM };
        if !walking && ((f.mode == "windup" && f.t > 0.1) || (f.mode == "swing" && f.t < 0.2)) {
            let to = (f.aim - f.pos).set_y(0.0).length() - 0.35;
            let on_limb = f.over && f.mark.is_some_and(|m| self.parts[m].limb.is_some());
            let gap = (if on_limb { to } else { room.min(to) }) - if f.arm == "mallet" { 1.7 } else { 1.45 };
            if gap > 0.1 && gap < 2.6 {
                want = want.add_scaled(yaw_dir(f.aim_yaw), (gap * 9.0).min(6.5));
            } else if gap < -0.15 && f.arm == "mallet" {
                want = want.add_scaled(yaw_dir(f.aim_yaw), (gap * 9.0).max(-5.0));
            }
        } // step into the blow, or back to where the head will land
        if tight {
            let u = yaw_dir(f.aim_yaw);
            let k = want.dot(u);
            want = want.add_scaled(u, -k.max(0.0) - ((ROOM - room) * 14.0).min(7.0));
        } // too close to swing: the attack itself opens the distance, whatever the keys say
        let flown = self.fly_step(w, want, v); // a flyer in the air flies instead (crate::graft)
        let f = &self.crew[w].f;
        if flown {
        } else if f.mode == "dodge" {
            let f = &mut self.crew[w].f;
            f.course = f.dash.unwrap_or(V3::ZERO).scale(12.6 * (1.0 - f.t * 1.1));
            let j = limit((f.course - v).set_y(0.0).scale(30.0), 230.0).scale(FIGHTER_KG * DT);
            self.world.bodies[root].apply_impulse(j.r(), true);
        } else if !airborne && f.mode != "bash" && f.mode != "thrust" {
            let brace = if self.blocking() {
                2.0
            } else if f.plan == Some("shield") {
                1.35
            } else if tt.is_some() {
                1.25
            } else if f.mode == "beam" {
                2.0
            } else {
                1.0
            };
            let most = ((if tight {
                95.0
            } else if walking || f.mode == "windup" || f.mode == "swing" {
                48.0
            } else {
                30.0
            }) * footing
                * brace
                * if f.shock.length() > 1.4 { 0.4 } else { 1.0 })
                / f.give.powi(2);
            let j = limit((want - v).set_y(0.0).scale(16.0), most).scale(FIGHTER_KG * DT);
            self.world.bodies[root].apply_impulse(j.r(), true);
        } else if airborne && f.jumped {
            let j = limit((want - v).set_y(0.0).scale(4.0), AIR).scale(FIGHTER_KG * DT);
            self.world.bodies[root].apply_impulse(j.r(), true); // steering a jump
        } else if airborne && f.mode == "guard" && v.y.abs() < 0.4 {
            let j = (f.pos - self.monster.pos).set_y(0.0).set_length(30.0 * FIGHTER_KG * DT);
            self.world.bodies[root].apply_impulse(j.r(), true); // slide off the monster
        }

        // --- facing and gaze: look where you run, until there is something to fight
        let com = tt.and_then(|t| self.world.bodies.get(t.seg).map(|b| V3::from(b.center_of_mass())));
        let tk = self.turn_k(w); // an oversized part turns the body slower (crate::graft)
        let f = &mut self.crew[w].f;
        let mut fy = f.aim_yaw;
        let mut look_at = f.aim.set_y(f.gy + 1.2);
        let busy = ["charge", "fire", "beam"].contains(&f.mode);
        if busy {
            if let Some(p) = f.point {
                look_at = p;
            }
        } else if let Some(t) = tt {
            if let Some(c) = com {
                look_at = c;
            }
            fy = if f.block {
                f.aim_yaw
            } else {
                f.facing + clamp(wrap(t.yaw - f.facing), -0.8, 0.8)
            };
        } else if walking && f.hot <= 0.0 && free && !f.block {
            fy = yaw_of(f.wish);
            look_at = f
                .pos
                .add_scaled(f.wish.normalize(), 3.0 + 3.0 * f.carry)
                .set_y(f.gy + 1.4 + 0.3 * f.carry);
        } else if f.mode == "dodge" {
            fy = yaw_of(f.dash.unwrap_or(V3::ZERO));
        }
        f.look = f.look.lerp(look_at, if tt.is_some() { 0.22 } else { 0.08 });
        f.face_v += (clamp(wrap(fy - f.facing) * 16.0 * tk, -13.0 * tk, 13.0 * tk) - f.face_v) * 0.16;
        f.facing += f.face_v * DT;
        let kg = FIGHTER_KG
            * match f.mode {
                "leap" => 1.0 + 2.3 * force,
                "bash" => (0.6 + 0.6 * force) * (1.0 + 2.2 * f.load),
                "thrust" => 1.0 + 1.2 * force,
                _ => 1.0,
            };
        if kg != f.kg {
            f.kg = kg;
            let c = f.col;
            self.world.colliders[c].set_mass(kg as f32);
        } // in a leap slam the whole machine is thrusting
        let f = &self.crew[w].f;
        if f.mode == "leap" {
            let j = limit((f.course - v).set_y(0.0).scale(14.0), 34.0 * force).scale(kg * DT);
            self.world.bodies[root].apply_impulse(j.r(), true); // hold course, as far as that thrust allows
        }
        self.step_moves(airborne, v);
        self.move_shield(DT);
        self.hold_sword();
    }

    /// The moves, one mode at a time: what the sword arm does in each, and when one move gives way to the next.
    pub fn step_moves(&mut self, airborne: bool, v: V3) {
        let w = self.who;
        let force = self.cfg.force;
        let heft = self.crew[w].s.mass;
        let top = 16.5 * (7.0 / heft).sqrt();
        let acc = (150.0 * 7.0) / heft;
        let a = arms::arm(self.crew[w].f.arm);
        let tt = self.crew[w].f.threat;
        let chop = tt.is_some() && self.crew[w].f.plan == Some("chop");
        let sq = self.crew[w].s.q;
        let root = self.crew[w].f.root;
        let f = &mut self.crew[w].f;
        if ["guard", "windup", "swing", "recover"].contains(&f.mode) {
            let bd = Z.apply_quaternion(sq);
            let real = yaw_of(bd);
            if bd.y.abs() < 0.85 && f.pitch.cos() > 0.3 && !f.over {
                let lead = if f.contact > 0.0 { 0.45 } else { 0.9 };
                let ahead = wrap(f.phi - real);
                f.phi += clamp(ahead, -lead, lead) - ahead;
            }
        } // wrists only lead the real blade so far
        if f.block && f.mode == "windup" && f.arm == "sword" {
            go(f, "guard");
        }
        if chop && ["guard", "windup", "recover"].contains(&f.mode) {
            go(f, "raise");
            f.load = 0.0;
            f.spent = false;
        } else if f.mode == "raise" && !chop {
            go(f, "guard"); // the order was "attack the monster", and right now this limb is the part that matters
        }
        match f.mode {
            "guard" => {
                f.load = 0.0;
                if a.hands > 1 && self.blocking() {
                    let f = &mut self.crew[w].f;
                    let phi = f.aim_yaw + 1.3;
                    ease_arm(f, phi, 0.7, 1.12, 15.0);
                    return;
                }
                let blocking = self.blocking();
                let room = self.room_ahead();
                let f = &mut self.crew[w].f;
                if room < 1.2 {
                    f.tuck = 0.3;
                }
                if blocking {
                    // the shield out in front: the blade up by the right side, clear of it
                    let phi = f.facing - 0.8;
                    ease_arm(f, phi, 1.3, 1.2, 12.0);
                } else {
                    let phi = f.facing + f.rest * 0.65;
                    ease_arm(f, phi, if room < 1.9 { 1.35 } else { 0.85 }, 1.2, 8.0);
                }
            }
            "recover" => {
                if f.struck && f.t < SETTLE {
                    f.w *= (-DT / 0.03).exp();
                    if f.flat {
                        f.phi += f.w * DT;
                    } else {
                        f.pitch = (f.pitch + f.w * DT).max(-0.5);
                    }
                    return;
                } // hold the finish, let the weight land
                let phi = f.facing + f.rest * 0.9;
                ease_arm(f, phi, 0.5, 1.25, 8.0);
                if f.t > if f.struck { 0.32 } else { 0.2 } {
                    go(f, "guard");
                }
            }
            "dodge" => {
                let phi = f.facing - 1.9;
                ease_arm(f, phi, 0.3, 1.0, 12.0);
                f.beam = None;
                if f.t > 0.38 {
                    f.rest = -1.0;
                    f.struck = false;
                    go(f, "recover");
                }
            }
            "raise" => {
                let Some(t) = tt else { return };
                ease_arm(f, t.yaw, 1.95, 1.6, 12.0);
                f.phi += wrap(t.yaw - f.phi) * 4.0 * DT;
                let g = (f.pitch - 0.15).abs();
                let ramp = (top * top) / (2.0 * acc);
                let time = (if g < ramp {
                    ((2.0 * g) / acc).sqrt()
                } else {
                    top / acc + (g - ramp) / top
                }) + 0.03;
                if t.t <= time {
                    let dir = if f.pitch > 0.5 { -1.0 } else { 1.0 };
                    go(f, "chop");
                    f.dir = dir;
                    f.aim_h = t.h;
                    self.emit("swing", ev![]);
                }
            }
            "chop" => {
                // a flat cut would only split a sweeping limb lengthwise, so come down across it
                f.w = approach(f.w, f.dir * top, acc * DT);
                f.pitch += f.w * DT;
                if let Some(t) = tt
                    && f.contact <= 0.0
                {
                    f.phi += clamp(wrap(t.yaw - f.phi), -0.1, 0.1) * 10.0 * DT;
                }
                f.h += (clamp(f.aim_h + if f.dir < 0.0 { -0.1 } else { -0.5 }, 0.6, 1.5) - f.h) * 9.0 * DT;
                if f.pitch < -0.55 || f.pitch > 1.9 || f.t > 0.7 {
                    rest(f);
                }
            }
            "windup" => {
                let quick = if crossing(f) { cross::QUICK } else { 1.0 };
                let draw = DRAW * a.draw * quick;
                let soon = f.t < draw;
                f.spent = false;
                let k = if soon { 21.0 } else { 9.0 };
                // the hammer is never held still at the top: it keeps creeping further back, slower and slower,
                // until the blow sets off, so it slows, turns and comes round in one motion
                let u = clamp(f.t / (draw + GATHER * a.gather), 0.0, 1.0);
                if crossing(f) {
                    // sword and shield: up and back to one side only, high, to cut down across the front
                    let phi = f.aim_yaw + f.rest * cross::DRAW;
                    ease_arm(f, phi, cross::HIGH_PITCH, cross::HIGH_H, k * 1.2);
                } else if f.over && f.arm == "mallet" {
                    // the hammer goes right back over the shoulder, high, its head hanging behind
                    let phi = f.aim_yaw;
                    ease_arm(f, phi, 2.45 + 0.45 * u, 1.95, 14.0);
                } else if f.over {
                    let phi = f.aim_yaw;
                    ease_arm(f, phi, if soon { 2.2 } else { 2.35 }, 1.8, k);
                } else if f.arm == "mallet" {
                    // the hammer is drawn right round behind, for a long heavy arc
                    // round the body's own side, measured from the body, so it never swings through the front
                    // while the body turns to the aim
                    let side = f.rest * (2.0 + 0.6 * u) + clamp(wrap(f.aim_yaw - f.facing), -0.5, 0.5);
                    draw_back(f, side, 0.45, 1.5, 14.0);
                } else {
                    let phi = f.aim_yaw + f.rest * if soon { 2.0 } else { 2.12 };
                    ease_arm(f, phi, 0.5, 1.55, k);
                }
                if f.t > draw + GATHER * a.gather * quick {
                    launch(f);
                }
            }
            "charge" => {
                // hold it and it builds; let go and it goes
                if f.arm == "mallet" {
                    f.over = self.cfg.stroke != "across";
                    if f.over {
                        let (phi, pitch) = (f.aim_yaw, 2.3 + f.load * 0.15);
                        ease_arm(f, phi, pitch, 1.8, 14.0);
                    } else {
                        let phi = f.aim_yaw + f.rest * 2.1;
                        ease_arm(f, phi, 0.5, 1.5, 14.0);
                    }
                }
                f.hot = 1.0;
                let l = clamp((f.t - 0.1) / 1.1, 0.0, 1.0);
                if f.holding {
                    if l >= 1.0 && f.load < 1.0 {
                        let p = self.crew[w].s.p;
                        self.emit("loaded", ev!["p" => p, "n" => UP]);
                    }
                    self.crew[w].f.load = l;
                    return;
                }
                if f.t < if f.arm == "gun" { 0.2 } else { 0.34 } {
                    return;
                }
                f.spent = false;
                if f.arm == "gun" {
                    // the ablation laser: the loaded pulse goes, unless the heat shut it off meanwhile (ablate.rs)
                    let load = f.load;
                    f.struck = false;
                    go(f, "recover");
                    if self.overheated() {
                        let p = self.crew[w].s.p;
                        self.emit("dud", ev!["p" => p]);
                    } else {
                        self.pulse(load);
                    }
                } else {
                    launch(f);
                }
            }
            "fire" => {
                f.hot = 1.4;
                if f.arm == "mines" {
                    if f.shot == 0.0 && f.t > 0.12 {
                        self.lob();
                        let f = &mut self.crew[w].f;
                        f.shot = f.t;
                    } else if f.shot != 0.0 && f.t > f.shot + 0.5 {
                        f.shot = 0.0;
                        go(f, "guard");
                    }
                    return;
                }
                if f.shot == 0.0 && self.ablate.hot(w) {
                    // shut off by its heat: a dry click, nothing more (ablate.rs)
                    let p = self.crew[w].s.p;
                    self.emit("dud", ev!["p" => p]);
                    go(&mut self.crew[w].f, "guard");
                    return;
                }
                if f.shot == 0.0 {
                    let t = f.t;
                    let (p, d) = self.muzzle();
                    if (t > 0.04 && (self.gun_aim() - p).normalize().dot(d) > 0.985) || t > 0.3 {
                        self.pulse(0.0);
                        let f = &mut self.crew[w].f;
                        f.shot = f.t;
                    }
                } else if f.t > f.shot + 0.18 {
                    f.shot = 0.0;
                    go(f, "guard");
                }
            }
            "beam" => {
                f.hot = 1.0;
                if f.t > 0.45 + 1.2 * f.load {
                    f.struck = false;
                    f.beam = None;
                    go(f, "recover");
                }
            }
            "swing" => {
                let k = (7.0 / heft).sqrt();
                if f.over {
                    // the same stroke stood on end: over the shoulder and down
                    let left = (f.pitch + 0.42).max(0.0);
                    let done = clamp(1.0 - left / f.arc, 0.0, 1.0);
                    f.w = approach(
                        f.w,
                        -k * (SLOW + (FAST - SLOW) * (done * 1.5).min(1.0).powf(1.3))
                            .min((2.0 * BRAKE * 1.6 * left).sqrt())
                            .max(1.5),
                        520.0 * DT,
                    );
                    f.pitch += f.w * DT;
                    f.phi += wrap(f.aim_yaw - f.phi) * 10.0 * DT;
                    let low = if f.arm == "mallet" { 0.6 } else { 0.8 }; // the hammer is driven down into the deck
                    f.h += ((if done > 0.25 { low } else { 1.75 }) - f.h) * 10.0 * DT;
                    let hum = !f.hum && done > 0.22;
                    if hum {
                        f.hum = true;
                    }
                    let end = left < 0.03 || f.t > 0.6;
                    if hum {
                        self.emit("swing", ev![]);
                    }
                    if end {
                        let s = &self.crew[w].s;
                        let tip = s.p.add_scaled(Z.apply_quaternion(s.q), 0.98);
                        if tip.y < 0.45 {
                            self.emit("thud", ev!["p" => tip, "s" => 3.0, "air" => false]);
                        }
                        rest(&mut self.crew[w].f);
                    }
                    return;
                }
                if crossing(f) {
                    // a light cut across the front, high to low, stopping short of the shield's side
                    let left = ((f.end - f.phi) * f.dir).max(0.0);
                    let done = clamp(1.0 - left / f.arc, 0.0, 1.0);
                    f.w = approach(
                        f.w,
                        f.dir
                            * k
                            * (cross::SLOW + (cross::FAST - cross::SLOW) * (done * 1.6).min(1.0))
                                .min((2.0 * BRAKE * left).sqrt())
                                .max(1.5),
                        520.0 * DT,
                    );
                    let hum = !f.hum && done > 0.2;
                    if hum {
                        f.hum = true;
                    }
                    f.phi += f.w * DT;
                    // where the blade is against the aim: + still to come, - past it
                    let s = left - cross::FOLLOW;
                    let h = clamp(
                        cross::MID_H + s * if s > 0.0 { cross::DROP_H } else { cross::DROP_AFTER },
                        0.85,
                        cross::HIGH_H,
                    );
                    let pitch = (1.15 - h).atan2(1.2) + s * cross::DROP_PITCH;
                    f.pitch += (pitch - f.pitch) * 16.0 * DT;
                    f.h += (h - f.h) * 14.0 * DT;
                    if left < 0.03 || wrap(f.phi - f.facing) * f.dir > 1.4 || f.t > 0.45 {
                        rest(f);
                    }
                    if hum {
                        self.emit("swing", ev![]);
                    }
                    return;
                }
                let before = (f.end - f.phi) * f.dir - 1.6;
                let p = (1.15 - f.h).atan2(1.2) + clamp(before, -0.8, 1.5) * 0.42;
                let left = (before + 1.6).max(0.0);
                let done = clamp(1.0 - left / f.arc, 0.0, 1.0);
                // the hammer comes out of its long draw already moving, the weight thrown behind it
                let slow = if f.arm == "mallet" { HAMMER_START } else { SLOW };
                f.w = approach(
                    f.w,
                    f.dir
                        * k
                        * (slow + (FAST - slow) * (done * 1.45).min(1.0).powf(1.3))
                            .min((2.0 * BRAKE * left).sqrt())
                            .max(1.5),
                    520.0 * DT,
                );
                let hum = !f.hum && done > 0.22;
                if hum {
                    f.hum = true;
                }
                f.phi += f.w * DT;
                f.pitch += (p - f.pitch) * 16.0 * DT;
                f.h += (clamp(1.25 + before * 0.25, 0.8, 1.7) - f.h) * 14.0 * DT;
                if before <= -1.57 || wrap(f.phi - f.facing) * f.dir > 1.95 || f.t > 0.6 {
                    rest(f);
                }
                if hum {
                    self.emit("swing", ev![]);
                }
            }
            "crouch" => {
                let phi = f.aim_yaw - 0.3;
                ease_arm(f, phi, 1.7, 1.2, 16.0);
                if f.t > 0.1 {
                    let land = f.land.unwrap_or(f.aim);
                    let d = (land - f.pos).set_y(0.0);
                    let m = &self.monster;
                    let ll = clamp(
                        d.length()
                            - if m.alive && land.distance_to(m.pos.set_y(0.0)) < 1.6 {
                                2.3
                            } else {
                                1.6
                            },
                        0.0,
                        6.5,
                    );
                    let u = yaw_dir(f.aim_yaw).scale(ll / LEAP);
                    f.course = u;
                    go(f, "leap");
                    f.leap_id += 1;
                    f.jar = 0.0;
                    f.clash = None;
                    f.spent = false;
                    let p = f.pos;
                    self.world.bodies[root].set_linvel(V3::new(u.x, (G * LEAP) / 2.0, u.z).r(), true);
                    self.emit("leap", ev!["p" => p]);
                }
            }
            "leap" => {
                // the whole body's weight, coming down on whatever is there
                let swing_t = 2.3 / top + top / (2.0 * acc) + 0.03;
                if f.t < LEAP - swing_t {
                    let phi = f.aim_yaw;
                    ease_arm(f, phi, 2.25, 1.75, 14.0);
                } else {
                    if !f.fell {
                        f.fell = true;
                        self.emit("swing", ev![]);
                    }
                    let f = &mut self.crew[w].f;
                    f.phi += wrap(f.aim_yaw - f.phi) * 12.0 * DT;
                    f.w = approach(f.w.min(0.0), -top, acc * DT);
                    f.pitch = (f.pitch + f.w * DT).max(-0.5);
                    f.h += (0.95 - f.h) * 8.0 * DT;
                }
                let f = &mut self.crew[w].f;
                if f.t > 0.2 && !airborne {
                    let at = f.pos.add_scaled(yaw_dir(f.aim_yaw), 1.4);
                    f.fell = false;
                    self.emit("land", ev!["p" => at, "hard" => true]);
                    self.quake(at, 1.0);
                    let f = &mut self.crew[w].f;
                    rest(f);
                    f.t = -0.1;
                }
            }
            "spring" => {
                f.fell = false;
                let phi = f.aim_yaw;
                ease_arm(f, phi, 1.0, 1.2, 9.0);
                if f.t > 0.15 && !airborne {
                    let p = f.pos;
                    self.emit("land", ev!["p" => p]);
                    rest(&mut self.crew[w].f);
                }
            }
            "draw" => {
                let phi = f.aim_yaw;
                ease_arm(f, phi, -0.04, 1.2, 18.0);
                if f.t > 0.17 {
                    let b = self.line_up();
                    let f = &mut self.crew[w].f;
                    f.jab_h = b.map_or(1.2, |b| clamp(b.w.y, 0.55, 1.9));
                    if let Some(b) = b {
                        f.aim_yaw = yaw_of(b.w - f.pos);
                    }
                    go(f, "thrust");
                    f.spent = false;
                    f.course = yaw_dir(f.aim_yaw).scale(13.0);
                    let p = f.pos;
                    self.emit("dash", ev!["p" => p, "load" => 0.5]);
                    self.emit("swing", ev![]);
                }
            }
            "thrust" => {
                // straight ahead, as far as the legs carry it; whatever is on the line is run through
                let phi = f.aim_yaw;
                ease_arm(f, phi, -0.04, 1.22, 22.0);
                f.course = yaw_dir(f.aim_yaw).scale((v.length() + 2.0).min(13.0));
                let j = if f.t < 0.26 {
                    limit(
                        (yaw_dir(f.aim_yaw).scale(13.0) - v).set_y(0.0).scale(30.0),
                        150.0 * force.max(0.6),
                    )
                    .scale(f.kg * DT)
                } else {
                    v.set_y(0.0).scale(-f.kg * 0.18)
                };
                if f.t > 0.36 {
                    f.rest = -1.0;
                    rest(f);
                }
                self.world.bodies[root].apply_impulse(j.r(), true);
            }
            "brace" => {
                let phi = f.facing - 1.9;
                ease_arm(f, phi, 0.5, 1.15, 12.0);
                if let Some(t) = tt
                    && !f.holding
                {
                    f.aim_yaw = t.yaw;
                }
                if f.t < 0.1 {
                    f.load = 0.0; // hold to load: the longer, the more weight and speed behind it
                }
                if f.holding {
                    let l = clamp((f.t - 0.1) / 1.1, 0.0, 1.0);
                    if l >= 1.0 && f.load < 1.0 {
                        let (p, n) = (f.sh.p, yaw_dir(f.sh.yaw));
                        self.emit("loaded", ev!["p" => p, "n" => n]);
                    }
                    self.crew[w].f.load = l;
                    return;
                }
                if f.t > 0.08 {
                    go(f, "bash");
                    f.spent = false;
                    f.rest = -1.0;
                    let (p, load) = (f.pos, f.load);
                    self.emit("dash", ev!["p" => p, "load" => load]);
                }
            }
            "bash" => {
                // a short charge behind the shield; if a limb is coming in, meet the limb
                let phi = f.facing - 1.9;
                ease_arm(f, phi, 0.5, 1.15, 12.0);
                if let Some(t) = tt
                    && t.t < 0.3
                {
                    f.aim_yaw += clamp(wrap(t.yaw - f.aim_yaw), -12.0 * DT, 12.0 * DT);
                }
                f.course = yaw_dir(f.aim_yaw).scale((9.5 + 6.0 * f.load).min(v.length() + 1.5));
                let j = limit(
                    (yaw_dir(f.aim_yaw).scale(9.5 + 6.0 * f.load) - v)
                        .set_y(0.0)
                        .scale(30.0),
                    (95.0 + 70.0 * f.load) * force.max(0.6),
                )
                .scale(f.kg * DT);
                if f.t > 0.3 + 0.14 * f.load {
                    rest(f);
                }
                self.world.bodies[root].apply_impulse(j.r(), true);
            }
            _ => {}
        }
    }

    /// The thrust picks its line: the nearest solid thing ahead that a point could reach, and the height to strike it
    /// at.
    pub fn line_up(&self) -> Option<Line> {
        let f = self.f();
        let u = yaw_dir(f.aim_yaw);
        let side = yaw_dir(f.aim_yaw + PI / 2.0);
        let mut best: Option<Line> = None;
        for (_, p) in self.parts.iter() {
            let giant = p.owner == Owner::M && self.monster.alive && (p.limb.is_none() || p.attached);
            let robot = p.z.is_some_and(|z| self.mobs.get(z).alive);
            if !giant && !robot {
                continue;
            }
            if p.p.distance_to(f.pos) > p.rad + 5.5 {
                continue;
            }
            let g = &p.grid;
            let step = ((g.mat.len() as f64 / 400.0).cbrt().round() as usize).max(1);
            for c in cubes(g, step) {
                let w = p.world(local(g, c));
                if w.y < 0.4 || w.y > 2.0 {
                    continue;
                }
                let d = w - f.pos;
                let fw = d.dot(u);
                let l = d.dot(side).abs();
                if !(0.5..=5.0).contains(&fw) || l > 0.3 + fw * 0.12 {
                    continue;
                }
                let score = fw + l * 2.5 + (w.y - 1.2).abs() * 0.4;
                if best.is_none_or(|b| score < b.score) {
                    best = Some(Line { w, f: fw, score });
                }
            }
        }
        best
    }
    /// Clear distance from the fighter's middle to the nearest piece of monster in front or beside.
    pub fn room_ahead(&self) -> f64 {
        let f = self.f();
        let u = yaw_dir(f.aim_yaw);
        let mut best = 9.0f64;
        for (_, p) in self.parts.iter() {
            let skip = match p.z {
                Some(z) => {
                    let z = self.mobs.get(z);
                    !z.alive || z.rag || z.crawl || p.gone
                }
                None => p.owner != Owner::M || (p.limb.is_some() && !p.attached),
            };
            if skip || p.p.distance_to(f.pos) > p.rad + 4.0 {
                continue;
            }
            let inv = p.q.invert();
            for h in [0.7, 1.4] {
                let at = f.pos.set_y(f.air + h);
                let l = (at - p.p).apply_quaternion(inv);
                let (half, mid) = (p.b.half, p.b.mid);
                let near = V3::new(
                    clamp(l.x, mid[0] - half[0], mid[0] + half[0]),
                    clamp(l.y, mid[1] - half[1], mid[1] + half[1]),
                    clamp(l.z, mid[2] - half[2], mid[2] + half[2]),
                );
                let d = p.world(near) - at;
                let high = d.y.abs();
                let d = d.set_y(0.0);
                let dist = d.length();
                if high < 0.5 && (dist < 0.2 || d.dot(u) > dist * -0.05) {
                    best = best.min(dist);
                }
            }
        }
        best
    }
    /// The landing shoves everything near it, the monster included (JS quake(at, scale = 1)).
    pub fn quake(&mut self, at: V3, scale: f64) {
        let kg = self.f().kg;
        let m = &self.monster;
        let out = (m.pos - at).set_y(0.0);
        let near = clamp(1.5 - out.length() / 4.5, 0.0, 1.0);
        if m.alive && near > 0.0 && self.driven_home(kg * 13.0 * near * scale, out, at) {
            let mpos = self.monster.pos;
            self.hurt(
                HARM::QUAKE * scale,
                How {
                    kind: "blunt",
                    at: at.lerp(mpos, 0.5).set_y(1.6),
                    dir: out.set_y(0.1),
                    over: false,
                    size: 1.3,
                },
            );
        }
        self.quake_mobs(at, scale);
        let force = self.cfg.force;
        for (_, p) in self.parts.iter() {
            if let Some(rb) = p.rb
                && !p.attached
                && p.owner != Owner::F
                && p.z.is_none()
            {
                let d = p.p - at;
                let r = d.x.hypot(d.z);
                if r < 3.0 {
                    let k = (3.0 - r) * p.mass * force;
                    self.world.bodies[rb].apply_impulse(V3::new(d.x * k * 0.5, k * 1.3, d.z * k * 0.5).r(), true);
                }
            }
        }
    }

    // The shield is a solid plate of light fixed to the fighter's body: what hits it, hits them, but braced.
    // Holding block points the shield at the cursor; the fighter still nudges it to meet a hit, but only within that
    // front arc.
    pub fn blocking(&self) -> bool {
        let f = self.f();
        f.block && f.up && ["guard", "recover", "windup", "raise"].contains(&f.mode)
    }
    /// Whether crew member c's blade bites now: the sim's `striking`, for any fighter rather than the bound one (the
    /// view draws every fighter's strike).
    pub fn striking_of(&self, c: usize) -> bool {
        let f = &self.crew[c].f;
        f.up && f.grip >= 1.0
            && (f.mode == "swing"
                || f.mode == "chop"
                || (f.mode == "leap" && f.fell)
                || (f.mode == "thrust" && f.jab > 0.2)
                || (f.mode == "recover" && f.t < 0.05 && f.struck))
    }
    /// The stretch of crew member c's weapon that can touch things, with the weapon at p, q: the sim's `blade`, for any
    /// fighter rather than the bound one (the view passes the weapon's pose between two steps).
    pub fn blade_of(&self, c: usize, p: V3, q: Q4) -> [V3; 2] {
        let d = Z.apply_quaternion(q);
        let [a, b] = arms::arm(self.crew[c].f.arm).ends;
        [p.add_scaled(d, a), p.add_scaled(d, b)]
    }
    /// The sword hand and points along the blade to its tip, where the weapon is now (what the shield keeps clear of).
    pub fn blade_points(&self) -> [V3; 6] {
        let c = &self.crew[self.who];
        let a = arms::arm(c.f.arm);
        let d = Z.apply_quaternion(c.s.q);
        let hand = c.s.p.add_scaled(d, -a.grip - 0.02);
        let tip = c.s.p.add_scaled(d, a.ends[1]);
        std::array::from_fn(|i| hand.lerp(tip, i as f64 / 5.0))
    }
    pub fn move_shield(&mut self, dt: f64) {
        let held = self.blocking();
        let w = self.who;
        // a body of another size carries it lower, and a longer shield arm further out (crate::graft)
        let sz = self.sizes(w);
        let (bk, ak) = (sz.body, sz.arm(0));
        let blade = self.blade_points();
        let f = &mut self.crew[w].f;
        let covered = f.threat.is_some() && f.sh.broken <= 0.0;
        let ward = (held || f.plan == Some("shield")) && f.sh.broken <= 0.0;
        let (mut yaw, mut dist, mut h, mut k) = (f.facing + 0.7, 0.82, 1.02, 11.0);
        if f.mode == "draw" || f.mode == "thrust" {
            (yaw, dist, h, k) = (f.facing + 1.25, 0.62, 1.1, 18.0);
        } else if f.mode == "bash" || f.mode == "brace" {
            yaw = f.aim_yaw;
            dist = if f.mode == "bash" { 1.15 } else { 0.6 - f.load * 0.18 };
            h = 1.15;
            k = 26.0;
        } else if covered && ward {
            let t = f.threat.expect("covered");
            (yaw, dist, h, k) = (t.yaw, 0.98, clamp(t.h - f.air, 0.95, 1.6), 26.0);
        } else if held {
            (yaw, dist, h, k) = (f.aim_yaw, 0.98, 1.2, 22.0);
        } else if ward {
            k = 2.0;
        } else if f.mode == "crouch" || f.mode == "leap" {
            yaw = f.facing + 0.95;
            h = 1.2;
        } else if f.mode == "climb" {
            (yaw, dist, h, k) = (f.facing + 1.9, 0.4, 1.15, 14.0); // slung at the back while both hands climb
        } else if f.carry > 0.001 {
            // running free: carried at the left side, swinging against the left leg
            let (c, a) = (f.carry, -swing(f));
            let (ahead, side) = (0.35 + 0.25 * a, 0.5); // the shoulders ride ahead with the hips and the lean
            yaw += wrap(f.facing + side.atan2(ahead) - yaw) * c;
            dist += (ahead.hypot(side) + 0.1 - dist) * c;
            h += (1.14 + 0.3 * a.max(0.0) - h) * c;
            k += 16.0 * c;
        }
        // a light cut (cross): the shield tucked in on the left, so the blade crosses in front of it
        let cutting = ["windup", "swing"].contains(&f.mode) || (f.mode == "recover" && f.struck && f.t < SETTLE);
        if !held && !ward && cutting && crossing(f) {
            (yaw, dist, h, k) = (f.facing + cross::SHIELD_YAW, cross::SHIELD_DIST, 1.05, 16.0);
        }
        if f.sh.broken > 0.0 {
            (yaw, dist, h, k) = (f.facing + 1.75, 0.6, 0.9, 20.0);
        }
        if f.arm != "sword" {
            dist = 0.6;
        }
        yaw = f.facing + clamp(wrap(yaw - f.facing), -1.5, 1.9);
        // a shield not in use gives way to the sword arm: round to the side (or in close) until the hand and blade
        // are clear of it, and at once if they are in it now
        let gives = !held && !ward && !["bash", "brace", "climb"].contains(&f.mode) && f.sh.broken <= 0.0;
        let clear = |yaw: f64, dist: f64, h: f64| blade.iter().all(|&p| !in_shield(p, f.pos, f.air, yaw, dist, h, 0.1));
        if gives && !clear(yaw, dist, h) {
            let rel = wrap(yaw - f.facing);
            if let Some((y, d)) = (1..14)
                .map(|i| (rel + 0.15 * i as f64).min(1.9))
                .flat_map(|r| [(f.facing + r, dist), (f.facing + r, 0.45)])
                .find(|&(y, d)| clear(y, d, h))
            {
                (yaw, dist) = (y, d);
            }
        }
        let e = if gives && !clear(f.sh.yaw, f.sh.dist, f.sh.h) && clear(yaw, dist, h) {
            1.0
        } else {
            (k * dt).min(1.0)
        };
        let sh = &mut f.sh;
        sh.yaw += wrap(yaw - sh.yaw) * e;
        sh.dist += (dist - sh.dist) * e;
        sh.h += (h - sh.h) * e;
        sh.up = if f.arm == "sword" {
            f.mode == "bash" || f.mode == "brace" || ward
        } else {
            held
        };
        let n = yaw_dir(sh.yaw);
        sh.q = yaw_q(sh.yaw).multiply(turn_x(-0.1));
        sh.p = f.pos.add_scaled(n, sh.dist * ak);
        sh.p.y = sh.h * bk + f.air;
        let at = V3::new(n.x * sh.dist * ak, sh.h * bk - STAND, n.z * sh.dist * ak);
        let (q, col) = (sh.q, sh.col);
        let hits = if f.mode == "dodge" || f.mode == "climb" || f.arm != "sword" {
            0
        } else {
            HITS
        };
        let c = &mut self.world.colliders[col];
        c.set_position_wrt_parent(Pose::from_parts(at.r(), q.r()));
        c.set_collision_groups(groups(GROUP::FIGHTER, hits));
    }

    // The arm pulls the real sword toward where the fighter wants it, with limited strength.
    // While the blade is touching something, the same force pushes back on the fighter.
    pub fn hold_sword(&mut self) {
        let w = self.who;
        let tgt = self.sword_target();
        let a = arms::arm(self.crew[w].f.arm);
        let s = &mut self.crew[w].s;
        let tv = s.tp.map_or(V3::ZERO, |tp| (tgt.com - tp) / DT);
        let tw = s.td.map_or(V3::ZERO, |td| td.cross(tgt.d) / DT);
        let tv = limit(tv, 45.0);
        let tw = limit(tw, 45.0);
        s.tp = Some(tgt.com);
        s.td = Some(tgt.d);
        let (rb, col, mass, inertia, sq) = (s.rb, s.col, s.mass, s.inertia, s.q);
        let (p, v, wv) = {
            let b = &self.world.bodies[rb];
            (V3::from(b.translation()), V3::from(b.linvel()), V3::from(b.angvel()))
        };
        let d = Z.apply_quaternion(sq);
        let off = p.add_scaled(d, -a.grip).distance_to(tgt.grip);
        let f = &mut self.crew[w].f;
        f.torn = if off > 1.35 && f.contact > -0.15 {
            f.torn + DT
        } else {
            0.0
        };
        if f.grip >= 1.0 && f.torn > 0.6 {
            self.log.disarmed = true;
            self.drop_sword(-1.1);
            self.emit("disarm", ev![]);
        } // torn out of the hand
        let f = &mut self.crew[w].f;
        if f.grip < 1.0 {
            f.grip = (f.grip + DT).min(0.9);
            if f.grip < 0.0 {
                return;
            }
            self.world.bodies[rb].set_gravity_scale(0.0, true);
            self.world.colliders[col].set_collision_groups(groups(GROUP::DEBRIS, 0));
            if off < 0.3 {
                self.crew[w].f.grip = 1.0;
            }
        } // a magnetic hand calls it back
        let weak = if self.crew[w].f.grip < 1.0 { 0.3 } else { 1.0 };
        // the sword arm's strength: nano-matter pulls weakly, a bigger part hard (1 without a part tree)
        let arm = self.arm_power(w, -1.0);
        let force = limit(
            ((tgt.com - p).scale(1500.0 * weak * weak * arm) + (tv - v).scale(72.0 * weak * arm.sqrt())).scale(mass),
            4200.0 * weak * arm,
        );
        let mut e = d.cross(tgt.d);
        if d.dot(tgt.d) < 0.0 {
            e = e.normalize();
        }
        let tq = limit(
            (e.scale(1500.0 * weak * weak * arm) + (tw - wv).scale(72.0 * weak * arm.sqrt())).scale(inertia),
            900.0 * weak * arm,
        );
        {
            let b = &mut self.world.bodies[rb];
            b.apply_impulse(force.scale(DT).r(), true);
            b.apply_torque_impulse(tq.scale(DT).r(), true);
        }
        let f = &mut self.crew[w].f;
        if f.contact > 0.0 && weak == 1.0 {
            let mut j = force.scale((-DT * 0.8) / FIGHTER_KG);
            if f.lift < 0.06 {
                j.y = 0.0;
            }
            f.face_v = clamp(f.face_v - (tq.y * DT) / 130.0, -6.0, 6.0);
            let root = f.root;
            self.world.bodies[root].apply_impulse(j.scale(FIGHTER_KG).r(), true);
            self.shocked(j.set_y(0.0), 1.0);
        }
    }
    pub fn drop_sword(&mut self, wait: f64) {
        let w = self.who;
        self.crew[w].f.grip = wait;
        let (rb, col) = (self.crew[w].s.rb, self.crew[w].s.col);
        self.world.bodies[rb].set_gravity_scale(1.0, true);
        self.world.colliders[col].set_collision_groups(groups(GROUP::DEBRIS, GROUP::GROUND));
    }
    /// A shove. Too much and they lose their feet.
    pub fn shocked(&mut self, dv: V3, k: f64) {
        let footing = self.cfg.footing;
        let f = self.f_mut();
        f.shock = f.shock.add_scaled(dv, k);
        f.lean = f.lean.add_scaled(dv, 0.5 * k);
        let s = f.shock.length();
        let lift = f.lift;
        self.log.shock = self.log.shock.max(s);
        if s > 4.0 * footing * if lift > 0.2 { 0.9 } else { 1.0 } {
            self.fall();
        }
    }
    /// The slam was stopped dead: kick away from it instead of sticking to it.
    pub fn spring_off(&mut self, p: V3) {
        let w = self.who;
        let f = &self.crew[w].f;
        let mut away = (f.pos - p).set_y(0.0);
        if away.length_sq() < 0.01 {
            away = yaw_dir(f.aim_yaw + PI);
        }
        let v = V3::from(self.world.bodies[f.root].linvel());
        let n = away.normalize().scale(3.4).set_y(5.2);
        let k = (n - v).scale(FIGHTER_KG * -0.45);
        let root = f.root;
        self.world.bodies[root].set_linvel(n.r(), true);
        if self.monster.alive {
            let mr = self.monster.root;
            self.world.bodies[mr].apply_impulse_at_point(k.r(), p.r(), true);
            self.monster.daze += k.length() / 2200.0;
        }
        let f = &mut self.crew[w].f;
        f.mode = "spring";
        f.clash = None;
        f.t = 0.0;
        f.w = 0.0;
        self.log.sprung += 1;
        self.emit("spring", ev!["p" => p]);
    }

    /// Off their feet: every part becomes a body of its own, joined like a skeleton, the sword still in the hand.
    pub fn fall(&mut self) {
        let w = self.who;
        if !self.crew[w].f.up {
            return;
        }
        self.let_go(None); // off any ladder or ledge, falling as it was moving
        let f = &mut self.crew[w].f;
        let root = f.root;
        let high = f.lift > 0.3;
        let mut v = limit(V3::from(self.world.bodies[root].linvel()), 7.0);
        f.up = false;
        f.t = 0.0;
        f.fell = false;
        let pos = f.pos;
        let air = f.air;
        let named: Vec<(String, PartId)> = f.parts.0.clone();
        self.log.fell = true;
        self.emit("fall", ev!["p" => pos, "air" => high]);
        self.world.bodies[root].set_enabled(false);
        let spin = V3::new(v.z, 0.0, -v.x).scale(0.55);
        v.y = v.y.max(1.2);
        self.crew[w].f.joints.clear();
        // a body plan beyond the biped may lack some of these (no legs on a spider hub) and have others
        let part = |n: &str| named.iter().find(|(k, _)| k == n).map(|&(_, id)| id);
        let extra = self.body_joints(w);
        for n in ["L", "R"] {
            let (Some(fa), Some(ua)) = (part(&format!("farm{n}")), part(&format!("uarm{n}"))) else {
                continue;
            };
            let q = frame(
                UP.apply_quaternion(self.parts[fa].q),
                Z.apply_quaternion(self.parts[ua].q),
            );
            self.parts[fa].q = q;
        } // forearms turn with the upper arm once nothing holds them
        for &(_, id) in &named {
            let r = self.parts[id].p - V3::new(pos.x, 0.6 + air, pos.z);
            let rb = self.body_for(
                id,
                GROUP::RAG,
                GROUP::GROUND | GROUP::MONSTER | GROUP::LIMB,
                Some(v + spin.cross(r)),
                Some(spin),
            );
            self.parts[id].rb = Some(rb);
            self.world.bodies[rb].set_angular_damping(0.8);
        }
        let anchor =
            |s: &Sim, a: PartId, b: PartId| (s.parts[b].p - s.parts[a].p).apply_quaternion(s.parts[a].q.invert());
        let joint = |s: &mut Sim, a: &str, b: &str| {
            let (Some(a), Some(b)) = (part(a), part(b)) else { return };
            let at = anchor(&*s, a, b);
            let j = SphericalJointBuilder::new()
                .local_anchor1(at.r())
                .local_anchor2(Vector::ZERO);
            let (ra, rb) = (s.parts[a].rb.expect("rag body"), s.parts[b].rb.expect("rag body"));
            let h = s.world.insert_impulse_joint(ra, rb, j);
            s.crew[w].f.joints.push(h);
        };
        let hinge = |s: &mut Sim, a: &str, b: &str, lo: f64, hi: f64| {
            let (Some(a), Some(b)) = (part(a), part(b)) else { return };
            let at = anchor(&*s, a, b);
            let j = RevoluteJointBuilder::new(Vector::X)
                .local_anchor1(at.r())
                .local_anchor2(Vector::ZERO)
                .limits([lo as f32, hi as f32]);
            let (ra, rb) = (s.parts[a].rb.expect("rag body"), s.parts[b].rb.expect("rag body"));
            let h = s.world.insert_impulse_joint(ra, rb, j);
            s.crew[w].f.joints.push(h);
        }; // knees and ankles only go one way
        joint(self, "pelvis", "torso");
        joint(self, "torso", "head");
        self.crew[w].f.soften = 0.0;
        for s in ["L", "R"] {
            joint(self, "torso", &format!("uarm{s}"));
            joint(self, &format!("uarm{s}"), &format!("farm{s}"));
            joint(self, "pelvis", &format!("thigh{s}"));
            hinge(self, &format!("thigh{s}"), &format!("shin{s}"), 0.03, 2.2);
            hinge(self, &format!("shin{s}"), &format!("foot{s}"), -0.4, 0.85);
        }
        for (a, b) in extra {
            joint(self, a, b);
        }
        // the sword stays in the hand: fixed to the forearm as the fall found them, unable to cut until they stand
        if self.crew[w].f.grip < 1.0 {
            self.drop_sword(-1.0); // already out of the hand: it stays where it is
        } else {
            let fa = part("farmR").expect("a sword arm");
            let hand = *self.world.bodies[self.parts[fa].rb.expect("rag body")].position();
            let (srb, scol) = (self.crew[w].s.rb, self.crew[w].s.col);
            let held = hand.inverse() * *self.world.bodies[srb].position();
            self.world.bodies[srb].set_gravity_scale(1.0, true);
            self.world.colliders[scol].set_collision_groups(groups(GROUP::DEBRIS, GROUP::GROUND));
            let j = FixedJointBuilder::new().local_frame1(held).local_frame2(Pose::IDENTITY);
            let h = self.world.insert_impulse_joint(self.parts[fa].rb.expect("rag body"), srb, j);
            self.crew[w].f.joints.push(h);
            self.crew[w].f.grip = -1.0;
        }
        let f = &mut self.crew[w].f;
        f.mode = "guard";
        f.threat = None;
        f.plan = None;
        f.queued = None;
        f.seen = 0.0;
    }
    /// Lying there, limp but holding a tuck; after a moment the robot reassembles itself and stands up.
    pub fn step_fallen(&mut self) {
        let w = self.who;
        let f = &mut self.crew[w].f;
        let part = |f: &Fighter, n: &str| f.parts.get(n).expect("fighter part");
        let c = self.parts[part(f, "pelvis")].p;
        f.soften = (f.soften + DT / 0.12).min(1.0);
        let tone = if f.t < 0.7 { 34.0 } else { 6.0 };
        let soften = f.soften;
        for _ in 0..2 {
            for j in SKELETON.iter() {
                let f = &self.crew[w].f;
                let (Some(a), Some(b)) = (f.parts.get(&j.a), f.parts.get(&j.b)) else {
                    continue;
                };
                ragdoll::ease(
                    &mut self.world.bodies,
                    Parent::Part(&self.parts[a]),
                    &self.parts[b],
                    j.rest,
                    j.lo,
                    j.hi,
                    tone,
                    soften,
                );
            }
        }
        let named: Vec<(String, PartId)> = self.crew[w].f.parts.0.clone();
        for &(_, id) in &named {
            let rb = self.parts[id].rb.expect("rag body");
            let b = &mut self.world.bodies[rb];
            let av = V3::from(b.angvel());
            if av.length() > 16.0 {
                b.set_angvel(av.set_length(16.0).r(), true);
            }
        }
        let gy = if self.deep {
            Some(self.ground_at(c.x, c.z, c.y + 0.3))
        } else {
            None
        };
        let torso = part(&self.crew[w].f, "torso");
        let torso_vy = V3::from(self.world.bodies[self.parts[torso].rb.expect("rag body")].linvel()).y;
        let f = &mut self.crew[w].f;
        f.pos = V3::new(c.x, 0.0, c.z);
        if let Some(gy) = gy {
            f.gy = gy;
        }
        f.air = f.gy;
        f.lift = 0.0;
        if f.t < 1.2 || (torso_vy.powi(2) > 0.2 && f.t < 3.0) {
            return;
        }
        for j in std::mem::take(&mut f.joints) {
            self.world.remove_impulse_joint(j);
        } // robots reassemble themselves
        let mut from = Vec::new();
        for (k, id) in &named {
            let p = &mut self.parts[*id];
            from.push((k.clone(), p.p, p.q));
            if let Some(rb) = p.rb.take() {
                self.world.remove_body(rb);
            }
            if let Some(col) = p.col.take() {
                self.by_col.remove(&col);
            }
        }
        let alive = self.monster.alive;
        let d = (self.crew[w].f.pos - self.monster.pos).set_y(0.0);
        let f = &mut self.crew[w].f;
        f.from = from;
        if alive && d.length() < 2.4 {
            // the JS normalised d in place before reading its length again, so this always steps 1.5 m away
            f.pos = f.pos.add_scaled(d.normalize(), 2.5 - 1.0);
        }
        if let Some(map) = &self.map {
            f.pos = map.free(f.pos, 0.35); // never stand up inside a wall
        }
        let (root, pos, gy) = (f.root, f.pos, f.gy);
        {
            let b = &mut self.world.bodies[root];
            b.set_enabled(true);
            b.set_translation(V3::new(pos.x, STAND + gy, pos.z).r(), true);
            b.set_linvel(Vector::ZERO, true);
        }
        let f = &mut self.crew[w].f;
        f.up = true;
        f.rise = 0.0;
        f.limbs = Default::default();
        f.shock = V3::ZERO;
        f.lean = V3::ZERO;
        f.grip = 0.0; // the hand calls the sword straight back
        f.t = 0.0;
        let facing = f.facing;
        f.gait.place(pos, facing, LEGS.width, 0.0);
        let s = &mut self.crew[w].s;
        s.tp = None;
        s.td = None;
    }

    /// The bound fighter's parts placed from its bodies, after the physics: legs from the gait, hips and chest leaning
    /// with the weight, the head on whatever matters, arms reaching for the shield and the weapon.
    pub fn pose_fighter(&mut self) {
        let w = self.who;
        if !self.crew[w].f.up {
            return;
        }
        if self.crew[w].f.climb.now.is_some() {
            return self.pose_climb();
        }
        let (sp, sq) = (self.crew[w].s.p, self.crew[w].s.q);
        let time = self.time;
        // the whip's swing: back with the wind-up, through with the throw
        let lash = if self.crew[w].f.arm == "whip" { self.whip_body(w) } else { None };
        let vel = V3::from(self.world.bodies[self.crew[w].f.root].linvel()).set_y(0.0);
        // the body's size and each segment's (all 1 without a part tree: crate::graft)
        let sz = self.sizes(w);
        let bk = sz.body;
        let f = &mut self.crew[w].f;
        let a = arms::arm(f.arm);
        let fwd = yaw_dir(f.facing);
        let left = yaw_dir(f.facing + PI / 2.0);
        let flying = f.lift > 0.06;
        let pace = vel.length();
        f.lean = f.lean.scale((-DT / 0.18).exp());
        let run = f.carry;
        let mut lean = limit(
            f.lean
                + if f.mode == "bash" || f.mode == "dodge" {
                    vel.scale(0.07)
                } else {
                    limit(vel.scale(0.055), 0.6 - 0.43 * run) // a runner stays up over the feet, leaning only a little
                },
            0.6,
        );
        f.dive += ((if f.mode == "leap" {
            if f.fell { 0.5 } else { -0.15 }
        } else {
            0.0
        }) - f.dive)
            * 0.12;
        lean = lean.add_scaled(fwd, f.dive);
        lean = lean.add_scaled(left, sz.lean); // pulled toward an oversized part
        let load = match f.mode {
            "windup" => -1.0,
            "swing" => 1.15,
            "draw" => -0.8,
            "thrust" => 1.3,
            "recover" if f.struck && f.t < SETTLE + 0.06 => 0.9,
            _ => 0.0,
        };
        let load = match lash {
            Some((cock, strike)) => -0.9 * cock + 1.1 * strike,
            None => load,
        };
        // the hammer: further back on the load, and the whole body down through the smash
        let hammer = f.arm == "mallet" && ["windup", "swing", "charge", "recover"].contains(&f.mode);
        let load = if hammer {
            match f.mode {
                "windup" | "charge" => -1.3,
                "swing" => 1.5,
                "recover" if f.struck && f.t < SETTLE + 0.1 => 1.3,
                _ => load,
            }
        } else {
            load
        };
        f.weight += (load - f.weight)
            * if lash.is_some_and(|(_, s)| s > 0.0) {
                0.2
            } else if f.mode == "swing" {
                0.11
            } else {
                0.08
            };
        lean = lean.add_scaled(
            fwd,
            f.weight
                * if lash.is_some() {
                    0.45 // the whip is thrown with the whole back
                } else if hammer {
                    0.5
                } else if f.over {
                    0.36
                } else {
                    0.3
                },
        );
        let tilt0 = if f.tilt != 0.0 { f.tilt } else { 0.62 };
        f.tilt = tilt0 + ((if f.mode == "leap" { 1.1 } else { 0.62 }) - tilt0) * 0.08;
        lean = limit(lean, f.tilt);
        let ls = f.ls.unwrap_or(lean).lerp(lean, 0.3);
        f.ls = Some(ls);
        lean = ls; // weight goes back with the arm, then through with the blade
        let tw = clamp(
            match f.mode {
                "draw" => -0.75,
                "thrust" => 1.0, // the sword shoulder driven forward behind the point
                // the whip: the right shoulder back as it winds up, then round through the throw
                _ if lash.is_some() => {
                    let (cock, strike) = lash.unwrap_or_default();
                    -0.35 - 0.85 * cock + 0.95 * strike
                }
                _ if a.hip => -0.35,
                _ if f.sh.up => wrap(f.sh.yaw - f.facing) * 0.5 - 0.25,
                _ => {
                    wrap(f.phi - f.facing)
                        * if f.mode == "windup" {
                            0.5
                        } else {
                            0.42 + 0.16 * f.stretch
                        }
                        + if f.mode == "swing" && !f.over { f.dir * 0.5 } else { 0.0 }
                        - if f.over { 0.35 * f.cock } else { 0.0 } // coiled away under a raised arm
                }
            },
            -1.1,
            1.1,
        );
        // the hammer: the shoulders coiled further round on the load, and unwound hard through the blow
        let tw = if hammer && !f.over {
            clamp(tw * 1.35, -1.4, 1.4)
        } else {
            tw
        };
        let tw = tw * (1.0 - run); // running square, only the stride's own counter-turn
        f.tw += (tw - f.tw) * if lash.is_some() { 0.35 } else { 0.2 };
        let guard = f.mode == "guard";
        let low = match f.mode {
            "crouch" => 0.34,
            "charge" => 0.12 + f.load * 0.16,
            "beam" => 0.24,
            "brace" => 0.2 + f.load * 0.16,
            "bash" => 0.18,
            "draw" => 0.2,
            "thrust" => 0.26,
            "dodge" => 0.42,
            "recover" => 0.12,
            "windup" => 0.16,
            "swing" => 0.2,
            "chop" => 0.14,
            "raise" => 0.1,
            _ => (if f.sh.up { 0.16 } else { 0.05 }) + (pace * 0.02).min(0.14) * (1.0 - run) - 0.06 * run,
        };
        // the whip: up a little on the load, then down into the throw
        let low = low + lash.map_or(0.0, |(cock, strike)| 0.12 * strike - 0.03 * cock);
        // the hammer: up tall to load it, then a deep squat as it lands
        let low = if hammer {
            match f.mode {
                "windup" | "charge" => 0.02,
                "swing" => if f.over { 0.36 } else { 0.26 },
                "recover" if f.struck && f.t < SETTLE + 0.1 => if f.over { 0.4 } else { 0.28 },
                _ => low,
            }
        } else {
            low
        };
        f.low += (low - f.low) * if lash.is_some() { 0.2 } else { 0.12 };
        let mut landed = [false; 2];
        if flying {
            for ft in f.gait.feet.iter_mut() {
                let mut tuck = f
                    .pos
                    .add_scaled(left, ft.s * 0.2 * bk)
                    .add_scaled(fwd, bk * if ft.s > 0.0 { 0.34 } else { -0.5 });
                tuck.y = f.air + bk * if ft.s > 0.0 { 0.42 } else { 0.24 };
                ft.p = ft.p.lerp(tuck, 0.2);
                ft.p.y = f.gy.max(ft.p.y);
                ft.yaw = f.facing;
                ft.pitch += ((if ft.s > 0.0 { 0.1 } else { 0.9 }) - ft.pitch) * 0.15;
                ft.down = false;
                ft.tau = 0.5;
                ft.from = ft.p;
                f.flew = true;
            }
        } else {
            if f.flew {
                f.flew = false;
                f.gait.place(f.pos, f.facing, 0.34, -f.rest * 0.34);
            }
            landed = f.gait.step(
                DT,
                f.pos,
                vel,
                f.facing,
                if guard { 0.27 } else { 0.36 },
                -f.rest * if guard { 0.16 } else { 0.34 },
            );
        }
        let gt = &f.gait;
        let steps: Vec<V3> = (0..2)
            .filter(|&i| landed[i] && sz.feet == Feet::Two)
            .map(|i| gt.feet[i].p)
            .collect();
        let legs = gt.feet[0].p - gt.feet[1].p;
        let reach = legs.dot(fwd);
        let mid = (gt.feet[0].p + gt.feet[1].p).scale(0.5);
        let mut hip = if flying || gt.going {
            f.pos.add_scaled(fwd, 0.14 * run * bk) // a runner's hips ride ahead of the push
        } else {
            f.pos.lerp(mid, 0.25)
        }; // running: lowest over the planted foot, floating between steps
        // the hips ride as high as the shorter leg allows; an uneven body lurches over its heavy side each step
        let leg = sz.leg(0).min(sz.leg(1));
        let lurch = sz.limp * bk * (gt.side() * sz.heavy.signum()).max(0.0) * gt.go();
        // (in the same order as before, so a fighter without a part tree is posed exactly as it was)
        hip.y = 1.1 * leg + f.air
            - f.low * bk
            - (if flying {
                0.0
            } else if gt.going {
                gt.mid() * (0.055 - 0.015 * run)
            } else {
                (legs.length() * 0.12).min(0.14)
            }) * bk
            - lurch
            + (time * 2.4).sin() * 0.008;
        // on a spider hub or treads the hips glide: no stride to ride over, only the drift of breathing
        if sz.feet != Feet::Two {
            hip = V3::new(f.pos.x, 1.1 * leg + f.air - f.low * bk + (time * 2.4).sin() * 0.008, f.pos.z);
        }
        // the whip: the weight goes back onto the rear foot as it loads, and forward over the front one as it throws
        if let Some((cock, strike)) = lash {
            hip = hip.add_scaled(fwd, 0.14 * strike - 0.1 * cock);
        }
        if hammer {
            // back over the rear foot to load it, forward over the front one through the smash
            hip = hip.add_scaled(fwd, 0.6 * f.weight.clamp(-1.3, 1.5) / 1.5 * 0.25);
        }
        let twist = if flying {
            0.0
        } else {
            clamp(reach, -1.0, 1.0) * 0.26 * gt.go()
        };
        let tilt = UP.add_scaled(lean, 0.9).normalize();
        let pq = frame(
            UP.add_scaled(lean, 0.35).normalize(),
            yaw_dir(f.facing + f.tw * 0.35 - twist),
        );
        let tq = frame(tilt, yaw_dir(f.facing + f.tw + twist * 0.8));
        let mut set: Vec<(String, V3, Q4)> = Vec::with_capacity(13);
        set.push(("pelvis".into(), hip, pq));
        let waist = hip.add_scaled(tilt, 0.16 * bk);
        set.push(("torso".into(), waist, tq));
        let neck = waist.add_scaled(tilt, 0.71 * bk);
        let look = f.look - neck;
        let ly = clamp(wrap(yaw_of(look) - f.facing - f.tw), -1.3, 1.3);
        let lp = clamp(look.y.atan2(look.x.hypot(look.z)), -0.5, 0.35);
        set.push(("head".into(), neck, tq.multiply(yaw_q(ly)).multiply(turn_x(-lp * 0.6))));
        let sd = Z.apply_quaternion(sq);
        let held = f.grip >= 1.0;
        let sn = yaw_dir(f.sh.yaw);
        let both = a.hands > 1;
        for (si, s) in [(0usize, 1.0f64), (1, -1.0)] {
            let n = if s > 0.0 { "L" } else { "R" };
            let lift = if s < 0.0 { LIFT * f.cock } else { 0.0 }; // the sword shoulder, up with a raised arm
            let sh = waist + V3::new(s * 0.47, 0.56 + lift, 0.0).scale(bk).apply_quaternion(tq);
            let idle = sh + V3::new(s * 0.15, -0.7, 0.35).scale(sz.arm(si)).apply_quaternion(tq);
            // the whip: the free hand points at what is aimed at as it loads, and pulls back to the hip as it throws
            let whip_hand = |base: V3| match lash {
                Some((cock, strike)) if s > 0.0 => {
                    let point = sh.add_scaled(fwd, 0.6).add_scaled(left, -0.12).add_scaled(UP, -0.08);
                    let back = waist.add_scaled(left, 0.34).add_scaled(fwd, -0.18).add_scaled(UP, 0.1);
                    base.lerp(point, cock).lerp(back, strike)
                }
                _ => base,
            };
            let hand = whip_hand(if s > 0.0 && both && held {
                sp.add_scaled(sd, a.front)
            } else if s > 0.0 && both {
                idle
            } else if s > 0.0 {
                f.sh.p.add_scaled(sn, -0.1)
            } else if held {
                sp.add_scaled(sd, -a.grip - 0.02)
            } else {
                idle
            });
            let mem = &mut f.limbs[si];
            let (kmid, kend) = knee(
                sh,
                hand,
                0.47 * sz.uarm[si],
                0.6 * sz.farm[si],
                V3::new(s * (0.9 - 0.75 * run), -0.7 - 0.3 * run, -0.5 - 0.6 * run).apply_quaternion(tq), // a runner's elbows go back
                Some(&mut mem.knee),
            );
            let u = follow(mem.u, (sh - kmid).normalize(), fwd);
            mem.u = Some(u);
            let hint = if s > 0.0 && !both {
                UP
            } else if held {
                if a.hip { UP } else { sd }
            } else {
                fwd
            };
            let fq = follow(mem.f, (kmid - kend).normalize(), hint);
            mem.f = Some(fq);
            set.push((format!("uarm{n}"), sh, u));
            set.push((format!("farm{n}"), kmid, fq));
            let ft = &f.gait.feet[si];
            // a longer leg's hip sits a little higher: the pelvis tilts over an uneven pair
            let up = (sz.leg(si) - leg) * 0.4;
            let hj = hip + V3::new(s * 0.15 * bk, -0.06 * bk + up, 0.0).apply_quaternion(pq);
            let ank = f.gait.ankle(ft);
            let (lmid, lend) = knee(
                hj,
                ank,
                0.47 * sz.thigh[si],
                0.5 * sz.shin[si],
                fwd.add_scaled(left, s * 0.25),
                None,
            );
            set.push((format!("thigh{n}"), hj, frame((hj - lmid).normalize(), fwd)));
            set.push((format!("shin{n}"), lmid, frame((lmid - lend).normalize(), fwd)));
            set.push((format!("foot{n}"), lend, yaw_q(ft.yaw).multiply(turn_x(ft.pitch))));
        }
        let rise = f.rise;
        for (k, mut p, mut q) in set {
            if rise < 1.0
                && let Some((_, op, oq)) = f.from.iter().find(|(n, _, _)| *n == k)
            {
                let e = rise * rise * (3.0 - 2.0 * rise);
                p = op.lerp(p, e);
                q = oq.slerp(q, e);
                p.y += (e * PI).sin() * 0.1;
            }
            // a body without legs (a spider hub, treads) has no thighs to place
            let Some(id) = f.parts.get(&k) else { continue };
            self.parts[id].place(p, q);
        }
        if f.rise < 1.0 {
            f.rise += DT / 0.6;
        }
        for p in steps {
            self.emit("step", ev!["p" => p, "v" => pace]);
        }
        self.pose_extras(w);
    }
}

#[cfg(test)]
mod tests {
    use crate::drive::{Driver, Held};
    use crate::sim::{Cfg, Sim};

    /// `striking_of` and `blade_of` say for any crew member what `striking` and `blade` say for the bound one, through
    /// a fight where one of two fighters swings.
    #[test]
    fn any_fighter_strikes_as_the_bound_one() {
        let mut sim = Sim::new(Cfg {
            players: 2,
            mobs: 0,
            ..Cfg::default()
        });
        let n = sim.crew.len();
        assert_eq!(n, 2);
        let mut drivers = vec![Driver::new(); n];
        let held = vec![Held::default(); n];
        let mut struck = false;
        for k in 0..480 {
            if k % 120 == 30 {
                sim.bind(1);
                drivers[1].press(&mut sim, "attack", Some(false));
            }
            for c in 0..n {
                sim.bind(c);
                drivers[c].steer(&mut sim, &held[c]);
            }
            sim.bind(0);
            sim.step();
            for c in 0..n {
                sim.bind(c);
                let s = &sim.crew[c].s;
                let (p, q) = (s.p, s.q);
                assert_eq!(sim.striking_of(c), sim.striking(), "crew {c} at step {k}");
                assert_eq!(sim.blade_of(c, p, q), sim.blade(p, q), "crew {c} at step {k}");
                struck |= c == 1 && sim.striking_of(c);
            }
            sim.bind(0);
            // the bound one is asked about the other too
            assert_eq!(sim.striking_of(1), {
                sim.bind(1);
                let s = sim.striking();
                sim.bind(0);
                s
            });
        }
        assert!(struck, "the second fighter never struck");
    }

    /// The thrust drives the sword hand straight out in front: at full stretch it is well ahead of the chest and
    /// near the middle line, not out by the right hip.
    #[test]
    fn the_thrust_reaches_out_in_front() {
        use crate::math::{V3, yaw_dir};
        let mut sim = Sim::new(Cfg {
            mobs: 0,
            foe: "none".into(),
            ..Cfg::default()
        });
        let north = V3::new(0.0, 0.0, -1.0);
        let (mut ahead, mut side) = (0.0f64, 0.0);
        for k in 0..240 {
            let p = sim.f().pos;
            sim.steer(V3::ZERO, p.add_scaled(north, 4.0), false, false, None, None);
            if k == 120 {
                sim.use_skill("thrust");
            }
            sim.step();
            sim.events.clear();
            let f = sim.f();
            if f.mode != "thrust" {
                continue;
            }
            let Some(farm) = f.parts.get("farmR") else { continue };
            // the hand: the far end of the forearm
            let fp = &sim.parts[farm];
            let hand = fp.p + V3::new(0.0, -0.6, 0.0).apply_quaternion(fp.q);
            let torso = sim.parts[f.parts.get("torso").unwrap()].p;
            let fwd = yaw_dir(f.facing);
            let right = yaw_dir(f.facing - std::f64::consts::FRAC_PI_2);
            let d = hand - torso;
            if d.dot(fwd) > ahead {
                ahead = d.dot(fwd);
                side = d.dot(right);
            }
        }
        assert!(ahead > 0.75, "the hand only reached {ahead:.2} m ahead");
        assert!(side < 0.35, "the hand stayed {side:.2} m out to the right");
    }

    /// A cut with sword and shield is made on a nearly straight arm: through the swing the hand is most of the
    /// arm's length from the shoulder (the elbow open), not tucked in. The same for the small grafting body with
    /// its weak nano-matter forearm.
    #[test]
    fn the_cut_straightens_the_arm() {
        for small in [false, true] {
            cut_on_a_straight_arm(small);
        }
    }
    fn cut_on_a_straight_arm(small: bool) {
        use crate::math::V3;
        let mut sim = Sim::new(Cfg {
            mobs: 0,
            foe: "none".into(),
            ..Cfg::default()
        });
        if small {
            sim.start_body(0);
        }
        let north = V3::new(0.0, 0.0, -1.0);
        let mut open: Vec<f64> = Vec::new();
        let (mut bend, mut raised) = (Vec::new(), Vec::new());
        for k in 0..600 {
            let p = sim.f().pos;
            sim.steer(V3::ZERO, p.add_scaled(north, 4.0), false, false, None, None);
            if k == 120 || k == 300 {
                sim.use_skill("attack");
            }
            sim.step();
            sim.events.clear();
            let f = sim.f();
            if !["windup", "swing"].contains(&f.mode) {
                continue;
            }
            let tag = if f.mode == "swing" { 1.0 } else { 0.0 };
            // the arm's own length (a body of another size: crate::graft)
            let sz = sim.sizes(0);
            let (ul, fl) = (0.47 * sz.uarm[1], 0.6 * sz.farm[1]);
            let sh = sim.parts[f.parts.get("uarmR").unwrap()].p;
            let fp = &sim.parts[f.parts.get("farmR").unwrap()];
            let hand = fp.p + V3::new(0.0, -fl, 0.0).apply_quaternion(fp.q);
            let o = hand.distance_to(sh) / (ul + fl);
            if tag > 0.0 && f.t >= 0.06 {
                open.push(o);
                // the wrist: the blade against the line of the forearm (degrees)
                let fore = V3::new(0.0, -1.0, 0.0).apply_quaternion(fp.q);
                let blade = V3::new(0.0, 0.0, 1.0).apply_quaternion(sim.crew[0].s.q);
                bend.push(fore.dot(blade).clamp(-1.0, 1.0).acos().to_degrees());
            }
            if tag == 0.0 {
                // how high above the shoulder the hand is raised, against the body's size
                raised.push((hand.y - sh.y) / sz.body);
            }
        }
        assert!(!open.is_empty(), "no cut");
        let mean = open.iter().sum::<f64>() / open.len() as f64;
        // 0.89 of the arm's length is an elbow at 125 degrees; 0.97 about 155
        let low = open.iter().copied().fold(1.0, f64::min);
        let wrist = bend.iter().sum::<f64>() / bend.len() as f64;
        let top = raised.iter().copied().fold(-9.0, f64::max);
        eprintln!("small {small}: arm {mean:.2} (least {low:.2}), wrist bent {wrist:.0} deg, hand raised {top:.2} m over the shoulder");
        assert!(wrist < 25.0, "small {small}: the wrist bends {wrist:.0} degrees through the cut");
        assert!(top > 0.4, "small {small}: the sword is only raised {top:.2} m over the shoulder");
        assert!(mean > 0.94 && low > 0.7, "small {small}: the elbow stays bent: mean {mean:.2}, least {low:.2}");
    }

    /// The sword hand never goes into the shield: standing in guard (the blade on either side), cutting across both
    /// ways and overhead, thrusting, holding the shield up, and running between them.
    #[test]
    fn the_sword_hand_keeps_out_of_the_shield() {
        use crate::math::V3;
        let mut sim = Sim::new(Cfg {
            mobs: 0,
            foe: "none".into(),
            ..Cfg::default()
        });
        let north = V3::new(0.0, 0.0, -1.0);
        let (mut steps, mut inside, mut blade_in, mut modes) = (0, Vec::new(), 0, Vec::new());
        for k in 0..(14 * 120) {
            let t = k as f64 / 120.0;
            let run = (9.0..10.5).contains(&t) || (11.5..12.5).contains(&t);
            let block = (7.5..8.8).contains(&t);
            let wish = if run { V3::new(1.0, 0.0, 0.0) } else { V3::ZERO };
            let p = sim.f().pos;
            sim.steer(
                wish,
                p.add_scaled(if run { wish } else { north }, 4.0),
                block,
                false,
                None,
                None,
            );
            match k {
                120 | 300 | 900 | 1440 => sim.use_skill("attack"),
                480 => {
                    sim.f_mut().stroke = Some("down");
                    sim.use_skill("attack");
                }
                660 => {
                    sim.f_mut().stroke = None;
                    sim.use_skill("thrust");
                }
                _ => {}
            }
            sim.step();
            sim.events.clear();
            let f = sim.f();
            if !f.up || f.rise < 1.0 {
                continue;
            }
            steps += 1;
            let pts = sim.blade_points();
            let sh = &f.sh;
            let inv = sh.q.invert();
            let local = |p: V3| (p - sh.p).apply_quaternion(inv);
            let into = |p: V3| {
                let l = local(p);
                l.x.abs() < 0.42 && l.y.abs() < 0.6 && l.z.abs() < 0.05
            };
            if into(pts[0]) {
                inside.push((k, f.mode));
            }
            if pts.iter().any(|&p| into(p)) {
                blade_in += 1;
            }
            if modes.last() != Some(&f.mode) {
                modes.push(f.mode);
            }
        }
        assert!(
            modes.contains(&"swing") && modes.contains(&"thrust") && modes.contains(&"guard"),
            "{modes:?}"
        );
        assert!(
            inside.is_empty(),
            "the hand went into the shield at {inside:?} ({steps} steps)"
        );
        assert!(
            blade_in * 50 < steps,
            "the blade crossed the shield in {blade_in} of {steps} steps"
        );
    }
}
