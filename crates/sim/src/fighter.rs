//! The fighter (src/fighter.js). You give the intent (move, aim, attack); it works out how to carry that out when
//! something gets in the way.
//!
//! PHASE-2 STUB, owned by the fighter agent (fighter.js, arms.js, plasma, mines.js). What is here: the full state
//! (Fighter, Shield, Sword, Crew), the constants, and `make_fighter` building the real bodies (root capsule, shield and
//! sword), so the sim runs and contacts work. Everything that moves the fighter (steer, use_skill, step_fighter,
//! pose_fighter, the shield, falling) is a no-op until ported. The short rules other files call (blocking, shocked,
//! spring_off) are ported already.
use std::f64::consts::PI;

use rapier3d::prelude::*;

use crate::core::{GROUP, Named, Owner, PartId, groups};
use crate::gait::{Gait, Legs};
use crate::math::{Q4, V3, Z, clamp, yaw_dir};
use crate::sim::Sim;
use crate::voxels::Grid;

pub const FIGHTER_KG: f64 = 105.0;
pub const STAND: f64 = 1.05;
/// gravity on the fighter's body (m/s²): heavier than the world's, so steps land firmly
pub const G: f64 = 28.0;
pub const REACH: f64 = 1.9;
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
    plant: |v| clamp(0.66 - 0.048 * v, 0.34, 0.62),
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
};

// The shape of a strike: draw back, gather for a beat, then speed builds all the way into the target and dies just
// past it.
pub const DRAW: f64 = 0.16;
pub const GATHER: f64 = 0.1;
pub const SLOW: f64 = 5.0;
pub const FAST: f64 = 24.0;
pub const BRAKE: f64 = 330.0;
pub const SETTLE: f64 = 0.13;
/// how much space a sword needs in front of the fighter to swing properly
pub const ROOM: f64 = 1.35;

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

/// A skill asked for and waiting for the fighter to be ready. Filled in by the fighter agent.
#[derive(Clone, Debug)]
pub struct Queued {
    pub skill: &'static str,
}

/// A limb coming at the fighter (foresee). Filled in by the fighter agent.
#[derive(Clone, Debug, Default)]
pub struct Threat {}

/// The loaded beam (arms.js `F.beam`). Filled in by the fighter agent.
#[derive(Clone, Debug, Default)]
pub struct Beam {
    pub n: u32,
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
    /// ragdoll bodies by part name, while fallen
    pub limbs: Named,
    pub parts: Named,
    pub joints: Vec<ImpulseJointHandle>,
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
}

/// One member of the crew (JS `{ i, F, S }`), plus the root's speed before the physics step (JS `c.before`).
#[derive(Clone, Debug)]
pub struct Crew {
    pub i: usize,
    pub f: Fighter,
    pub s: Sword,
    pub before: V3,
}

// STAND-IN until voxels.rs lands its model builders: the fighter's cube shapes by part name.
fn fighter_grids() -> Vec<(&'static str, Grid)> {
    Vec::new()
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
            limbs: Named::default(),
            parts: Named::default(),
            joints: Vec::new(),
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
        };
        let mut parts = Named::default();
        for (k, g) in fighter_grids() {
            let p = self.parts.make(g, Owner::F, k);
            self.parts[p].fi = Some(i);
            parts.insert(k, p);
            self.parts.add(p);
        }
        let m = if arm == "sword" {
            self.cfg.sword_mass
        } else {
            crate::arms::arm(arm).mass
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
        let (com, d) = self.sword_target();
        let w = self.who;
        let s = &mut self.crew[w].s;
        s.p = com;
        s.q = Q4::from_unit_vectors(Z, d);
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
    /// under the mouse (hip weapons). STUB: until fighter.rs is ported it only records what was asked.
    #[allow(clippy::too_many_arguments)]
    pub fn steer(&mut self, wish: V3, aim: V3, block: bool, holding: bool, mark: Option<PartId>, point: Option<V3>) {
        let f = self.f_mut();
        f.wish = wish;
        f.aim = aim;
        f.block = block && crate::arms::arm(f.arm).skills.contains(&"block");
        f.holding = holding;
        f.mark = mark;
        f.point = point;
    }
    /// A skill asked for: attack | block | thrust | slam | bash | dodge | jump (JS `use`). STUB: no-op.
    pub fn use_skill(&mut self, _skill: &str) {}
    /// Where to aim a blow at a part (JS spotOn). STUB: the middle of its cubes.
    pub fn spot_on(&self, p: PartId) -> V3 {
        self.parts[p].mid()
    }
    /// Where the weapon wants to be: its middle and its direction. STUB: held out in front at chest height.
    pub fn sword_target(&self) -> (V3, V3) {
        let f = self.f();
        let d = yaw_dir(f.facing);
        (f.pos.set_y(1.1 + f.air).add_scaled(d, 0.5), d)
    }
    /// STUB: no-op.
    pub fn move_shield(&mut self, _dt: f64) {}
    /// One step of the bound fighter, before the physics. STUB: no-op.
    pub fn step_fighter(&mut self) {}
    /// The bound fighter's parts placed from its bodies, after the physics. STUB: no-op.
    pub fn pose_fighter(&mut self) {}
    /// STUB: no-op.
    pub fn fall(&mut self) {}

    pub fn blocking(&self) -> bool {
        let f = self.f();
        f.block && f.up && ["guard", "recover", "windup", "raise"].contains(&f.mode)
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
}
