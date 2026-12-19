//! The monster (src/monster.js): one heavy body held up by two legs, and limbs that are chains of real bodies moved by
//! muscles.
//!
//! Ported in full: making the giant and its limbs (`make_monster`), respawning (`respawn_monster`), the attacks
//! (`strike`), stepping (`step_monster`: balance, staggers and knockdowns, walking and finding its way, each move's
//! phases), the choice of answer (`choose`), where each limb wants to be (`limb_pose`), the muscles (`move_limb`), the
//! slack joints (`slack`), the limbs meeting the ground while down (`limb_ground`), the pose of body and head
//! (`pose_monster`), dying (`kill_monster`, `loosen`), and the small questions others ask (`acting`, `menacing`).
use std::f64::consts::PI;

use rapier3d::prelude::*;

use crate::core::{DT, GROUP, LimbId, Owner, PartId, groups};
use crate::gait::{Foot, Gait, Legs};
use crate::math::{
    Q4, UP, V3, Z, aim_q, approach, clamp, ease, knee, lerp, limit, turn_x, wrap, yaw_dir, yaw_dir_y, yaw_of, yaw_q,
};
use crate::ragdoll::{self, Parent, range_of};
use crate::sim::Sim;
use crate::voxels::{Grid, V, monster_grids};

pub const LIFE: f64 = 200.0;
/// the cube shapes are drawn at half this size
pub const K: f64 = 2.0;
pub const HIP: f64 = 1.72 * K;
pub const HULL_KG: f64 = 1440.0;
pub const HULL_I: f64 = 3120.0;
pub const LEGS: Legs = Legs {
    stride: |v| 3.0 + 0.62 * v,
    plant: |v| clamp(0.64 - 0.025 * v, 0.5, 0.62),
    lift: |v| 0.4 + 0.12 * v,
    width: 0.46 * K,
    narrow: 0.3 * K,
    start: 0.7,
    full: 2.6,
    reach: 2.4,
    loose: 0.75,
    quick: 0.36,
    toe: 0.75,
    heel: 0.3,
    ball: 0.85,
    back: 0.5,
    sole: 0.36,
    drive: 0.0,
};
pub const CLAW_GO: f64 = 0.28;
/// how fast it can shuffle round to face something. A runner close by is quicker
pub const TURN: f64 = 0.85;
/// room the giant keeps around its middle when finding its way: doors under 2 * GIANT_R + 1 m (4.2) are too narrow
pub const GIANT_R: f64 = 1.6;

/// One limb: a chain of segments (parts with bodies, joined by spherical joints).
#[derive(Clone, Debug)]
pub struct Limb {
    pub kind: &'static str,
    /// 1 left, -1 right, 0 the tail
    pub side: i32,
    pub anchor: V3,
    /// the segments still on the chain
    pub segs: Vec<PartId>,
    /// every segment it was born with
    pub all: Vec<PartId>,
    pub numb: f64,
    pub spread: f64,
    /// what a player calls it: claw | tail | wing | leg
    pub name: &'static str,
    pub al: f64,
    pub lw: f64,
    pub jolt: f64,
    /// the broken-off piece of body the first segment now hangs from (arms.js shatter sets it; JS `L.home`)
    pub home: Option<PartId>,
    /// the first segment hangs from nothing any more (arms.js shatter sets it; JS `L.adrift`)
    pub adrift: bool,
    /// where each segment's middle was wanted last step, by index in `all` (JS `s.want` on the segment)
    pub want: Vec<Option<V3>>,
}

/// A move under way: which limb, which way round, and how far along.
#[derive(Clone, Debug)]
pub struct Act {
    pub kind: &'static str,
    pub side: i32,
    pub limb: LimbId,
    /// which way the limb travels around the body
    pub dir: f64,
    /// cock | go | end
    pub phase: &'static str,
    pub t: f64,
    pub spun: f64,
    pub eta: f64,
    /// a fast answer to something coming down on it (tail or wing)
    pub quick: bool,
}

/// A left and right limb (JS objects keyed 1 and -1).
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub l: LimbId,
    pub r: LimbId,
}
impl Pair {
    pub fn get(&self, side: i32) -> LimbId {
        if side > 0 { self.l } else { self.r }
    }
}

/// The giant's state (JS `M`).
#[derive(Clone, Debug)]
pub struct Monster {
    pub alive: bool,
    pub yaw: f64,
    pub act: Option<Act>,
    pub rest: f64,
    pub daze: f64,
    pub stun: f64,
    pub down: f64,
    pub soft: f64,
    pub look: f64,
    pub nod: f64,
    pub lean: f64,
    pub speed: f64,
    pub legs: u32,
    pub pos: V3,
    pub q: Q4,
    /// `move` of the JS
    pub mov: V3,
    pub limbs: Vec<Limb>,
    /// the last attack it chose, so the next one differs (JS `lastFoe`)
    pub last_foe: Option<&'static str>,
    /// the fighter's leap it last answered (JS -1 at first: None)
    pub answered: Option<u32>,
    pub hp: f64,
    pub full: f64,
    pub give: f64,
    pub rise: f64,
    pub behind: f64,
    pub weighed: bool,
    pub root: RigidBodyHandle,
    pub body: PartId,
    pub head: PartId,
    pub tail: Option<LimbId>,
    pub leg: Option<Pair>,
    pub arm: Option<Pair>,
    pub wing: Option<Pair>,
    pub gait: Gait,
    /// the root's speed before the physics step
    pub was: Option<V3>,
    /// the crew member it hunts (Sim::foe_of)
    pub foe: Option<usize>,
}

impl Default for Monster {
    fn default() -> Self {
        Monster {
            alive: false,
            yaw: 0.0,
            act: None,
            rest: 1.0,
            daze: 0.0,
            stun: 0.0,
            down: 0.0,
            soft: 1.0,
            look: 0.0,
            nod: 0.0,
            lean: 0.0,
            speed: 0.0,
            legs: 2,
            pos: V3::ZERO,
            q: Q4::IDENTITY,
            mov: V3::ZERO,
            limbs: Vec::new(),
            last_foe: None,
            answered: None,
            hp: LIFE,
            full: LIFE,
            give: 1.0,
            rise: 0.0,
            behind: 0.0,
            weighed: false,
            root: RigidBodyHandle::invalid(),
            body: PartId::default(),
            head: PartId::default(),
            tail: None,
            leg: None,
            arm: None,
            wing: None,
            gait: Gait::new(LEGS, V3::ZERO, 0.0),
            was: None,
            foe: None,
        }
    }
}

impl Monster {
    /// The gait's feet by side (JS `m.feet[1]`, `m.feet[-1]`).
    pub fn foot(&self, side: i32) -> &Foot {
        &self.gait.feet[if side > 0 { 0 } else { 1 }]
    }
}

/// The kinds of attack and answer by name, as `&'static str` (cfg.foe is a String). A name the JS would not know
/// behaves as an arm move there, so it does here.
fn kind_named(s: &str) -> &'static str {
    match s {
        "any" => "any",
        "none" => "none",
        "guard" => "guard",
        "tail" => "tail",
        "claw" => "claw",
        "wing" => "wing",
        "leg" => "leg",
        "swat" => "swat",
        _ => "other",
    }
}

/// JS Math.sign as a side: 1, -1, or 0 (which strike() reads as "pick one").
fn sign(x: f64) -> i32 {
    if x > 0.0 {
        1
    } else if x < 0.0 {
        -1
    } else {
        0
    }
}

impl Sim {
    /// Sweeps away the old giant, whole or in pieces, and stands a fresh one up at a fair distance.
    pub fn respawn_monster(&mut self) {
        self.arms.hang = None;
        self.arms.finish = None;
        self.arms.bolts.clear();
        for id in self.parts.ids() {
            let p = &mut self.parts[id];
            if p.owner != Owner::F && p.z.is_none() {
                if let Some(col) = p.col {
                    self.by_col.remove(&col);
                }
                if let Some(rb) = p.rb {
                    self.world.remove_body(rb);
                }
                p.rb = None;
                p.col = None;
                self.parts.delete(id);
            }
        }
        self.world.remove_body(self.monster.root);
        for c in &mut self.crew {
            let f = &mut c.f;
            f.mark = None;
            f.coming = None;
            f.threat = None;
            f.plan = None;
            f.clash = None;
            f.seen = 0.0;
            f.contact = 0.0;
        }
        let (fpos, facing) = (self.f().pos, self.f().facing);
        let mut at = V3::ZERO;
        let d = fpos.set_y(0.0);
        if self.map.is_some() {
            let s = self.giant_spot(); // in the ship it comes in from one of its own spots, never through a wall
            at = V3::new(s.x, 0.0, s.z);
        } else {
            if d.length() < 7.0 {
                at = fpos.set_y(0.0).add_scaled(yaw_dir(facing), 8.0);
            }
            if at.length() > 14.0 {
                at = fpos.set_y(0.0).add_scaled(d.normalize(), -8.0);
            }
        }
        self.make_monster(at, yaw_of(fpos - at));
        self.pose_monster();
        for id in self.parts.ids() {
            if self.parts[id].owner == Owner::M {
                self.parts[id].save();
            }
        }
        self.log.down = false;
        self.log.severed.clear();
        self.emit("arrive", ev!["p" => at]);
    }

    /// A new giant standing at spot, facing yaw: the hull, body and head, then each limb as a chain of bodies placed in
    /// its pose and joined to the one before.
    pub fn make_monster(&mut self, spot: V3, yaw: f64) {
        let g = monster_grids();
        let q = yaw_q(yaw);
        let root = self.world.insert_body(
            RigidBodyBuilder::dynamic()
                .pose(Pose::from_parts(
                    Vector::new(spot.x as f32, HIP as f32, spot.z as f32),
                    q.r(),
                ))
                .can_sleep(false)
                .additional_mass_properties(MassProperties::new(
                    Vector::new(0.0, 0.3, 0.0),
                    HULL_KG as f32,
                    Vector::new(HULL_I as f32, (HULL_I * 0.6) as f32, HULL_I as f32),
                )),
        );
        let hits = GROUP::GROUND | GROUP::FIGHTER | GROUP::DEBRIS | GROUP::RAG | GROUP::MOB;
        for (hx, hy, hz, y, z) in [
            (0.32, 0.4, 0.28, 0.12, 0.02),
            (0.42, 0.35, 0.28, 0.85, 0.2),
            (0.28, 0.4, 0.42, 1.75, 0.55),
        ] {
            self.world.insert_collider(
                ColliderBuilder::cuboid((hx * K) as f32, (hy * K) as f32, (hz * K) as f32)
                    .translation(Vector::new(0.0, (y * K) as f32, (z * K) as f32))
                    .density(0.0)
                    .friction(0.4)
                    .collision_groups(groups(GROUP::MONSTER, hits)),
                Some(root),
            );
        }
        let body = self.parts.make(g.body, Owner::M, "body");
        self.parts.add(body);
        let head = self.parts.make(g.head, Owner::M, "head");
        self.parts.add(head);
        let life = self.cfg.life;
        let pos = V3::new(spot.x, HIP, spot.z);
        self.monster = Monster {
            alive: true,
            yaw,
            pos,
            q,
            hp: LIFE * life,
            full: LIFE * life,
            root,
            body,
            head,
            ..Monster::default()
        };
        let tail = self.add_limb("tail", 0, g.tail, V3::new(0.0, -0.02, -0.3) * K);
        let pair = |s: &mut Sim, kind: &'static str, l: Vec<Grid>, r: Vec<Grid>, x: f64, y: f64, z: f64| Pair {
            l: s.add_limb(kind, 1, l, V3::new(x, y, z) * K),
            r: s.add_limb(kind, -1, r, V3::new(-x, y, z) * K),
        };
        let leg = pair(self, "leg", g.leg_l, g.leg_r, 0.36, -0.06, 0.0);
        let arm = pair(self, "arm", g.arm_l, g.arm_r, 0.52, 0.86, 0.24);
        let wing = pair(self, "wing", g.wing_l, g.wing_r, 0.24, 0.92, -0.12);
        let m = &mut self.monster;
        m.tail = Some(tail);
        m.leg = Some(leg);
        m.arm = Some(arm);
        m.wing = Some(wing);
        m.gait = Gait::new(LEGS, pos, yaw);
        for li in 0..self.monster.limbs.len() {
            let (anchor, kind) = (self.monster.limbs[li].anchor, self.monster.limbs[li].kind);
            let mut at = anchor.apply_quaternion(q) + pos;
            let mut prev: Option<PartId> = None;
            let pose = self.limb_pose(li);
            for (i, (dir, up)) in pose.into_iter().enumerate() {
                let p = self.monster.limbs[li].segs[i];
                self.parts[p].place(at, aim_q(dir, up));
                let base = prev.map_or(q, |x| self.parts[x].q);
                self.parts[p].rest = base.invert().multiply(self.parts[p].q);
                let hits = GROUP::FIGHTER | GROUP::RAG | GROUP::MOB | if kind == "tail" { GROUP::GROUND } else { 0 };
                let rb = self.body_for(p, GROUP::LIMB, hits, None, None);
                self.parts[p].rb = Some(rb);
                let b = &mut self.world.bodies[rb];
                b.set_gravity_scale(0.0, true);
                b.set_angular_damping(1.5);
                let (a1, b1) = match prev {
                    Some(x) => (
                        V3::new(0.0, 0.0, self.parts[x].len),
                        self.parts[x].rb.expect("limb segment body"),
                    ),
                    None => (anchor, root),
                };
                let joint = SphericalJointBuilder::new()
                    .local_anchor1(a1.r())
                    .local_anchor2(Vector::ZERO);
                self.parts[p].joint = Some(self.world.insert_impulse_joint(b1, rb, joint));
                at = at.add_scaled(dir, self.parts[p].len);
                prev = Some(p);
            }
        }
    }
    /// One limb's segments as parts (not yet with bodies), joined in a chain (JS `limb` inside makeMonster).
    fn add_limb(&mut self, kind: &'static str, side: i32, grids: Vec<Grid>, anchor: V3) -> LimbId {
        let li = self.monster.limbs.len();
        let mut segs = Vec::new();
        let mut prev: Option<PartId> = None;
        for grid in grids {
            let nz = grid.nz;
            let mut full = vec![0usize; nz];
            grid.each(|_, _, z, _, _| full[z] += 1);
            let p = self.parts.make(grid, Owner::M, "limb");
            self.parts.add(p);
            let part = &mut self.parts[p];
            part.limb = Some(li);
            part.len = nz as f64 * V;
            part.attached = true;
            part.full = full;
            part.prev = prev;
            if let Some(x) = prev {
                self.parts[x].next = Some(p);
            }
            prev = Some(p);
            segs.push(p);
        }
        let n = segs.len();
        self.monster.limbs.push(Limb {
            kind,
            side,
            anchor,
            all: segs.clone(),
            segs,
            numb: 0.0,
            spread: 0.0,
            name: if kind == "arm" { "claw" } else { kind },
            al: 0.0,
            lw: 0.0,
            jolt: 0.0,
            home: None,
            adrift: false,
            want: vec![None; n],
        });
        li
    }

    /// kind: tail | claw | wing | leg | swat | guard. side 0 picks one at random. Returns false if that limb is gone.
    pub fn strike(&mut self, kind: &'static str, side: i32) -> bool {
        {
            let m = &self.monster;
            if !m.alive || m.stun > 0.0 || m.down > 0.0 || m.act.is_some() {
                return false;
            }
        }
        let mut side = if side != 0 {
            side
        } else if self.random() < 0.5 {
            1
        } else {
            -1
        };
        let m = &self.monster;
        let parts = &self.parts;
        let has = |l: LimbId| {
            let limb = &m.limbs[l];
            limb.segs.first().is_some_and(|&s| parts[s].attached) && limb.all.get(1).is_some_and(|&s| parts[s].attached)
        };
        let mut limb = m.tail.expect("giant without a tail");
        if kind != "tail" {
            let set = if kind == "wing" || kind == "guard" {
                m.wing
            } else if kind == "leg" {
                m.leg
            } else {
                m.arm
            }
            .expect("giant without its limbs");
            limb = set.get(side);
            if !has(limb) {
                if kind == "guard" {
                    return false;
                }
                side = -side;
                limb = set.get(side);
            }
        }
        if !has(limb) || (kind == "leg" && m.legs < 2) {
            return false;
        }
        self.monster.act = Some(Act {
            kind,
            side,
            limb,
            dir: if kind == "tail" { side } else { -side } as f64, // which way the limb travels around the body
            phase: "cock",
            t: 0.0,
            spun: 0.0,
            eta: -1.0,
            quick: false,
        });
        true
    }

    /// One step of the giant, before the physics.
    pub fn step_monster(&mut self) {
        self.slack();
        let root = self.monster.root;
        let (t, r) = {
            let b = &self.world.bodies[root];
            (V3::from(b.translation()), Q4::from(b.rotation()))
        };
        self.monster.pos = t;
        self.monster.q = r;
        if !self.monster.alive {
            return;
        }
        let c_poise = self.cfg.poise;
        let c_speed = self.cfg.speed;
        let foe = kind_named(&self.cfg.foe);
        let (v, w) = {
            let b = &self.world.bodies[root];
            (V3::from(b.linvel()), V3::from(b.angvel()))
        };
        let m = &mut self.monster;
        let up = UP.apply_quaternion(m.q);
        let fl = Z.apply_quaternion(m.q);
        if fl.x.hypot(fl.z) > 0.2 {
            m.yaw = yaw_of(fl);
        }
        m.speed = v.x.hypot(v.z);
        self.log.pushed = self.log.pushed.max(m.pos.x.hypot(m.pos.z));
        self.log.tilt = self.log.tilt.max(up.angle_to(UP));
        let (fpos, fair) = {
            let f = &self.crew[self.who].f;
            (f.pos, f.air)
        };
        let to = (fpos - m.pos).set_y(0.0);
        let dist = to.length();
        let face = wrap(yaw_of(to) - m.yaw);
        let toward = to.normalize();
        let leg_pair = m.leg.expect("giant without legs");
        let has_leg = |m: &Monster, parts: &crate::core::Parts, s: i32| {
            let l = &m.limbs[leg_pair.get(s)];
            parts[l.all[0]].attached && parts[l.all[1]].attached
        };
        let legs = has_leg(m, &self.parts, 1) as u32 + has_leg(m, &self.parts, -1) as u32;
        if legs < m.legs {
            m.legs = legs;
            m.daze += 2.0;
        }
        if legs == 0 {
            return self.kill_monster();
        }
        m.daze *= (-DT / 0.55).exp();
        m.give = 1.0 + (m.give - 1.0) * (-DT / 0.45).exp();
        m.behind = if face.abs() > 2.1 && dist < 6.5 {
            m.behind + DT
        } else {
            0.0
        };
        m.stun -= DT;
        m.rest -= DT;
        let mut want = 0.0;
        let mut acc = 10.0;
        let mut push = 14.0;
        let mut lean = 0.04;
        m.mov = V3::ZERO;
        // Enough force in a short time staggers it. A lot more knocks it over.
        if m.down <= 0.0 && m.rise <= 0.0 && (m.daze > 1.9 * c_poise || up.y < 0.55) {
            m.down = 2.6;
            m.act = None;
            m.daze = 0.0;
            self.log.toppled += 1;
            let p = m.pos;
            self.emit("topple", ev!["p" => p]);
            self.limb_ground(true);
        } else if m.daze > 0.8 * c_poise && m.stun <= 0.0 && m.down <= 0.0 {
            m.stun = 0.85;
            m.act = None;
            self.log.stagger += 1;
            let p = m.pos;
            self.emit("stagger", ev!["p" => p]);
        }
        let m = &mut self.monster;
        m.rise -= DT;
        if m.rise > 0.0 && up.y > 0.9 {
            m.rise = m.rise.min(0.6);
        }
        if m.down > 0.0 {
            m.down -= DT;
            if m.down <= 0.0 {
                self.limb_ground(false);
                let m = &mut self.monster;
                m.rise = 2.0;
                m.give = 1.0;
                m.rest = 1.4;
                m.daze = 0.0;
                let width = m.gait.legs.width;
                m.gait.place(m.pos, m.yaw, width, 0.0);
            }
        }
        let m = &mut self.monster;
        let soft_goal = if m.down > 0.0 {
            0.0
        } else if m.stun > 0.0 {
            0.4
        } else {
            1.0
        };
        m.soft = if m.soft > soft_goal {
            soft_goal
        } else {
            approach(m.soft, soft_goal, DT * 1.3)
        };
        if m.down > 0.0 || m.stun > 0.0 {
            acc = 4.0;
        } else if m.act.is_none() {
            // in the ship, a fighter out of straight reach is walked to through the doors, and not attacked through a
            // wall
            let way = match &self.map {
                Some(map) if foe != "none" => Some(map.route(m.pos, fpos, GIANT_R, None)),
                _ => None,
            };
            match way {
                Some(way) if !way.direct => {
                    let go = (way.p - m.pos).set_y(0.0);
                    let turn = wrap(yaw_of(go) - m.yaw);
                    want = clamp(turn * 3.2, -TURN, TURN) * c_speed;
                    if go.length() > 1.0 && turn.abs() < 0.8 {
                        m.mov = go.normalize() * (3.9 * c_speed);
                    }
                    m.weighed = false;
                }
                _ => {
                    want = clamp(face * 3.2, -TURN, TURN) * c_speed * if m.weighed { 0.35 } else { 1.0 };
                    if dist > 4.4 && foe != "none" && face.abs() < 0.8 {
                        m.mov = toward * (3.9 * c_speed);
                    }
                    self.choose(dist, face);
                    let menacing = self.menacing();
                    self.monster.weighed = face.abs() > 0.75 && menacing && dist < 7.5; // caught flat-footed: it will not get round in time
                }
            }
        } else {
            let mut a = m.act.take().expect("an act under way");
            a.t += DT;
            let next = |a: &mut Act, p: &'static str| {
                a.phase = p;
                a.t = 0.0;
            };
            let mut done = false;
            if a.kind == "tail" {
                lean = 0.3;
                if a.phase == "cock" {
                    // the tell: a small turn the other way
                    want = -a.dir * 1.8;
                    acc = 30.0;
                    if a.t > if a.quick { 0.04 } else { 0.22 } {
                        next(&mut a, "go");
                    }
                } else if a.phase == "go" {
                    want = a.dir * if a.quick { 5.4 } else { 4.3 } * c_speed;
                    acc = if a.quick { 42.0 } else { 23.0 } * c_speed;
                    a.spun += w.y * DT * a.dir;
                    if a.spun > 3.7 || a.t > 2.4 {
                        next(&mut a, "end");
                    }
                } else {
                    acc = 16.0;
                    if a.t > 0.55 {
                        done = true;
                    }
                }
            } else if a.kind == "wing" {
                lean = if a.phase == "end" { 0.1 } else { 0.55 };
                let l = &mut m.limbs[a.limb];
                l.spread = approach(l.spread, if a.phase == "end" { 0.0 } else { 1.0 }, DT * 5.0);
                if a.phase == "cock" {
                    want = -a.dir * 1.9;
                    acc = 24.0;
                    if a.t > if a.quick { 0.1 } else { 0.3 } {
                        next(&mut a, "go");
                    }
                } else if a.phase == "go" {
                    want = a.dir * 4.7 * c_speed;
                    acc = 32.0 * c_speed;
                    if dist > 3.2 {
                        m.mov = toward * 3.0;
                    }
                    push = 30.0;
                    a.spun += w.y * DT * a.dir;
                    if a.spun > 2.5 || a.t > 1.5 {
                        next(&mut a, "end");
                    }
                } else {
                    acc = 18.0;
                    if a.t > 0.6 {
                        done = true;
                    }
                }
                a.eta = if a.phase == "cock" { 0.3 - a.t + 0.3 } else { -1.0 };
            } else if a.kind == "guard" {
                // an arm and a wing held out as a wall on the side something is coming from, feet set against it
                lean = 0.12;
                want = clamp(face * 3.0, -0.7, 0.7);
                let l = &mut m.limbs[a.limb];
                l.spread = approach(l.spread, if a.phase == "end" { 0.0 } else { 1.0 }, DT * 6.0);
                if a.phase == "cock" {
                    if a.t > 1.6 || face * (a.side as f64) < -0.1 || face.abs() > 2.5 || (a.t > 0.7 && !self.menacing())
                    {
                        next(&mut a, "end");
                    }
                } else if a.t > 0.3 {
                    done = true;
                }
            } else if a.kind == "leg" {
                // lift a leg into the way of what is coming down
                lean = -0.42;
                want = clamp(face * 4.0, -1.5, 1.5);
                acc = 20.0;
                if a.phase == "cock" {
                    if (a.t > 0.55 && fair < 0.1) || a.t > 1.3 || m.limbs[a.limb].numb > 0.0 {
                        next(&mut a, "end");
                    }
                } else if a.t > 0.35 {
                    done = true;
                }
            } else {
                // claw, swat
                let cock = if a.kind == "swat" { 0.2 } else { 0.42 / c_speed };
                let go = CLAW_GO / c_speed;
                want = clamp(face * 5.0, -1.1, 1.1) * c_speed;
                acc = 24.0;
                lean = if a.kind == "swat" {
                    0.1
                } else if a.phase == "cock" {
                    -0.12
                } else {
                    0.72
                };
                if a.phase == "cock" {
                    if a.t > cock {
                        next(&mut a, "go");
                    }
                } else if a.phase == "go" {
                    want = a.dir * 1.2;
                    if dist > 3.0 {
                        m.mov = toward * 5.0;
                        push = 45.0;
                    }
                    if a.t > go || m.limbs[a.limb].numb > 0.0 {
                        next(&mut a, "end");
                    }
                } else if a.t > 0.4 {
                    done = true;
                }
                a.eta = if a.phase == "cock" {
                    cock - a.t + go * 0.55
                } else if a.phase == "go" {
                    go * 0.55 - a.t
                } else {
                    -1.0
                };
            }
            if done {
                self.monster.rest = 0.45 + self.random() * 0.7;
            } else {
                self.monster.act = Some(a);
            }
        }
        let m = &mut self.monster;
        let acting = m.act.as_ref().map(|a| a.limb);
        for (i, l) in m.limbs.iter_mut().enumerate() {
            l.numb -= DT;
            if l.kind == "wing" && acting != Some(i) {
                l.spread = approach(l.spread, 0.0, DT * 3.0);
            }
        }

        // Legs hold the body up and level, with limited strength: a heavy enough blow wins.
        let k = m.soft * c_poise;
        let h = HIP
            - (2.0 - legs as f64) * 0.62 * K
            - if m.stun > 0.0 { 0.16 * K } else { 0.0 }
            - m.lean.max(0.0) * 0.5 * K
            - m.gait.go() * (0.22 - m.gait.mid() * 0.12)
            + (self.time * 1.5).sin() * 0.012 * K;
        m.lean += (lean - m.lean) * 0.09;
        if m.soft > 0.02 {
            let g_now = self.g_now;
            let fy = clamp(
                9.81 * g_now * (m.soft * 2.2).min(1.0) + (100.0 * (h - m.pos.y) - 14.0 * v.y) * k,
                0.0,
                9.81 * g_now + 24.0 * k,
            );
            let grip = (1.0 - m.daze * 0.9).max(0.12) / m.give.powi(2); // reeling feet do not grip
            let imp = limit(
                (m.mov - v).set_y(0.0) * ((9.0 * m.soft) / m.give.powi(2)),
                push * k * grip,
            )
            .set_y(fy)
                * (HULL_KG * DT);
            self.world.bodies[root].apply_impulse(imp.r(), true);
            let side = if legs == 2 {
                0.0
            } else if has_leg(m, &self.parts, 1) {
                0.22
            } else {
                -0.22
            };
            let goal = UP
                .add_scaled(yaw_dir(m.yaw), m.lean.tan())
                .add_scaled(yaw_dir(m.yaw + PI / 2.0), -side + m.gait.side() * 0.055)
                .normalize();
            let mut tq = limit(
                up.cross(goal) * (95.0 * k) - w.set_y(0.0) * (13.0 * m.soft.sqrt()),
                (62.0 * k) / m.give,
            );
            tq.y = ((approach(w.y, want, acc * DT) - w.y) / DT) * 0.6;
            self.world.bodies[root].apply_torque_impulse((tq * (HULL_I * DT)).r(), true);
        }
        let (pos, yaw) = (m.pos, m.yaw);
        let landed = m.gait.step(DT, pos, v, yaw, 0.46 * K, 0.06);
        for (i, l) in landed.into_iter().enumerate() {
            if l {
                let p = self.monster.gait.feet[i].p;
                self.emit("stomp", ev!["p" => p]);
            }
        }
        for l in 0..self.monster.limbs.len() {
            self.move_limb(l);
        }
    }

    /// Is there a move behind this limb, or is it just hanging there?
    pub fn acting(&self, l: LimbId) -> bool {
        self.monster
            .act
            .as_ref()
            .is_some_and(|a| a.limb == l || (a.kind == "guard" && a.side == self.monster.limbs[l].side))
    }
    pub fn menacing(&self) -> bool {
        [
            "windup", "swing", "crouch", "leap", "brace", "bash", "charge", "beam", "draw", "thrust",
        ]
        .contains(&self.f().mode)
    }
    /// Picks an answer to whatever the fighter is doing.
    pub fn choose(&mut self, dist: f64, face: f64) {
        let foe = kind_named(&self.cfg.foe);
        let (up, mode, ft, air, leap_id) = {
            let f = self.f();
            (f.up, f.mode, f.t, f.air, f.leap_id)
        };
        if foe == "none" || !up {
            return;
        }
        // It answers with what it has on that side. In front: anything. Beside it: an arm and a wing as a wall, if it
        // notices in time. Behind it: only the tail.
        let off = face.abs();
        let beside = off > 0.75 && off < 2.3;
        let behind = off >= 2.3;
        if beside
            && !self.monster.weighed
            && self.menacing()
            && dist < 7.5
            && (foe == "any" || foe == "guard")
            && (foe == "guard" || self.random() < 0.5)
            && self.strike("guard", sign(face))
        {
            self.monster.answered = Some(leap_id);
            let p = self.monster.pos;
            self.emit("guarded", ev!["p" => p]);
            return;
        }
        if foe == "guard" {
            return;
        }
        if behind
            && self.monster.behind > 0.9
            && self.monster.rest <= 0.0
            && air < 0.2
            && (foe == "any" || foe == "tail")
        {
            self.monster.behind = 0.0;
            self.strike("tail", sign(face));
            return;
        }
        if mode == "leap" && ft < 0.2 && self.monster.answered != Some(leap_id) && dist < 9.5 {
            // something is coming down on it: answer with a limb, quickly
            if self.f().answer.is_none() {
                let answer = if foe == "any" {
                    let bag: &[&'static str] = if behind {
                        &["tail", "none", "none"]
                    } else if beside {
                        &["tail", "wing", "none", "none"]
                    } else {
                        &["leg", "swat", "tail", "wing", "none"]
                    };
                    let n = if behind {
                        3.0
                    } else if beside {
                        4.0
                    } else {
                        5.0
                    };
                    bag[(self.random() * n) as usize]
                } else if foe == "claw" {
                    "swat"
                } else {
                    foe
                };
                self.f_mut().answer = Some(answer);
            }
            let answer = self.f().answer.expect("an answer");
            let fast = answer == "tail" || answer == "wing";
            if !fast && ft < 0.07 {
                return;
            }
            self.monster.answered = Some(leap_id);
            if self.strike(answer, 0)
                && fast
                && let Some(a) = &mut self.monster.act
            {
                a.quick = true;
            }
            self.f_mut().answer = None;
            return;
        }
        if mode == "leap" || air > 0.2 || foe == "leg" || foe == "swat" || self.monster.rest > 0.0 || face.abs() > 0.6 {
            return;
        }
        let mut k = foe;
        if k == "any" {
            let last = self.monster.last_foe;
            let bag: Vec<&'static str> = ["tail", "claw", "wing", "claw"]
                .into_iter()
                .filter(|&x| Some(x) != last)
                .collect();
            k = bag[(self.random() * bag.len() as f64) as usize];
        }
        let reach = match k {
            "tail" => Some(7.0),
            "claw" => Some(4.9),
            "wing" => Some(5.0),
            _ => None,
        };
        if reach.is_some_and(|r| dist < r) && self.strike(k, 0) {
            self.monster.last_foe = Some(k);
        }
    }

    /// Where each limb wants to be, as world directions for its segments: (dir, up) per segment.
    pub fn limb_pose(&self, l: LimbId) -> Vec<(V3, V3)> {
        let m = &self.monster;
        // before the first fighter is made, a stand-in in front (JS `this.F || { air: 0, pos: (0, 0, 5) }`)
        let (fair, fpos) = self
            .crew
            .get(self.who)
            .map_or((0.0, V3::new(0.0, 0.0, 5.0)), |c| (c.f.air, c.f.pos));
        let limb = &m.limbs[l];
        let a = m.act.as_ref().filter(|a| a.limb == l);
        let yq = yaw_q(m.yaw);
        let d = |x: f64, y: f64, z: f64| V3::new(x, y, z).normalize().apply_quaternion(yq);
        let base = limb.anchor.apply_quaternion(m.q) + m.pos;
        let s = limb.side as f64;
        let time = self.time;
        if limb.kind == "tail" {
            let mut yaw = m.yaw + PI;
            let mut y = base.y;
            let lead = match a {
                Some(a) if a.phase == "cock" => -a.dir * 0.16,
                Some(a) if a.phase == "go" => a.dir * 0.05,
                _ => 0.0,
            };
            return limb
                .all
                .iter()
                .enumerate()
                .map(|(i, &seg)| {
                    let i = i as f64;
                    let len = self.parts[seg].len;
                    yaw += (time * 1.3 - i * 0.7).sin() * 0.13 + lead;
                    let goal = if a.is_some_and(|a| a.phase != "end") {
                        1.12 + fair * 0.7
                    } else {
                        (2.7 - i * 0.4).max(0.8) + (time * 0.9 - i * 0.5).sin() * 0.04
                    };
                    let dir = yaw_dir_y(yaw, clamp((goal - y) / len, -0.9, 0.9)).normalize();
                    y += dir.y * len;
                    (dir, UP)
                })
                .collect();
        }
        if limb.kind == "wing" {
            let u = ease(limb.spread);
            let flap = (time * 1.7).sin() * 0.04;
            let mix = |p: [f64; 3], q: [f64; 3]| d(lerp(p[0], q[0], u), lerp(p[1], q[1], u), lerp(p[2], q[2], u));
            return vec![
                (
                    mix([s * 0.42, 0.62 + flap, -0.62], [s, -0.5, 0.1]),
                    d(0.0, 0.75 + u * 0.25, 0.6 * (1.0 - u)),
                ),
                (
                    mix([s * 0.1, -0.95, -0.34], [s * 0.6, -0.9, 0.35]),
                    d(s * 0.5 * (1.0 - u), 0.6 + u, -0.6 * (1.0 - u)),
                ),
            ];
        }
        let at = |th: f64, r: f64, y: f64| (yaw_dir(m.yaw + th) * r + m.pos).set_y(y);
        let to = clamp(wrap(yaw_of(fpos - m.pos) - m.yaw), -0.7, 0.7);
        let fwd = d(0.0, 0.0, 1.0);
        let (tip, pole, up1);
        if limb.kind == "leg" {
            pole = d(s * 0.16, 0.1, 1.0);
            up1 = Some(fwd);
            tip = match a {
                Some(a) if a.phase == "cock" => at(to * 0.9, 3.0, 2.6),
                _ => m.gait.ankle(m.foot(limb.side)),
            };
        } else {
            up1 = None;
            let swing = (m.foot(-limb.side).p - m.pos).dot(yaw_dir(m.yaw)) * 0.5;
            let mut t = at(
                s * 0.62,
                0.95 * K + clamp(swing, -0.7, 0.9),
                m.pos.y + 0.18 * K + clamp(swing, -0.4, 0.6) * 0.5 + (time * 1.9 + s).sin() * 0.03,
            );
            let mut p = d(s * 0.6, -0.4, -0.7);
            if let Some(g) = &m.act
                && g.kind == "guard"
                && g.side == limb.side
                && g.phase == "cock"
            {
                t = at(s * 1.25, 1.45 * K, m.pos.y + 0.75 * K);
                p = d(s * 0.3, -1.0, -0.3);
            }
            if let Some(a) = a
                && a.phase != "end"
            {
                let low = if a.kind == "swat" { fair + 1.2 } else { 1.15 };
                let high = if a.kind == "swat" { low + 1.2 } else { 5.4 };
                if a.phase == "cock" {
                    t = at(s * 1.5, 1.35 * K, high);
                } else {
                    let e = ease((a.t * self.cfg.speed) / CLAW_GO);
                    t = at(
                        lerp(s * 1.5, -s * 0.95 + to, e),
                        lerp(1.5 * K, 4.7, (e * 2.0).min(1.0)),
                        lerp(high, low, (e * 1.9).min(1.0)),
                    );
                }
                p = d(s, 0.1, -0.5);
            }
            tip = t;
            pole = p;
        }
        let (mid, end) = knee(
            base,
            tip,
            self.parts[limb.all[0]].len,
            self.parts[limb.all[1]].len,
            pole,
            None,
        );
        let d0 = (mid - base).normalize();
        let d1 = (end - mid).normalize();
        let mut out = vec![
            (d0, if limb.kind == "leg" { fwd } else { pole }),
            (d1, up1.unwrap_or(pole.negate())),
        ];
        if limb.kind == "leg" {
            let f = m.foot(limb.side);
            let kick = a.is_some_and(|a| a.phase == "cock");
            let yw = yaw_dir(if kick { m.yaw + to } else { f.yaw });
            let p = if kick { -0.7 } else { f.pitch };
            out.push(((yw * p.cos()).set_y(-p.sin()), (yw * p.sin()).set_y(p.cos())));
        }
        out
    }

    /// Muscles: pull each attached piece toward its place with limited force.
    pub fn move_limb(&mut self, l: LimbId) {
        let pose = self.limb_pose(l);
        let speed = self.cfg.speed;
        let m = &mut self.monster;
        let limb = &mut m.limbs[l];
        let mut at = limb.anchor.apply_quaternion(m.q) + m.pos;
        let (wy, rv) = {
            let b = &self.world.bodies[m.root];
            (V3::from(b.angvel()).y, V3::from(b.linvel()))
        };
        let tail = limb.kind == "tail";
        let leg = limb.kind == "leg";
        let weak = if limb.numb > 0.0 { 0.06 } else { 1.0 } * (m.soft * m.soft).max(0.004);
        let kp = if tail { 70.0 } else { 520.0 } * weak;
        let kd = if tail { 9.0 } else { 34.0 } * weak.sqrt();
        let lim = if tail { 110.0 } else { 420.0 } * speed * weak.sqrt();
        for (i, &(dir, up)) in pose.iter().enumerate().take(limb.all.len()) {
            let s = &self.parts[limb.all[i]];
            let Some(rb) = s.rb.filter(|_| s.attached) else { break };
            let b = &mut self.world.bodies[rb];
            b.set_gravity_scale(if m.down > 0.0 { 1.0 } else { 0.0 }, true);
            let com = V3::from(b.center_of_mass());
            let vel = V3::from(b.linvel());
            let half = s.len * 0.5;
            let mid = at.add_scaled(dir, half);
            let mut vt = V3::ZERO;
            if tail {
                let r = mid - m.pos;
                vt = V3::new(wy * r.z, 0.0, -wy * r.x) + rv;
            } else {
                if let Some(was) = limb.want[i] {
                    vt = (mid - was) / DT;
                }
                vt = limit(vt, 30.0);
                limb.want[i] = Some(mid);
            }
            let seen = if tail {
                com
            } else {
                s.p.add_scaled(Z.apply_quaternion(s.q), half)
            };
            let f = limit((mid - seen) * kp + (vt - vel) * kd, lim) * (s.mass * DT);
            b.apply_impulse(f.r(), true);
            if !tail && !leg {
                self.world.bodies[m.root].apply_impulse_at_point((f * -0.5).r(), at.r(), true);
            }
            let b = &mut self.world.bodies[rb];
            if tail {
                if m.down <= 0.0 {
                    let u = UP.apply_quaternion(s.q);
                    let tq = u.cross(UP) * 60.0 - V3::from(b.angvel()) * 5.0;
                    b.apply_torque_impulse((tq * (s.inertia * DT)).r(), true);
                }
            } else if weak > 0.5 {
                // turn the piece to its pose
                let mut e = aim_q(dir, up).multiply(s.q.invert());
                if e.w < 0.0 {
                    e = Q4::new(-e.x, -e.y, -e.z, -e.w);
                }
                let ang = 2.0 * clamp(e.w, -1.0, 1.0).acos();
                let mut ax = V3::new(e.x, e.y, e.z);
                if ax.length_sq() > 1e-9 {
                    ax = ax.normalize();
                }
                let now = V3::from(b.angvel());
                b.set_angvel((now + (limit(ax * (ang * 22.0), 28.0) - now) * 0.12).r(), true);
            }
            at = at.add_scaled(dir, s.len);
        }
    }
    /// Wherever muscle is not in charge, joints still bend only the way they are built to.
    pub fn slack(&mut self) {
        let m = &self.monster;
        let parts = &self.parts;
        let bodies = &mut self.world.bodies;
        let home = if m.alive { Some(m.root) } else { parts[m.body].rb };
        let limp = !m.alive || m.soft < 0.75;
        for limb in &m.limbs {
            if !(limp || limb.numb > 0.0 || limb.all.iter().any(|&s| !parts[s].attached)) {
                continue;
            }
            for (i, &sid) in limb.all.iter().enumerate() {
                let s = &parts[sid];
                if s.joint.is_none() || s.rb.is_none() {
                    continue;
                }
                let up = match s.prev {
                    Some(p) if parts[p].rb.is_some() => Some(Parent::Part(&parts[p])),
                    _ if limb.adrift => None,
                    _ => match limb.home {
                        Some(h) => Some(Parent::Part(&parts[h])),
                        None => home.map(Parent::Body),
                    },
                };
                let up = match up {
                    None => continue,
                    Some(Parent::Part(p)) if p.rb.is_none() => continue,
                    Some(up) => up,
                };
                let (lo, hi) = range_of(limb.kind, i);
                let tone = if m.alive && s.attached { 14.0 } else { 2.0 };
                ragdoll::ease(bodies, up, s, s.rest, lo, hi, tone, 1.0);
            }
        }
    }
    /// While it is down its limbs lie on the ground; standing, only the tail meets it.
    pub fn limb_ground(&mut self, on: bool) {
        for limb in &self.monster.limbs {
            for &sid in &limb.all {
                let s = &mut self.parts[sid];
                if s.attached
                    && let Some(col) = s.col
                {
                    s.hits = GROUP::FIGHTER
                        | GROUP::RAG
                        | GROUP::MOB
                        | if on || limb.kind == "tail" { GROUP::GROUND } else { 0 };
                    self.world.colliders[col].set_collision_groups(groups(s.me, s.hits));
                }
            }
        }
    }

    /// The body and head placed on the hull, the head turned toward the fighter.
    pub fn pose_monster(&mut self) {
        if !self.monster.alive {
            return;
        }
        let rb = &self.world.bodies[self.monster.root];
        let p = V3::from(rb.translation());
        let q = Q4::from(rb.rotation());
        let fpos = self.f().pos;
        let m = &mut self.monster;
        if self.parts[m.body].on {
            self.parts[m.body].place(p, q);
        }
        if !self.parts[m.head].on {
            return;
        }
        let face = clamp(wrap(yaw_of(fpos - p) - m.yaw), -0.7, 0.7);
        let look = if m.down > 0.0 {
            0.0
        } else {
            match &m.act {
                Some(a) if a.kind == "tail" || a.kind == "wing" => a.dir * 0.6,
                _ => face,
            }
        };
        m.look += (look - m.look) * 0.06;
        let nod = if m.stun > 0.0 { 0.5 } else { 0.22 - m.lean * 0.5 };
        m.nod += (nod - m.nod) * 0.08;
        let (look, nod) = (m.look, m.nod);
        self.parts[m.head].place(
            V3::new(0.0, 1.12 * K, 0.3 * K).apply_quaternion(q) + p,
            q.multiply(yaw_q(look)).multiply(turn_x(nod)),
        );
    }

    pub fn kill_monster(&mut self) {
        if !self.monster.alive {
            return;
        }
        let m = &mut self.monster;
        m.alive = false;
        m.act = None;
        m.hp = 0.0;
        self.log.down = true;
        let rb = &self.world.bodies[m.root];
        let lv = V3::from(rb.linvel());
        let av = V3::from(rb.angvel());
        let (pos, root, body, head) = (m.pos, m.root, m.body, m.head);
        self.emit("down", ev!["p" => pos]);
        for p in [body, head] {
            if self.parts[p].on {
                let rb = self.body_for(
                    p,
                    GROUP::DEBRIS,
                    GROUP::GROUND | GROUP::FIGHTER | GROUP::DEBRIS | GROUP::RAG,
                    Some(lv),
                    Some(av),
                );
                self.parts[p].rb = Some(rb);
            }
        }
        for li in 0..self.monster.limbs.len() {
            let (s, anchor, all) = {
                let l = &self.monster.limbs[li];
                (l.all[0], l.anchor, l.all.clone())
            };
            let sp = &self.parts[s];
            if sp.attached
                && let Some(j) = sp.joint
                && sp.prev.is_none()
            {
                let srb = sp.rb.expect("limb segment body");
                self.world.remove_impulse_joint(j);
                self.parts[s].joint = None;
                // (the JS would fail here on a body with no body left; the limb then just hangs loose)
                if let Some(brb) = self.parts[body].rb {
                    let joint = SphericalJointBuilder::new()
                        .local_anchor1(anchor.r())
                        .local_anchor2(Vector::ZERO);
                    self.parts[s].joint = Some(self.world.insert_impulse_joint(brb, srb, joint));
                }
            }
            for x in all {
                if self.parts[x].attached {
                    self.loosen(x);
                }
            }
        }
        self.world.bodies[root].set_enabled(false);
    }
    /// Past the cut nothing obeys the monster, but it keeps its speed.
    pub fn loosen(&mut self, s: PartId) {
        let p = &mut self.parts[s];
        p.attached = false;
        p.me = GROUP::DEBRIS;
        p.hits = GROUP::GROUND | GROUP::FIGHTER | GROUP::RAG | GROUP::DEBRIS;
        p.twitch = 1.6;
        let (rb, col, me, hits) = (p.rb, p.col, p.me, p.hits);
        if let Some(rb) = rb {
            let b = &mut self.world.bodies[rb];
            b.set_gravity_scale(1.0, true);
            b.set_angular_damping(0.8);
        }
        if let Some(col) = col {
            self.world.colliders[col].set_collision_groups(groups(me, hits));
        }
    }
}
