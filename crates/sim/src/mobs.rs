//! The small robots (src/zombies.js): character sized, slow, half awake, and many. Each is built like the fighter and
//! is hurt by the same blows as the giant. Standing, a robot is one capsule that the physics pushes around, with cubes
//! posed on top. Knocked over or dead, it is a real ragdoll.
//!
//! Spawning, thinking (`think_mob`), grabs and swipes (`mob_hits`), the knockdown rule (`mobs_after`, KNOCK), ragdoll
//! and getting up, wounds, severed limbs, crawling, deaths (`kill_mob`), how each weapon reaches them (`blade_mobs`,
//! `pound_mobs`, `shot_mob`, `quake_mobs`, `finish_mobs`), pose.
use std::collections::BTreeMap;
use std::f64::consts::PI;

use rapier3d::prelude::*;

use crate::arms::{HARM, How, harm_of};
use crate::core::{DT, GROUP, MobId, Named, Owner, PartId, groups};
use crate::gait::{Gait, Legs};
use crate::math::{KneeMem, Q4, UP, V3, Z, clamp, follow, frame, knee, limit, turn_x, wrap, yaw_dir, yaw_of, yaw_q};
use crate::ragdoll::{self, Parent, SKELETON};
use crate::sim::Sim;
use crate::voxels::{Bounds, Grid, V, js_hypot, robot_grids};

pub const ROBOT_KG: f64 = 80.0;
pub const ROBOT_LIFE: f64 = 9.0;
/// a change of speed (m/s) in one step that takes a robot's feet away
pub const KNOCK: f64 = 2.4;
/// a lightning strike on a robot: life it takes, seconds it seizes the robot, and strikes before the robot's actuators
/// burn for good
pub const ZAP_HARM: f64 = 2.2;
pub const ZAP_JAM: f64 = 1.1;
pub const ZAP_WEAR: f64 = 5.0;
/// capsule middle when standing
const H: f64 = 0.88;
/// gravity on a standing robot (m/s²)
const G: f64 = 28.0;
/// room a robot keeps from walls and door frames when finding its way
pub const MOB_R: f64 = 0.45;
const LEGS: Legs = Legs {
    stride: |v| 0.75 + 0.45 * v,
    plant: |v| clamp(0.68 - 0.05 * v, 0.5, 0.66),
    lift: |v| 0.05 + 0.03 * v,
    width: 0.22,
    narrow: 0.15,
    start: 0.25,
    full: 1.3,
    reach: 0.7,
    loose: 0.25,
    quick: 0.32,
    toe: 0.45,
    heel: 0.2,
    ball: 0.24,
    back: 0.12,
    sole: 0.135,
    drive: 0.0,
};
/// What comes off with a part: an arm from the elbow down, a leg from the knee down.
pub(crate) fn chain(k: &str) -> Option<&'static [&'static str]> {
    Some(match k {
        "uarmL" => &["uarmL", "farmL"],
        "uarmR" => &["uarmR", "farmR"],
        "farmL" => &["farmL"],
        "farmR" => &["farmR"],
        "thighL" => &["thighL", "shinL", "footL"],
        "thighR" => &["thighR", "shinR", "footR"],
        "shinL" => &["shinL", "footL"],
        "shinR" => &["shinR", "footR"],
        "footL" => &["footL"],
        "footR" => &["footR"],
        _ => return None,
    })
}
/// JS LEG: /^(thigh|shin|foot)/
fn is_leg(k: &str) -> bool {
    k.starts_with("thigh") || k.starts_with("shin") || k.starts_with("foot")
}
fn turn_z(a: f64) -> Q4 {
    Q4::from_axis_angle(Z, a)
}
/// Three numbers from the dice, each in [-0.5, 0.5), drawn x then y then z as the JS did.
fn rand3(s: &mut Sim) -> V3 {
    let x = s.random() - 0.5;
    let y = s.random() - 0.5;
    let z = s.random() - 0.5;
    V3::new(x, y, z)
}

/// What one arm remembers between poses (JS `z.limbs[n]`): the elbow's side, and the upper and fore arm's turns.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArmMem {
    pub n: KneeMem,
    pub u: Option<Q4>,
    pub f: Option<Q4>,
}

/// One small robot (JS `z`).
#[derive(Clone, Debug)]
pub struct Mob {
    pub id: u32,
    pub alive: bool,
    pub pos: V3,
    pub yaw: f64,
    pub mode: &'static str,
    pub t: f64,
    pub hp: f64,
    pub parts: Named,
    /// the joints of its ragdoll, by the child part's name (JS jmap)
    pub jmap: Vec<(String, ImpulseJointHandle)>,
    /// where each part lay when it began to get up (JS from)
    pub from: BTreeMap<String, (V3, Q4)>,
    /// arm memory, left then right (JS limbs.L, limbs.R)
    pub limbs: [ArmMem; 2],
    pub rise: f64,
    pub rag: bool,
    pub crawl: bool,
    pub eye: f64,
    pub nod: f64,
    pub tw: f64,
    /// the lean, smoothed (JS ls)
    pub ls: Option<V3>,
    pub roll: f64,
    pub pace: f64,
    pub limp: f64,
    pub stall: f64,
    pub rest: f64,
    /// seconds a lightning strike keeps it seized (mode "jolt")
    pub jam: f64,
    /// lightning strikes taken: each one jams it longer, and past ZAP_WEAR its actuators are burnt for good
    pub wear: f64,
    /// the fighter's stamp of the blow that last struck it, so each blow strikes once (-1: none yet)
    pub hit_by: i32,
    pub grab: f64,
    pub seed: f64,
    pub jerk: f64,
    pub was: V3,
    /// whether this swipe has been judged yet
    pub swung: bool,
    /// the plane of the cut that ended it
    pub cut_n: Option<V3>,
    pub cut_o: Option<V3>,
    /// the capsule's body; once dead, an invalid handle (JS null)
    pub root: RigidBodyHandle,
    pub col: ColliderHandle,
    /// JS `z.ref`: a bare part (no cubes, not in sim.parts) standing for the capsule in `Sim::by_col`, so a contact
    /// with the capsule finds this robot through `part.z`
    pub stand_in: PartId,
    pub gait: Gait,
    /// the machine it guards (ship guard posts)
    pub guard: Option<String>,
    /// locked doors it is routed through
    pub keys: Option<Vec<String>>,
    /// the crew member it hunts (Sim::foe_of)
    pub foe: Option<usize>,
    /// what it is built of, part by part (Cfg::mixed_robots; None: the plain robot), and its rank
    pub kit: Option<crate::body::Body>,
    pub rank: &'static str,
    /// a cutter's laser (rank "cutter"; None on any other robot): crate::cutter
    pub laser: Option<crate::cutter::Laser>,
}

/// A robot's limb and frame lengths against the plain robot's (1 each, exactly, for the plain robot), from its kit.
#[derive(Clone, Copy, Debug)]
pub struct MobSizes {
    pub torso: f64,
    pub hips: f64,
    pub uarm: [f64; 2],
    pub farm: [f64; 2],
    pub thigh: [f64; 2],
    pub shin: [f64; 2],
    /// how hard its arms hit, against the plain robot's
    pub arm: f64,
}

impl MobSizes {
    pub const ONE: MobSizes = MobSizes { torso: 1.0, hips: 1.0, uarm: [1.0; 2], farm: [1.0; 2], thigh: [1.0; 2], shin: [1.0; 2], arm: 1.0 };
    /// An arm's reach against the plain one's (upper arm 0.47, forearm 0.6).
    pub fn reach(&self, si: usize) -> f64 {
        if self.uarm[si] == 1.0 && self.farm[si] == 1.0 { 1.0 } else { (0.47 * self.uarm[si] + 0.6 * self.farm[si]) / 1.07 }
    }
    /// The sizes of a robot built of this kit.
    pub fn of(b: &crate::body::Body, t: &crate::body::Tune) -> MobSizes {
        let l = |s: &str| b.slot_len(s);
        let st = |s: &str| b.slot(s).map_or(1.0, |i| b.strength(i, t));
        let plain = t.robot_strength * t.class_strength;
        MobSizes {
            torso: l("torso"),
            hips: l("pelvis"),
            uarm: [l("uarmL"), l("uarmR")],
            farm: [l("farmL"), l("farmR")],
            thigh: [l("thighL"), l("thighR")],
            shin: [l("shinL"), l("shinR")],
            arm: (st("uarmL") + st("farmL") + st("uarmR") + st("farmR")) / (4.0 * plain),
        }
    }
    /// The shorter leg against the plain one's (thigh 0.47, shin 0.5).
    pub fn leg(&self) -> f64 {
        let l = |i: usize| if self.thigh[i] == 1.0 && self.shin[i] == 1.0 { 1.0 } else { (0.47 * self.thigh[i] + 0.5 * self.shin[i]) / 0.97 };
        l(0).min(l(1))
    }
}

/// What is left of a robot for a while: its loose parts, and, for a whole body, its parts by name so it can go limp.
#[derive(Clone, Debug)]
pub struct Corpse {
    pub t: f64,
    pub parts: Vec<PartId>,
    /// when it began to sink into the floor
    pub sink: Option<f64>,
    /// JS `c.P`
    pub pp: Option<Named>,
}

/// What zombies.js kept on the sim. JS `sim.mobs` (the living list) is `live`; every robot ever made stays in `all`,
/// so a part's `z` (a MobId) can always be read.
#[derive(Clone, Debug, Default)]
pub struct Mobs {
    pub all: Vec<Mob>,
    pub live: Vec<MobId>,
    pub corpses: Vec<Corpse>,
    /// time until the next robot shambles in (JS mobWait)
    pub wait: f64,
    /// robots made so far (JS module-level `made`; kept per Sim, so two games in one process match)
    pub made: u32,
}

impl Mobs {
    pub fn get(&self, id: MobId) -> &Mob {
        &self.all[id.0 as usize]
    }
    pub fn get_mut(&mut self, id: MobId) -> &mut Mob {
        &mut self.all[id.0 as usize]
    }
    /// The robots in the list that are alive (JS `sim.mobs.filter(z => z.alive)`).
    pub fn alive(&self) -> impl Iterator<Item = &Mob> + '_ {
        self.live.iter().map(|&id| &self.all[id.0 as usize]).filter(|z| z.alive)
    }
}

/// How a blow reaches a robot (the JS `how` of hurtMob and killMob): kind cut | blunt | pierce, where, which way, the
/// cut's plane (cut only), the part it went into, and its size (0 when not given: each kind has its own default).
#[derive(Clone, Debug)]
pub struct MobHow {
    pub kind: &'static str,
    pub at: V3,
    pub dir: V3,
    pub n: Option<V3>,
    pub part: Option<PartId>,
    pub size: f64,
}
impl MobHow {
    pub fn new(kind: &'static str, at: V3, dir: V3, size: f64) -> MobHow {
        MobHow {
            kind,
            at,
            dir,
            n: None,
            part: None,
            size,
        }
    }
}

/// The plane of the giant's killing cut, as finishMobs gets it: from where, along e, its normal n, which side the
/// halves go, and its reach R.
/// A killing cut's plane: the weapons' own (src/arms.js), shared.
pub use crate::arms::Plane;

/// A robot coming in to swipe, as the fighter sees it (JS mobThreat's object; `seg.rb` is `rb`).
#[derive(Clone, Copy, Debug)]
pub struct MobThreat {
    pub t: f64,
    pub yaw: f64,
    pub h: f64,
    pub rb: RigidBodyHandle,
    pub name: &'static str,
    pub sg: f64,
}

/// Which pieces hold a joint: (sim, part name, the child's place) -> the piece (JS joinMob's `pick`).
type Pick<'a> = dyn Fn(&Sim, &str, Option<V3>) -> Option<PartId> + 'a;

impl Sim {
    fn zm(&mut self, id: MobId) -> &mut Mob {
        &mut self.mobs.all[id.0 as usize]
    }
    pub(crate) fn mob_set(&mut self, id: MobId, mode: &'static str) {
        let z = self.zm(id);
        z.mode = mode;
        z.t = 0.0;
    }
    /// The crew member a robot goes for (JS foeOf(z)); remembers it on the robot.
    pub fn mob_foe(&mut self, id: MobId) -> usize {
        let (pos, grab, mut foe) = {
            let z = self.mobs.get(id);
            (z.pos, z.grab, z.foe)
        };
        let c = self.foe_of(pos, &mut foe, grab);
        self.zm(id).foe = foe;
        c
    }

    pub fn make_mobs(&mut self) {
        self.mobs = Mobs {
            wait: 1.5,
            made: self.mobs.made,
            ..Mobs::default()
        };
        for _ in 0..self.cfg.mobs {
            self.spawn_mob(true, None);
        }
        // guard posts in the ship (only when there are robots at all): dozing until a fighter comes near, never sent
        // elsewhere
        if self.map.is_some() && self.cfg.mobs > 0 {
            let guards = self.map.as_ref().unwrap().guards.clone();
            for g in guards {
                for k in 0..g.count {
                    let a = (k as f64 / g.count as f64) * 2.0 * PI;
                    let p = self
                        .map
                        .as_ref()
                        .unwrap()
                        .free(V3::new(g.x + a.sin() * 1.3, 0.0, g.z + a.cos() * 1.3), 0.4);
                    if let Some(z) = self.spawn_mob(true, Some(p)) {
                        self.zm(z).guard = Some(g.machine.clone());
                    }
                }
            }
        }
    }
    /// Is this spot taken: too close to a fighter, the giant or another robot?
    fn spawn_crowded(&self, p: V3, asleep: bool) -> bool {
        let m = &self.monster;
        self.crew
            .iter()
            .any(|c| p.distance_to(c.f.pos) < if asleep { 6.0 } else { 9.0 })
            || (m.alive && p.distance_to(m.pos.set_y(0.0)) < 4.5)
            || self.mobs.alive().any(|z| z.pos.distance_to(p) < 1.5)
    }
    /// Asleep: scattered about the arena, slumped where they stand. Otherwise: shambling in from the edge. In the ship
    /// both come from the map's robot spots (the cargo hold), a little apart, never close to a fighter.
    pub fn spawn_mob(&mut self, asleep: bool, post: Option<V3>) -> Option<MobId> {
        let fpos = self.f().pos;
        let mut at = post;
        let spots: Option<Vec<crate::map::Spot>> = self
            .map
            .as_ref()
            .map(|m| m.rooms.iter().flat_map(|r| r.robots.iter().copied()).collect());
        if let Some(spots) = &spots {
            let mut k = 0;
            while k < 40 && at.is_none() && !spots.is_empty() {
                k += 1;
                let s = spots[(self.random() * spots.len() as f64) as usize];
                let x = s.x + (self.random() - 0.5) * 2.0;
                let z = s.z + (self.random() - 0.5) * 2.0;
                let p = self.map.as_ref().unwrap().free(V3::new(x, 0.0, z), 0.4);
                if self.spawn_crowded(p, asleep) {
                    continue;
                }
                at = Some(p);
            }
        } else {
            let mut k = 0;
            while k < 40 && at.is_none() {
                k += 1;
                let a = self.random() * 2.0 * PI;
                let r = if asleep {
                    6.0 + self.random() * 9.0
                } else {
                    15.0 + self.random() * 3.0
                };
                let p = V3::new(a.sin() * r, 0.0, a.cos() * r);
                if self.spawn_crowded(p, asleep) {
                    continue;
                }
                at = Some(p);
            }
        }
        let at = at?;
        self.mobs.made += 1;
        let made = self.mobs.made;
        let g = robot_grids(made as f64);
        // what it is built of (only with mixed robots: the plain robot rolls no dice for it)
        let (kit, rank) = if self.cfg.mixed_robots {
            let t = self.body.tune.clone();
            let total: f64 = t.robot_ranks.iter().map(|r| r.1).sum();
            let mut pick = self.random() * total;
            let mut rank = t.robot_ranks[0].0;
            for &(r, w) in &t.robot_ranks {
                if pick < w {
                    rank = r;
                    break;
                }
                pick -= w;
            }
            let rank = self.cfg.only_rank.unwrap_or(rank);
            let mut roll = || self.random();
            (Some(crate::body::Body::robot(&t, rank, &mut roll)), rank)
        } else {
            (None, "plain")
        };
        let frame = kit.as_ref().map_or(1.0, |b| b.slot_len("torso"));
        let min = CoefficientCombineRule::Min;
        let yaw = yaw_of(fpos - at) + (self.random() - 0.5) * if asleep { 3.0 } else { 0.6 };
        let t = self.random() * 3.0;
        let roll = (self.random() - 0.5) * 0.7;
        let pace = 0.8 + self.random() * 0.45;
        let limp = if self.random() < 0.5 { 1.0 } else { -1.0 };
        let stall = 2.0 + self.random() * 5.0;
        let seed = self.random() * 100.0;
        let root = self.world.insert_body(
            RigidBodyBuilder::dynamic()
                .translation(V3::new(at.x, H, at.z).r())
                .can_sleep(false)
                .gravity_scale((G / 9.81) as f32)
                .lock_rotations(),
        );
        let col = self.world.insert_collider(
            ColliderBuilder::capsule_y((0.6 * frame) as f32, (0.28 * frame) as f32)
                .translation(Vector::new(0.0, (0.88 * (frame - 1.0)) as f32, 0.0))
                .mass(ROBOT_KG as f32)
                .friction(0.0)
                .friction_combine_rule(min)
                .restitution_combine_rule(min)
                .collision_groups(groups(
                    GROUP::MOB,
                    GROUP::GROUND | GROUP::FIGHTER | GROUP::LIMB | GROUP::MONSTER | GROUP::MOB,
                )),
            Some(root),
        );
        let zid = MobId(self.mobs.all.len() as u32);
        // z.ref: owner Z, role robot, not attached, its body the capsule's, ROBOT_KG
        let stand_in = self.parts.make(Grid::new(0, 0, 0, 0.0, 0.0, 0.0), Owner::Z, "robot");
        {
            let r = &mut self.parts[stand_in];
            r.z = Some(zid);
            r.rb = Some(root);
            r.mass = ROBOT_KG;
            r.b = Bounds {
                half: [0.0; 3],
                mid: [0.0; 3],
            };
            r.rad = 0.0;
        }
        self.by_col.insert(col, stand_in);
        let mut named = Named::default();
        for (k, grid) in g.parts() {
            // a cutter's right forearm is its laser
            let mut grid = if rank == "cutter" && k == "farmR" { crate::kit::cutter_arm() } else { grid.clone() };
            // each part at its own size and build
            if let Some(b) = &kit
                && let Some(i) = b.slot(k)
                && let crate::body::Fill::Part(pc) = &b.nodes[i].fill
            {
                grid.k = crate::body::scale_of(pc.class);
                grid.form = crate::kit::form(&pc.build, b.nodes[i].kind, "upright");
            }
            let p = self.parts.make(grid, Owner::Z, k);
            self.parts[p].z = Some(zid);
            let d = self.density(&self.parts[p]);
            self.parts[p].dens = Some(d);
            named.insert(k, p);
            self.parts.add(p);
        }
        self.mobs.all.push(Mob {
            id: made,
            alive: true,
            pos: at,
            yaw,
            mode: if asleep { "doze" } else { "walk" },
            t,
            hp: ROBOT_LIFE,
            parts: named,
            jmap: Vec::new(),
            from: BTreeMap::new(),
            limbs: [ArmMem::default(); 2],
            rise: 1.0,
            rag: false,
            crawl: false,
            eye: if asleep { 0.1 } else { 1.0 },
            nod: 0.7,
            tw: 0.0,
            ls: None,
            roll,
            pace,
            limp,
            stall,
            rest: 0.0,
            jam: 0.0,
            wear: 0.0,
            hit_by: -1,
            grab: 0.0,
            seed,
            jerk: 0.0,
            was: V3::ZERO,
            swung: false,
            cut_n: None,
            cut_o: None,
            root,
            col,
            stand_in,
            gait: {
                let mut g = Gait::new(LEGS, at, yaw);
                if let Some(b) = &kit {
                    g.k = MobSizes::of(b, &self.body.tune).leg();
                }
                g
            },
            laser: (rank == "cutter").then(|| crate::cutter::Laser::new(seed)),
            kit,
            rank,
            guard: None,
            keys: None,
            foe: None,
        });
        self.pose_mob(zid);
        for p in self.mobs.get(zid).parts.ids() {
            self.parts[p].save();
        }
        self.mobs.live.push(zid);
        self.emit("zarrive", ev!["p" => at, "asleep" => asleep]);
        Some(zid)
    }

    // ================================================================ each step, before the physics
    pub fn step_mobs(&mut self) {
        let want = self.cfg.mobs;
        self.mobs.wait -= DT;
        let mut alive = 0;
        for c in &mut self.crew {
            c.f.held = 0.0;
        }
        for zid in self.mobs.live.clone() {
            if !self.mobs.get(zid).alive {
                continue;
            }
            if self.mobs.get(zid).guard.is_none() {
                alive += 1; // guards are extra and are not replaced
            }
            let foe = self.mob_foe(zid); // each robot goes for the nearest fighter
            self.bind(foe);
            self.think_mob(zid);
            let z = self.mobs.get(zid);
            if z.alive && z.grab > 0.0 && !z.rag {
                self.crew[foe].f.held += 1.0;
            }
        }
        if alive < want && self.mobs.wait <= 0.0 && self.systems.is_none() {
            self.spawn_mob(false, None);
            self.mobs.wait = 2.5 + self.random() * 2.5;
        } // the fallen are replaced, one at a time (in the ship the fabricator makes them: see ship.rs)
        for c in 0..self.crew.len() {
            if self.crew[c].f.held >= 3.0 && self.crew[c].f.up {
                self.bind(c);
                self.log.dragged += 1;
                let p = self.crew[c].f.pos;
                self.emit("dragged", ev!["p" => p]);
                self.fall();
            }
        } // a pack hanging on drags the fighter down
        {
            let Mobs { all, live, .. } = &mut self.mobs;
            live.retain(|id| all[id.0 as usize].alive);
            for id in live.iter() {
                let z = &mut all[id.0 as usize];
                if !z.rag {
                    z.was = V3::from(self.world.bodies[z.root].linvel());
                }
            }
        }
        // the dead stay a while, then sink into the floor
        let now = self.time;
        let n = self.mobs.corpses.len();
        for i in 0..n {
            let c = &self.mobs.corpses[i];
            if c.sink.is_none() && (now - c.t > 14.0 || n - i > 7) {
                self.mobs.corpses[i].sink = Some(now);
                for p in self.mobs.corpses[i].parts.clone() {
                    if let (Some(rb), Some(col)) = (self.parts[p].rb, self.parts[p].col) {
                        if let Some(c) = self.world.colliders.get_mut(col) {
                            c.set_collision_groups(groups(0, 0));
                        }
                        if let Some(b) = self.world.bodies.get_mut(rb) {
                            b.set_linear_damping(4.0);
                        }
                    }
                }
            }
        }
        let mut keep = Vec::new();
        for c in std::mem::take(&mut self.mobs.corpses) {
            if c.sink.is_none_or(|s| now - s < 1.6) {
                keep.push(c);
                continue;
            }
            for &p in &c.parts {
                self.drop_part(p);
            }
        }
        self.mobs.corpses = keep;
        for i in 0..self.mobs.corpses.len() {
            let c = &self.mobs.corpses[i];
            if c.sink.is_none()
                && now - c.t < 4.0
                && let Some(pp) = c.pp.clone()
            {
                let t = now - c.t;
                self.limp(&pp, (t / 0.12).min(1.0), if t < 0.7 { 34.0 } else { 6.0 });
            }
        }
    }
    /// A part leaves the world for good: no body, no collider, out of the fight.
    pub fn drop_part(&mut self, p: PartId) {
        if let Some(rb) = self.parts[p].rb.take() {
            self.world.remove_body(rb);
        }
        if let Some(col) = self.parts[p].col.take() {
            self.by_col.remove(&col);
        }
        self.parts[p].on = false;
        self.parts.delete(p);
    }
    /// Every joint of a body by names goes limp, with this much grip at the ends of its range and this much tone.
    pub fn limp(&mut self, pp: &Named, grip: f64, tone: f64) {
        for j in SKELETON.iter() {
            let (Some(a), Some(b)) = (pp.get(&j.a), pp.get(&j.b)) else {
                continue;
            };
            let (Some(ra), Some(rb)) = (self.parts[a].rb, self.parts[b].rb) else {
                continue;
            };
            if self.world.bodies.get(ra).is_none() || self.world.bodies.get(rb).is_none() {
                continue;
            }
            ragdoll::ease(
                &mut self.world.bodies,
                Parent::Part(&self.parts[a]),
                &self.parts[b],
                j.rest,
                j.lo,
                j.hi,
                tone,
                grip,
            );
        }
    }

    /// One robot decides what to do, for the bound fighter (JS thinkMob).
    pub fn think_mob(&mut self, zid: MobId) {
        let w = self.who;
        {
            let z = self.zm(zid);
            z.t += DT;
            z.grab -= DT;
            z.rest -= DT;
            z.jerk *= (-DT / 0.12).exp();
            if let Some(l) = &mut z.laser {
                l.cool -= DT;
                if z.rag || !matches!(z.mode, "aim" | "fire") {
                    l.idle(); // knocked down, grabbed, seized: whatever it was aiming is lost
                }
            }
            if z.rag {
                return self.step_rag_mob(zid);
            }
        }
        let root = self.mobs.get(zid).root;
        let (rp, v) = {
            let b = &self.world.bodies[root];
            (V3::from(b.translation()), V3::from(b.linvel()))
        };
        self.zm(zid).pos = V3::new(rp.x, 0.0, rp.z);
        let (fpos, fup) = (self.crew[w].f.pos, self.crew[w].f.up);
        let (zpos, zyaw) = (self.mobs.get(zid).pos, self.mobs.get(zid).yaw);
        let to = (fpos - zpos).set_y(0.0);
        let dist = to.length();
        let face = wrap(yaw_of(to) - zyaw);
        let mut speed = 0.0;
        let mut goal = yaw_of(to);
        let mut turn = 1.5;
        let mut lit = 1.0;
        let near = fup && dist < 1.55 && face.abs() < 0.5;
        let mode = self.mobs.get(zid).mode;
        // a cutter with its laser still on keeps its distance and shoots (cutter.rs); one without walks like the rest
        let cutter = self.can_cut(zid);
        let mut go = None;
        match mode {
            "doze" => {
                lit = 0.08 + if self.random() < 0.012 { 0.5 } else { 0.0 };
                goal = zyaw;
                let (t, seed, guard) = {
                    let z = self.mobs.get(zid);
                    (z.t, z.seed, z.guard.is_some())
                };
                if (dist < 6.5 && self.crew[w].f.up)
                    || (dist < 10.0 && self.menacing())
                    || (t > 9.0 + (seed % 12.0) && !guard)
                {
                    self.mob_set(zid, "wake");
                    self.emit("zwake", ev!["p" => zpos.set_y(1.7)]);
                }
            }
            "wake" => {
                let t = self.mobs.get(zid).t;
                lit = if t < 0.5 {
                    if self.random() < 0.5 { 1.0 } else { 0.1 }
                } else {
                    1.0
                };
                goal = zyaw + face * t.min(1.0);
                if t > 0.25 && t < 0.3 {
                    self.zm(zid).jerk = 1.0;
                }
                if t > 0.8 {
                    self.mob_set(zid, "walk");
                }
            }
            "pinched" => {
                // a joint crushed by the pinch's coil: it stands seized, straining now and then, until it frees
                lit = 0.55;
                turn = 0.0;
                goal = zyaw;
                if self.random() < 0.04 {
                    self.zm(zid).jerk = 1.0;
                }
                let z = self.mobs.get(zid);
                if z.t > z.jam {
                    self.mob_set(zid, "walk");
                }
            }
            "jolt" => {
                // seized by a lightning strike: it stops where it stands, shudders and its light stutters
                lit = if self.random() < 0.5 { 1.0 } else { 0.05 };
                turn = 0.0;
                goal = zyaw;
                if self.random() < 0.3 {
                    self.zm(zid).jerk = 1.0;
                }
                let z = self.mobs.get(zid);
                if z.t > z.jam {
                    self.mob_set(zid, "walk");
                }
            }
            "stall" => {
                lit = if self.random() < 0.15 { 0.1 } else { 0.85 };
                turn = 0.3;
                if self.random() < 0.02 {
                    self.zm(zid).jerk = 1.0;
                }
                let (t, seed) = (self.mobs.get(zid).t, self.mobs.get(zid).seed);
                if t > 0.6 + (seed % 1.0) {
                    self.mob_set(zid, "walk");
                    let s = 3.0 + self.random() * 5.0;
                    self.zm(zid).stall = s;
                }
            } // the light flickers, it forgets what it was doing
            "reach" => {
                turn = 2.2;
                if self.mobs.get(zid).t > 0.7 {
                    self.mob_set(zid, "swipe");
                    self.zm(zid).swung = false;
                    self.emit("zswing", ev!["p" => zpos.set_y(1.4)]);
                }
            } // a slow, plain tell
            "swipe" => {
                speed = 2.1;
                turn = 0.5;
                if !self.mobs.get(zid).swung && self.mobs.get(zid).t > 0.13 {
                    self.zm(zid).swung = true;
                    let f = &self.crew[w].f;
                    if f.up && f.mode != "dodge" && dist < 1.5 && face.abs() < 1.0 {
                        self.mob_hits(zid);
                    }
                }
                let z = self.mobs.get(zid);
                if z.t > 0.3 && z.mode == "swipe" {
                    self.mob_set(zid, "recover");
                    let r = 0.9 + self.random() * 0.6;
                    self.zm(zid).rest = r;
                }
            }
            "hold" => {
                speed = if dist > 0.95 { 2.0 } else { 0.0 };
                turn = 4.0;
                let f = &self.crew[w].f;
                if self.mobs.get(zid).grab <= 0.0 || !f.up || f.mode == "dodge" {
                    self.mob_set(zid, "recover");
                    let z = self.zm(zid);
                    z.grab = 0.0;
                    z.rest = 0.8;
                }
            }
            "recoil" => {
                speed = -1.3;
                turn = 0.5;
                if self.mobs.get(zid).t > 0.55 {
                    self.mob_set(zid, "recover");
                }
            }
            "recover" => {
                speed = 0.4 * self.mobs.get(zid).pace;
                if self.mobs.get(zid).t > 0.7 {
                    self.mob_set(zid, "walk");
                }
            }
            "rise" => {
                speed = 0.0;
                if self.mobs.get(zid).rise >= 1.0 {
                    self.mob_set(zid, "walk");
                }
            }
            _ if cutter => {
                let (g, tn, v) = self.think_cutter(zid, to, dist, face, near);
                (goal, turn, go) = (g, tn, Some(v));
            }
            _ => {
                // walk: toward the fighter, never in a hurry, sometimes losing the thread
                if !(!self.crew[w].f.up && dist < 1.3) {
                    let z = self.mobs.get(zid);
                    speed = if dist > 1.1 { 1.05 } else { 0.0 }
                        * z.pace
                        * (0.55 + 0.45 * (self.time * 2.6 + z.seed).sin().abs())
                        * if z.crawl { 0.55 } else { 1.0 };
                    // in the ship, the way to a fighter in another room goes through the doors
                    let way = self
                        .map
                        .as_ref()
                        .map(|m| m.route(z.pos, fpos, MOB_R, z.keys.as_deref()));
                    let detour = way.filter(|w| !w.direct);
                    let go = match &detour {
                        Some(w) => (w.p - z.pos).set_y(0.0),
                        None => to,
                    };
                    let off = match &detour {
                        Some(_) => wrap(yaw_of(go) - z.yaw),
                        None => face,
                    };
                    if off.abs() > 1.1 {
                        speed *= 0.2;
                    }
                    let mut steer = go.normalize();
                    for &o in &self.mobs.live {
                        let om = self.mobs.get(o);
                        if o != zid && om.alive {
                            let d = (z.pos - om.pos).set_y(0.0);
                            let r = d.length();
                            if r < 1.2 && r > 0.01 {
                                steer = steer.add_scaled(d, ((1.2 - r) / r) * 1.2);
                            }
                        }
                    }
                    let m = &self.monster;
                    if m.alive {
                        let d = (z.pos - m.pos).set_y(0.0);
                        let r = d.length();
                        if r < 4.5 {
                            steer = steer.add_scaled(d, ((4.5 - r) / r) * 0.8);
                        }
                    }
                    goal = yaw_of(steer);
                    let z = self.zm(zid);
                    z.stall -= DT;
                    let (stall, rest, crawl) = (z.stall, z.rest, z.crawl);
                    if stall <= 0.0 && dist > 2.5 {
                        self.mob_set(zid, "stall");
                    } else if (near && rest <= 0.0 && !crawl) || (near && rest <= 0.0 && crawl && dist < 1.1) {
                        self.mob_set(zid, "reach");
                    }
                }
            }
        }
        // half awake: the light never quite holds steady
        let target = if self.mobs.get(zid).mode == "doze" {
            lit
        } else if self.random() < 0.006 {
            0.0
        } else {
            lit
        };
        let z = self.zm(zid);
        z.eye += (target - z.eye) * 0.3;
        z.yaw += clamp(wrap(goal - z.yaw), -turn * DT, turn * DT);
        if z.rise < 1.0 {
            speed = 0.0;
            go = go.map(|_| V3::ZERO);
        }
        let want = if let Some(v) = go {
            v // a cutter goes any way it likes: in, back, round you
        } else if z.mode == "hold" {
            to.normalize().scale(speed)
        } else {
            yaw_dir(z.yaw).scale(speed)
        };
        let crawl = z.crawl;
        let b = &mut self.world.bodies[root];
        let grounded = (b.translation().y as f64) < if crawl { 0.35 } else { H + 0.05 };
        if grounded {
            let j = limit((want - v).set_y(0.0).scale(12.0), 26.0).scale(ROBOT_KG * DT);
            b.apply_impulse(j.r(), true);
        }
    }

    /// A swipe that reached the bound fighter. A shield or a held haft takes it; otherwise it shoves, and the robot
    /// hangs on.
    pub fn mob_hits(&mut self, zid: MobId) {
        let w = self.who;
        let zpos = self.mobs.get(zid).pos;
        let (fpos, arm, sh_up, sh_broken, sh_yaw, aim_yaw, air, root, kg) = {
            let f = &self.crew[w].f;
            (
                f.pos,
                f.arm,
                f.sh.up,
                f.sh.broken,
                f.sh.yaw,
                f.aim_yaw,
                f.air,
                f.root,
                f.kg,
            )
        };
        let from = yaw_of(zpos - fpos);
        let away = yaw_dir(from + PI);
        let guard = (arm == "sword" && sh_up && sh_broken <= 0.0 && wrap(from - sh_yaw).abs() < 1.0)
            || (arm == "mallet" && self.blocking() && wrap(from - aim_yaw).abs() < 1.0);
        if guard {
            let pw = self.guard_power(from);
            self.crew[w].f.sh.hit = 0.3;
            self.log.shield.push("block robot".into());
            self.emit(
                "block",
                ev![
                    "what" => "robot",
                    "p" => fpos.add_scaled(yaw_dir(from), 0.85).set_y(1.2 + air),
                    "n" => yaw_dir(from),
                    "s" => 1.2,
                    "air" => air > 0.2,
                ],
            );
            if pw > 0.62 {
                self.knock_mob(zid, yaw_dir(from).scale(4.2).set_y(2.2));
            } else {
                self.mob_set(zid, "recoil");
                let zr = self.mobs.get(zid).root;
                self.world.bodies[zr].set_linvel(yaw_dir(from).scale(2.2).r(), true);
            }
            self.world.bodies[root].apply_impulse(away.scale(0.35 * kg).r(), true);
            return;
        }
        let k = self.fighter_give(from);
        let dv = away.scale(1.1 * self.mob_sizes(zid).arm); // a robot's bigger, stronger arms hit harder
        self.world.bodies[root].apply_impulse(dv.scale(k * kg).r(), true);
        self.shocked(dv, 1.45 * k);
        let z = self.zm(zid);
        z.grab = 1.1;
        z.mode = "hold";
        z.t = 0.0;
        self.log.robot_hits += 1;
        let (fpos, air) = (self.crew[w].f.pos, self.crew[w].f.air);
        self.emit("zhit", ev!["p" => fpos.set_y(1.3 + air), "what" => "robot"]);
    }

    // ================================================================ after the physics: what pushed it, then where its cubes go
    pub fn mobs_after(&mut self) {
        for zid in self.mobs.live.clone() {
            if !self.mobs.get(zid).alive {
                continue;
            }
            let fi = self.mob_foe(zid);
            self.bind(fi);
            if self.mobs.get(zid).rag {
                self.pose_mob(zid);
                continue;
            }
            let (root, col, was, zpos) = {
                let z = self.mobs.get(zid);
                (z.root, z.col, z.was, z.pos)
            };
            let v = V3::from(self.world.bodies[root].linvel());
            let dv = (v - was).set_y(0.0);
            let hit = dv.length();
            if hit > KNOCK {
                // general: whatever moved it this hard, it goes over. The fighter's body only does harm in a move made
                // to do harm.
                let mut by_f: Option<usize> = None;
                let mut by_m = false;
                for pair in self.world.contact_pairs_with(col) {
                    let o = if pair.collider1 == col {
                        pair.collider2
                    } else {
                        pair.collider1
                    };
                    if let Some(c) = self.crew.iter().position(|c| o == c.f.col || o == c.f.sh.col) {
                        by_f = Some(c);
                    } else {
                        let p = self.by_col.get(&o).copied();
                        let rb = self.world.colliders.get(o).and_then(|c| c.parent());
                        if p.is_some_and(|p| self.parts[p].owner == Owner::M)
                            || rb.is_some_and(|rb| self.monster.alive && rb == self.monster.root)
                        {
                            by_m = true;
                        }
                    }
                }
                let harm = (hit - KNOCK) * 1.1;
                let at = zpos.set_y(1.1);
                let dir = dv.normalize();
                self.knock_mob(zid, v.set_y(v.y.max(1.2 + hit * 0.18)));
                let committed = by_f.is_some_and(|c| ["bash", "thrust", "leap"].contains(&self.crew[c].f.mode));
                if committed || by_m {
                    if let Some(c) = by_f {
                        self.bind(c);
                        let (mode, stamp) = (self.crew[c].f.mode, self.crew[c].f.stamp as i32);
                        if mode == "bash" && self.mobs.get(zid).hit_by != stamp {
                            self.zm(zid).hit_by = stamp;
                            self.log.met.push("bash robot".into());
                        }
                    }
                    self.hurt_mob(zid, harm, MobHow::new("blunt", at, dir, 0.6));
                    self.bind(fi);
                }
            }
            self.pose_mob(zid);
        }
    }
    /// Off its feet: it becomes a ragdoll thrown at speed v.
    pub fn knock_mob(&mut self, zid: MobId, v: V3) {
        let z = self.zm(zid);
        if !z.alive || z.rag {
            return;
        }
        z.rag = true;
        z.t = 0.0;
        z.grab = 0.0;
        z.mode = "down";
        let p = z.pos;
        self.rag_mob(zid, v);
        self.log.robots_down += 1;
        self.emit("zfall", ev!["p" => p]);
    }
    /// Every part gets its own body, moving at v and turning with the spin a push at the hips would give.
    pub fn rag_mob(&mut self, zid: MobId, v: V3) {
        let spin = V3::new(v.z, 0.0, -v.x).scale(0.5);
        let (pp, c, root) = {
            let z = self.mobs.get(zid);
            (z.parts.clone(), z.pos.set_y(0.7), z.root)
        };
        if self.world.bodies[root].is_enabled() {
            self.world.bodies[root].set_enabled(false);
        }
        for n in ["L", "R"] {
            if let (Some(fa), Some(ua)) = (pp.get(&format!("farm{n}")), pp.get(&format!("uarm{n}"))) {
                let q = self.parts[fa].q;
                let uq = self.parts[ua].q;
                self.parts[fa].q = frame(UP.apply_quaternion(q), Z.apply_quaternion(uq));
            }
        }
        for (_, id) in pp.iter() {
            if self.parts[id].rb.is_some() {
                continue;
            }
            let lin = v + spin.cross(self.parts[id].p - c);
            let rb = self.body_for(
                id,
                GROUP::RAG,
                GROUP::GROUND | GROUP::MONSTER | GROUP::LIMB,
                Some(lin),
                Some(spin),
            );
            self.parts[id].rb = Some(rb);
            self.world.bodies[rb].set_angular_damping(0.8);
        }
        self.join_mob(zid, &pp, &|s: &Sim, n: &str, _| s.mobs.get(zid).parts.get(n));
    }
    /// The same joints as the fighter's body. pick(name, at): which piece of that part holds the joint at that spot.
    fn join_mob(&mut self, zid: MobId, pp: &Named, pick: &Pick) {
        let j = |s: &mut Sim, a: &str, b: &str, lim: Option<(f64, f64)>| {
            let at_b = pp.get(b).map(|id| s.parts[id].p);
            let (Some(pa), Some(pb)) = (pick(s, a, at_b), pick(s, b, at_b)) else {
                return;
            };
            let (Some(ra), Some(rb)) = (s.parts[pa].rb, s.parts[pb].rb) else {
                return;
            };
            let at = (s.parts[pb].p - s.parts[pa].p).apply_quaternion(s.parts[pa].q.invert());
            let h = match lim {
                None => s.world.insert_impulse_joint(
                    ra,
                    rb,
                    SphericalJointBuilder::new()
                        .local_anchor1(at.r())
                        .local_anchor2(Vector::ZERO),
                ),
                Some((lo, hi)) => s.world.insert_impulse_joint(
                    ra,
                    rb,
                    RevoluteJointBuilder::new(Vector::X)
                        .local_anchor1(at.r())
                        .local_anchor2(Vector::ZERO)
                        .limits([lo as f32, hi as f32]),
                ),
            };
            let jm = &mut s.zm(zid).jmap;
            match jm.iter_mut().find(|(n, _)| n == b) {
                Some(e) => e.1 = h,
                None => jm.push((b.to_string(), h)),
            }
        };
        j(self, "pelvis", "torso", None);
        j(self, "torso", "head", None);
        for s in ["L", "R"] {
            j(self, "torso", &format!("uarm{s}"), None);
            j(self, &format!("uarm{s}"), &format!("farm{s}"), None);
            j(self, "pelvis", &format!("thigh{s}"), None);
            j(self, &format!("thigh{s}"), &format!("shin{s}"), Some((0.03, 2.2)));
            j(self, &format!("shin{s}"), &format!("foot{s}"), Some((-0.4, 0.85)));
        }
    }
    /// Limp for a moment, then it pulls itself back together.
    fn step_rag_mob(&mut self, zid: MobId) {
        let pp = self.mobs.get(zid).parts.clone();
        let Some(core) = pp.get("pelvis").or(pp.get("torso")).or(pp.get("head")) else {
            return;
        };
        let Some(crb) = self.parts[core].rb else { return };
        let t = self.mobs.get(zid).t;
        self.limp(&pp, (t / 0.12).min(1.0), if t < 0.7 { 34.0 } else { 6.0 });
        let cp = self.parts[core].p;
        self.zm(zid).pos = V3::new(cp.x, 0.0, cp.z);
        let eye = if self.random() < 0.1 { 0.6 } else { 0.1 };
        self.zm(zid).eye = eye;
        let vy = self.world.bodies[crb].linvel().y as f64;
        let seed = self.mobs.get(zid).seed;
        if t < 1.7 + (seed % 1.0) || (vy * vy > 0.2 && t < 4.0) {
            return;
        }
        for (k, id) in pp.iter() {
            let (p, q) = (self.parts[id].p, self.parts[id].q);
            self.zm(zid).from.insert(k.to_string(), (p, q));
            if let Some(rb) = self.parts[id].rb.take() {
                self.world.remove_body(rb);
            }
            if let Some(col) = self.parts[id].col.take() {
                self.by_col.remove(&col);
            }
        }
        self.zm(zid).jmap.clear();
        let fpos = self.f().pos;
        let mut pos = self.mobs.get(zid).pos;
        if fpos.distance_to(pos) < 0.9 {
            pos = pos.add_scaled((pos - fpos).set_y(0.0).normalize(), 0.9 - fpos.distance_to(pos));
        }
        if let Some(m) = &self.map {
            pos = m.free(pos, 0.3); // never stand up inside a wall
        }
        let (root, crawl, yaw) = {
            let z = self.mobs.get(zid);
            (z.root, z.crawl, z.yaw)
        };
        let b = &mut self.world.bodies[root];
        b.set_enabled(true);
        b.set_translation(V3::new(pos.x, if crawl { 0.3 } else { H }, pos.z).r(), true);
        b.set_linvel(Vector::ZERO, true);
        let z = self.zm(zid);
        z.pos = pos;
        z.rag = false;
        z.rise = 0.0;
        z.limbs = [ArmMem::default(); 2];
        z.ls = None;
        z.mode = "rise";
        z.t = 0.0;
        z.gait.place(pos, yaw, LEGS.width, 0.0);
    }

    // ================================================================ harm
    pub fn hurt_mob(&mut self, zid: MobId, amount: f64, how: MobHow) {
        if !self.mobs.get(zid).alive {
            return;
        }
        let z = self.zm(zid);
        z.hp -= amount;
        z.grab = 0.0;
        if z.mode == "doze" {
            z.mode = "wake";
            z.t = 0.0;
        }
        self.emit("zhurt", ev!["p" => how.at, "amount" => amount]);
        if self.mobs.get(zid).hp <= 0.0 {
            return self.kill_mob(zid, how);
        }
        let k = how
            .part
            .filter(|&p| self.parts[p].z == Some(zid) && self.mobs.get(zid).parts.get(&self.parts[p].role) == Some(p))
            .map(|p| self.parts[p].role.clone());
        let Some(k) = k else { return };
        if how.kind != "cut" {
            return;
        }
        if k == "head" {
            return self.kill_mob(zid, how); // off at the neck
        }
        if chain(&k).is_some() && self.random() < if is_leg(&k) { 0.55 } else { 0.75 } {
            self.sever_mob(zid, &k, how.dir); // the blade takes what it went through
        }
    }
    /// A lightning strike of strength k (1 for a first strike, less for one that jumped on). Temporary first: it chips
    /// a little life and seizes the robot where it stands, a little longer with each strike it has taken. Permanent
    /// last: past ZAP_WEAR strikes its actuators are burnt and it walks slower for good. A robot already down only
    /// twitches. It never takes a limb.
    pub fn shock_mob(&mut self, zid: MobId, k: f64, at: V3, dir: V3) {
        if !self.mobs.get(zid).alive {
            return;
        }
        let wear = {
            let z = self.zm(zid);
            z.wear += k;
            z.wear
        };
        self.hurt_mob(zid, ZAP_HARM * k, MobHow::new("shock", at, dir, 0.3));
        let z = self.mobs.get(zid);
        if !z.alive {
            return;
        }
        if z.rag {
            for id in z.parts.ids() {
                if let Some(rb) = self.parts[id].rb {
                    let kick = rand3(self).scale(1.6 * k);
                    let b = &mut self.world.bodies[rb];
                    let v = V3::from(b.linvel()) + kick;
                    b.set_linvel(v.r(), true);
                }
            }
            return;
        }
        let jam = ZAP_JAM * k * (1.0 + 0.3 * (wear - 1.0).max(0.0)).min(2.5);
        let z = self.zm(zid);
        z.jam = if z.mode == "jolt" { (z.jam - z.t).max(0.0) + jam } else { jam };
        z.grab = 0.0;
        z.jerk = 1.0;
        let burnt = wear >= ZAP_WEAR && wear - k < ZAP_WEAR;
        if burnt {
            z.pace *= 0.6;
        }
        self.mob_set(zid, "jolt");
        if burnt {
            let p = self.mobs.get(zid).pos.set_y(1.2);
            self.emit("burnt", ev!["p" => p]);
        }
    }
    /// A limb comes off whole, and what hangs below it with it.
    pub fn sever_mob(&mut self, zid: MobId, k: &str, dir: V3) {
        let Some(names) = chain(k) else { return };
        let names: Vec<&str> = names
            .iter()
            .copied()
            .filter(|n| self.mobs.get(zid).parts.get(n).is_some())
            .collect();
        if names.is_empty() {
            return;
        }
        let (pelvis, root) = {
            let z = self.mobs.get(zid);
            (z.parts.get("pelvis"), z.root)
        };
        let taken: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        let src = pelvis
            .and_then(|p| self.parts[p].rb)
            .or_else(|| self.world.bodies.get(root).filter(|b| b.is_enabled()).map(|_| root));
        let v = src.map_or(V3::ZERO, |rb| V3::from(self.world.bodies[rb].linvel()));
        let mut out = Vec::new();
        for n in names {
            let p = self.zm(zid).parts.remove(n).unwrap();
            let jm = &mut self.zm(zid).jmap;
            if let Some(i) = jm.iter().position(|(m, _)| m == n) {
                let (_, j) = jm.remove(i);
                self.world.remove_impulse_joint(j);
            }
            let part = &mut self.parts[p];
            part.role = "chunk".into();
            part.gone = true;
            out.push(p);
            if part.rb.is_none() {
                let ang = rand3(self).scale(8.0);
                let rb = self.body_for(
                    p,
                    GROUP::DEBRIS,
                    GROUP::GROUND | GROUP::FIGHTER | GROUP::RAG | GROUP::DEBRIS,
                    Some(v.add_scaled(dir, 3.0) + V3::new(0.0, 2.0, 0.0)),
                    Some(ang),
                );
                self.parts[p].rb = Some(rb);
                self.world.bodies[rb].set_angular_damping(0.6);
            } else {
                part.me = GROUP::DEBRIS;
                part.hits = GROUP::GROUND | GROUP::FIGHTER | GROUP::RAG | GROUP::DEBRIS;
                let (me, hits, col) = (part.me, part.hits, part.col);
                if let Some(c) = col.and_then(|c| self.world.colliders.get_mut(c)) {
                    c.set_collision_groups(groups(me, hits));
                }
            }
        }
        for i in 0..out.len().saturating_sub(1) {
            let (a, b) = (out[i], out[i + 1]);
            let at = (self.parts[b].p - self.parts[a].p).apply_quaternion(self.parts[a].q.invert());
            let (ra, rb) = (self.parts[a].rb.unwrap(), self.parts[b].rb.unwrap());
            self.world.insert_impulse_joint(
                ra,
                rb,
                SphericalJointBuilder::new()
                    .local_anchor1(at.r())
                    .local_anchor2(Vector::ZERO),
            );
        } // an arm comes off whole, elbow and all
        let time = self.time;
        {
            let g = &mut self.parts[out[0]].grid;
            let mut hot = Vec::new();
            g.each(|_, y, _, _, i| {
                if y + 2 >= g.ny {
                    hot.push(i);
                }
            });
            for i in hot {
                g.heat[i] = time as f32;
            }
        }
        self.parts[out[0]].version += 1; // the cut end glows
        let p0 = self.parts[out[0]].p;
        let ids = out.clone();
        self.mobs.corpses.push(Corpse {
            t: time,
            parts: out,
            sink: None,
            pp: None,
        });
        let kit = self.mobs.get(zid).kit.clone();
        self.loot_from_robot(&taken, &ids, kit.as_ref()); // whole, it can be taken and grafted, as it was on the robot
        self.log
            .severed
            .push(format!("robot {}", k.strip_suffix(['L', 'R']).unwrap_or(k)));
        let leg = is_leg(k);
        self.emit(
            "zsever",
            ev!["p" => p0, "what" => if leg { "leg" } else { "arm" }, "dir" => dir],
        );
        self.emit(
            "melt",
            ev!["pts" => vec![p0, p0], "v" => V3::ZERO, "dir" => dir, "s" => 5.0],
        );
        if leg {
            self.crawl_mob(zid);
        }
    }
    /// A leg gone: down on its front, pulling itself along.
    pub fn crawl_mob(&mut self, zid: MobId) {
        if self.mobs.get(zid).crawl {
            return;
        }
        self.zm(zid).crawl = true;
        let min = CoefficientCombineRule::Min;
        let (col, root, stand_in) = {
            let z = self.mobs.get(zid);
            (z.col, z.root, z.stand_in)
        };
        self.by_col.remove(&col);
        self.world.remove_collider(col);
        let col = self.world.insert_collider(
            ColliderBuilder::ball(0.3)
                .mass(ROBOT_KG as f32)
                .friction(0.0)
                .friction_combine_rule(min)
                .restitution_combine_rule(min)
                .collision_groups(groups(
                    GROUP::MOB,
                    GROUP::GROUND | GROUP::FIGHTER | GROUP::LIMB | GROUP::MONSTER | GROUP::MOB,
                )),
            Some(root),
        );
        self.zm(zid).col = col;
        self.by_col.insert(col, stand_in);
        if !self.mobs.get(zid).rag {
            let b = &mut self.world.bodies[root];
            let t = V3::from(b.translation());
            b.set_translation(V3::new(t.x, 0.3, t.z).r(), true);
            let from: BTreeMap<String, (V3, Q4)> = self
                .mobs
                .get(zid)
                .parts
                .iter()
                .map(|(k, id)| (k.to_string(), (self.parts[id].p, self.parts[id].q)))
                .collect();
            let z = self.zm(zid);
            z.from = from;
            z.rise = 0.0;
            z.limbs = [ArmMem::default(); 2];
            z.mode = "rise";
            z.t = 0.0;
        }
    }
    /// A bolt only scorches a living robot; the shot that ends it burns right through.
    pub fn scorch_mob(&mut self, p: PartId, at: V3, r: f64) {
        let t = (self.time - 0.1) as f32;
        let part = &self.parts[p];
        let g = &part.grid;
        let mut hot = Vec::new();
        g.each(|x, y, z, _, i| {
            if part
                .world(V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64)))
                .distance_to(at)
                < r + V
            {
                hot.push(i);
            }
        });
        let part = &mut self.parts[p];
        for i in hot {
            part.grid.heat[i] = t;
        }
        part.version += 1;
    }
    /// Burn a channel into one part; whatever is no longer joined falls away. A limb burned mostly through comes off.
    pub fn wound_mob(&mut self, p: PartId, at: V3, dir: V3, r: f64, deep: f64) {
        let time = self.time;
        let zid = self.parts[p].z.expect("wound_mob on a part that is not a robot's");
        let mut gone: Vec<(usize, usize, usize, V3)> = Vec::new();
        let mut warm = Vec::new();
        {
            let part = &self.parts[p];
            let g = &part.grid;
            g.each(|x, y, z, _, i| {
                let w = part.world(V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64)));
                let rel = w - at;
                let a = rel.dot(dir);
                if !(-0.1..=deep).contains(&a) {
                    return;
                }
                let d = (rel.length_sq() - a * a).max(0.0).sqrt();
                if d < r {
                    gone.push((x, y, z, w));
                } else if d < r + V * 1.3 {
                    warm.push(i);
                }
            });
        }
        {
            let g = &mut self.parts[p].grid;
            for i in warm {
                g.heat[i] = (time - 0.2) as f32;
            }
            for &(x, y, z, _) in &gone {
                g.set(x, y, z, 0);
            }
        }
        if !gone.is_empty() {
            let pts: Vec<V3> = gone.iter().map(|g| g.3).collect();
            self.emit("melt", ev!["pts" => pts, "v" => V3::ZERO, "dir" => dir, "s" => 6.0]);
        }
        {
            let g = &mut self.parts[p].grid;
            let c = g.components();
            if c.sizes.len() > 1 {
                let keep = first_max(&c.sizes) as i16;
                for i in 0..c.label.len() {
                    if g.mat[i] != 0 && c.label[i] != keep {
                        let (x, y, z) = (i % g.nx, (i / g.nx) % g.ny, i / (g.nx * g.ny));
                        g.set(x, y, z, 0);
                    }
                }
            }
        }
        self.parts[p].version += 1;
        let role = self.parts[p].role.clone();
        if !self.mobs.get(zid).alive || self.mobs.get(zid).parts.get(&role) != Some(p) {
            return;
        }
        let part = &self.parts[p];
        if (part.grid.count as f64) < part.start as f64 * 0.45 {
            if chain(&role).is_some() {
                self.sever_mob(zid, &role, dir);
            } else {
                self.kill_mob(zid, MobHow::new("pierce", at, dir, 0.3));
            }
        }
    }

    // ================================================================ the end: cut in two, smashed, or holed, and then a ragdoll
    /// Each group of a part's cubes in `ids` leaves it as its own piece of the same robot (JS shards inside killMob).
    fn mob_shards(
        &mut self,
        zid: MobId,
        p: PartId,
        ids: &[i16],
        label: &[i16],
        extra: &mut Vec<(String, Vec<PartId>)>,
    ) {
        for &id in ids {
            let g = self.parts[p].grid.extract(label, id);
            let (role, dens, pos, q, pp, pq) = {
                let s = &self.parts[p];
                (s.role.clone(), s.dens, s.p, s.q, s.pp, s.pq)
            };
            let n = self.parts.make(g, Owner::Z, &role);
            let np = &mut self.parts[n];
            np.z = Some(zid);
            np.dens = dens;
            np.p = pos;
            np.q = q;
            np.pp = pp;
            np.pq = pq;
            np.refresh();
            self.parts.add(n);
            match extra.iter_mut().find(|(r, _)| *r == role) {
                Some(e) => e.1.push(n),
                None => extra.push((role, vec![n])),
            }
        }
    }
    pub fn kill_mob(&mut self, zid: MobId, how: MobHow) {
        if !self.mobs.get(zid).alive {
            return;
        }
        {
            let z = self.zm(zid);
            z.alive = false;
            z.eye = 0.0;
            z.grab = 0.0;
            z.hp = 0.0;
        }
        if self.systems.is_some() {
            self.ship.wrecks += 1; // in the ship, haulers take its scrap back to the pile
        }
        let time = self.time;
        let pmap = self.mobs.get(zid).parts.clone();
        let dir = how.dir.set_y(0.0).normalize();
        let base = {
            let rb = pmap
                .get("pelvis")
                .and_then(|p| self.parts[p].rb)
                .unwrap_or(self.mobs.get(zid).root);
            V3::from(self.world.bodies[rb].linvel())
        };
        let mut extra: Vec<(String, Vec<PartId>)> = Vec::new();
        let mut cut: Option<(V3, V3)> = None;
        let world_cubes = |part: &crate::core::Part| {
            let g = &part.grid;
            let mut v = Vec::new();
            g.each(|x, y, z, _, i| {
                v.push((
                    x,
                    y,
                    z,
                    i,
                    part.world(V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64))),
                ))
            });
            v
        };
        if how.kind == "cut" {
            // one plane through everything: the layer it passed through melts, each side becomes its own pieces
            let n = how.n.unwrap_or(dir.cross(UP)).normalize();
            let o = how.at;
            let mut melt = Vec::new();
            for (_, p) in pmap.iter() {
                let cubes = world_cubes(&self.parts[p]);
                let g = &mut self.parts[p].grid;
                let mut label = vec![-1i16; g.mat.len()];
                let mut hi = 0;
                for (x, y, z, i, w) in cubes {
                    let d = (w - o).dot(n);
                    if d.abs() < 0.05 {
                        g.set(x, y, z, 0);
                        if melt.len() < 60 {
                            melt.push(w);
                        }
                        for (a, b, c) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                            let (qx, qy, qz) = (x as i64 + a, y as i64 + b, z as i64 + c);
                            if g.get(qx, qy, qz) != 0 {
                                let j = g.i(qx as usize, qy as usize, qz as usize);
                                g.heat[j] = time as f32;
                            }
                        }
                    } else {
                        label[i] = if d > 0.0 { 1 } else { 0 };
                        if d > 0.0 {
                            hi += 1;
                        }
                    }
                }
                if hi > 0 && hi < g.count {
                    self.mob_shards(zid, p, &[1], &label, &mut extra);
                }
            }
            if !melt.is_empty() {
                self.emit("melt", ev!["pts" => melt, "v" => base, "dir" => dir, "s" => 8.0]);
            }
            cut = Some((n, o));
            let z = self.zm(zid);
            z.cut_n = Some(n);
            z.cut_o = Some(o);
        } else if how.kind == "blunt" {
            let r = ((if how.size != 0.0 { how.size } else { 0.6 }) * 0.75).max(0.45);
            let c = how.at.add_scaled(dir, r * 0.3);
            let mut seeds = Vec::with_capacity(16);
            for _ in 0..16 {
                let s = rand3(self).scale(r * 1.6);
                seeds.push(c + s);
            }
            let had = self.parts.every().len();
            for (_, p) in pmap.iter() {
                if self.parts[p].p.distance_to(c) < self.parts[p].rad + r {
                    self.shatter(p, c, r, &seeds, dir);
                }
            }
            let fresh: Vec<PartId> = self
                .parts
                .iter()
                .map(|(id, _)| id)
                .filter(|id| id.0 as usize >= had)
                .collect();
            for q in fresh {
                match extra.iter_mut().find(|(r, _)| r == "shards") {
                    Some(e) => e.1.push(q),
                    None => extra.push(("shards".into(), vec![q])),
                }
            }
        } else {
            let r = if how.size != 0.0 { how.size } else { 0.24 };
            let o = how.at.add_scaled(dir, -0.6);
            let mut melt = Vec::new();
            for (_, p) in pmap.iter() {
                let cubes = world_cubes(&self.parts[p]);
                let g = &mut self.parts[p].grid;
                for (x, y, z, i, w) in cubes {
                    let rel = w - o;
                    let a = rel.dot(dir);
                    let d = (rel.length_sq() - a * a).max(0.0).sqrt();
                    if a < 0.0 {
                        continue;
                    }
                    if d < r {
                        g.set(x, y, z, 0);
                        if melt.len() < 50 {
                            melt.push(w);
                        }
                    } else if d < r + V * 1.5 {
                        g.heat[i] = time as f32;
                    }
                }
            }
            if !melt.is_empty() {
                self.emit("melt", ev!["pts" => melt, "v" => base, "dir" => dir, "s" => 9.0]);
            }
        }
        for (k, p) in pmap.iter() {
            if !self.parts.has(p) || self.parts[p].grid.count == 0 {
                if self.parts.has(p) {
                    self.drop_part(p);
                }
                self.zm(zid).parts.remove(k);
                continue;
            }
            let c = self.parts[p].grid.components();
            if c.sizes.len() > 1 {
                let keep = first_max(&c.sizes);
                let mut ids = Vec::new();
                for i in 0..c.sizes.len() {
                    if i != keep {
                        if c.sizes[i] < 6 {
                            let g = &mut self.parts[p].grid;
                            for j in 0..c.label.len() {
                                if c.label[j] == i as i16 && g.mat[j] != 0 {
                                    g.set(j % g.nx, (j / g.nx) % g.ny, j / (g.nx * g.ny), 0);
                                }
                            }
                        } else {
                            ids.push(i as i16);
                        }
                    }
                }
                self.mob_shards(zid, p, &ids, &c.label, &mut extra);
            }
            self.parts[p].refresh();
            self.parts[p].version += 1;
        }
        // bodies for every piece; each joint goes to whichever piece of its part still holds that spot
        let (col, root) = {
            let z = self.mobs.get(zid);
            (z.col, z.root)
        };
        self.by_col.remove(&col);
        self.world.remove_body(root);
        self.zm(zid).root = RigidBodyHandle::invalid();
        let push = match how.kind {
            "blunt" => 5.5,
            "pierce" => 2.2,
            _ => 1.2,
        };
        let left = self.mobs.get(zid).parts.clone();
        let mut all = Vec::new();
        for (_, p) in left.iter() {
            all.push(p);
            if let Some(rb) = self.parts[p].rb {
                let v = V3::from(self.world.bodies[rb].linvel()).add_scaled(dir, push);
                self.world.bodies[rb].set_linvel(v.r(), true);
                self.fit_collider(p, None);
            }
        }
        for (_, list) in &extra {
            all.extend(list.iter().copied());
        }
        let blunt = how.kind == "blunt";
        for &p in &all {
            if self.parts[p].rb.is_some() {
                continue;
            }
            let mut lin = base.add_scaled(dir, push) + V3::new(0.0, if blunt { 2.5 } else { 0.8 }, 0.0);
            if let Some((n, o)) = cut {
                let part = &self.parts[p];
                let d = (part.world(V3::from_array(part.b.mid)) - o).dot(n);
                let s = if d < 0.0 { -1.0 } else { 1.0 }; // JS Math.sign(d) || 1
                lin = lin.add_scaled(n, s * 1.4);
                if s > 0.0 {
                    lin.y += 1.2;
                }
            }
            let ang = rand3(self).scale(if blunt { 9.0 } else { 3.0 });
            let rb = self.body_for(
                p,
                GROUP::RAG,
                GROUP::GROUND | GROUP::MONSTER | GROUP::LIMB,
                Some(lin),
                Some(ang),
            );
            self.parts[p].rb = Some(rb);
            self.world.bodies[rb].set_angular_damping(0.8);
        }
        for (_, j) in std::mem::take(&mut self.zm(zid).jmap) {
            self.world.remove_impulse_joint(j);
        }
        let holds = |s: &Sim, name: &str, at: Option<V3>| -> Option<PartId> {
            let own = left.get(name);
            let mut opts: Vec<PartId> = own.into_iter().collect();
            if let Some((_, l)) = extra.iter().find(|(r, _)| r == name) {
                opts.extend(l.iter().copied());
            }
            let Some(at) = at.filter(|_| opts.len() >= 2) else {
                return if own.is_some_and(|p| s.parts[p].grid.count > 0) {
                    own
                } else {
                    opts.first().copied()
                };
            };
            let mut best = None;
            let mut bd = 0.22;
            for q in opts {
                let qp = &s.parts[q];
                let l = (at - qp.p).apply_quaternion(qp.q.invert());
                if let Some(i) = qp.grid.nearest(l.x, l.y, l.z, bd) {
                    let g = &qp.grid;
                    let (x, y, zz) = (i % g.nx, (i / g.nx) % g.ny, i / (g.nx * g.ny));
                    let d = js_hypot(&[g.lx(x as f64) - l.x, g.ly(y as f64) - l.y, g.lz(zz as f64) - l.z]);
                    if d < bd {
                        bd = d;
                        best = Some(q);
                    }
                }
            }
            best
        };
        self.join_mob(zid, &left, &holds);
        for &p in &all {
            self.parts[p].role = "chunk".into();
        }
        self.mobs.corpses.push(Corpse {
            t: time,
            parts: all,
            sink: None,
            pp: Some(left),
        });
        self.log.robots += 1;
        *self.log.robot_ends.entry(how.kind.to_string()).or_insert(0) += 1;
        let (fpos, aim_yaw, over, fdir) = {
            let f = self.f();
            (f.pos, f.aim_yaw, f.over, f.dir)
        };
        let e = yaw_dir(aim_yaw);
        let side = match cut {
            Some((n, _)) => n.cross(e).normalize(),
            None => yaw_dir(aim_yaw + PI / 2.0),
        };
        let way = if over {
            -1.0
        } else if fdir != 0.0 {
            fdir
        } else {
            1.0
        };
        self.emit(
            "zdie",
            ev![
                "kind" => how.kind,
                "p" => if how.kind == "cut" { fpos.set_y(how.at.y) } else { how.at },
                "at" => how.at,
                "dir" => dir,
                "e" => e,
                "side" => side,
                "R" => 2.7,
                "way" => way,
            ],
        );
    }

    // ================================================================ weapons meeting robots
    /// The blade's sweep this step, checked against every cube of every robot near it. Each robot is struck once per
    /// stroke; the blade does not stop.
    pub fn blade_mobs(&mut self, a0: [V3; 2], a1: [V3; 2], live: bool) {
        if !live {
            return;
        }
        let w = self.who;
        let (mode, stamp, fpos, aim_yaw) = {
            let f = &self.crew[w].f;
            (f.mode, f.stamp as i32, f.pos, f.aim_yaw)
        };
        let kind = if mode == "thrust" { "pierce" } else { "cut" };
        // a stronger sword arm cuts deeper and shoves harder (1 without a part tree: crate::graft)
        let arm = self.arm_power(w, -1.0);
        // a light cut with sword and shield (fighter::cross) does less
        let light = if mode == "swing" && crate::fighter::crossing(&self.crew[w].f) { crate::fighter::cross::HARM } else { 1.0 };
        let harm = harm_of(mode).unwrap_or(3.0) * arm * light;
        for zid in self.mobs.live.clone() {
            let z = self.mobs.get(zid);
            if !z.alive || z.hit_by == stamp || z.pos.distance_to(fpos) > 3.6 {
                continue;
            }
            let mut hit: Option<(PartId, V3, V3, V3)> = None;
            let mut s = 1;
            while s <= 4 && hit.is_none() {
                let (sf, sp) = (s as f64 / 4.0, (s - 1) as f64 / 4.0);
                let a = a0[0].lerp(a1[0], sf);
                let b = a0[1].lerp(a1[1], sf);
                let a_was = a0[0].lerp(a1[0], sp);
                let b_was = a0[1].lerp(a1[1], sp);
                let mut i = 0;
                while i <= 14 && hit.is_none() {
                    let q = a.lerp(b, i as f64 / 14.0);
                    for (_, p) in self.mobs.get(zid).parts.iter() {
                        let part = &self.parts[p];
                        if part.p.distance_to(q) > part.rad + 0.1 || !self.cell_at(p, q) {
                            continue;
                        }
                        let was = a_was.lerp(b_was, i as f64 / 14.0);
                        hit = Some((p, q, q - was, (b - a).normalize()));
                        break;
                    }
                    i += 1;
                }
                s += 1;
            }
            let Some((hp, hq, mv, along)) = hit else {
                continue;
            };
            self.zm(zid).hit_by = stamp;
            let dir = if kind == "pierce" {
                along
            } else if mv.length_sq() > 1e-6 {
                mv.normalize()
            } else {
                yaw_dir(aim_yaw)
            };
            let mut n = along.cross(dir);
            if n.length_sq() < 1e-4 {
                n = dir.cross(UP);
            }
            let n = n.normalize();
            self.log.met.push(format!("{mode} robot"));
            self.emit(
                "slice",
                ev!["p" => hq, "dir" => dir, "s" => 9.0, "J" => 40.0, "what" => "robot"],
            );
            self.emit(
                "melt",
                ev!["pts" => vec![hq, hq, hq], "v" => V3::ZERO, "dir" => dir, "s" => 9.0],
            );
            if kind == "pierce" {
                self.wound_mob(hp, hq, dir, 0.1, 0.45);
            }
            self.hurt_mob(
                zid,
                harm,
                MobHow {
                    kind,
                    at: hq,
                    dir,
                    n: Some(n),
                    part: Some(hp),
                    size: 0.26,
                },
            );
            let z = self.mobs.get(zid);
            if z.alive && !z.rag {
                let root = z.root;
                self.mob_set(zid, "recoil");
                self.world.bodies[root].apply_impulse(dir.set_y(0.0).scale(ROBOT_KG * 1.6 * arm.sqrt()).r(), true);
            }
        }
    }
    /// Is there a cube of this part at (or next to) the world point w?
    pub fn cell_at(&self, p: PartId, w: V3) -> bool {
        let part = &self.parts[p];
        let g = &part.grid;
        let l = (w - part.p).apply_quaternion(part.q.invert()) / V;
        let x = (l.x + g.ox).floor() as i64;
        let y = (l.y + g.oy).floor() as i64;
        let z = (l.z + g.oz).floor() as i64;
        for c in -1..=1 {
            for b in -1..=1 {
                for a in -1..=1 {
                    if g.seen(x + a, y + b, z + c) != 0 {
                        return true;
                    }
                }
            }
        }
        false
    }
    /// The mallet head passing from a to b: every robot it meets is struck in full, and the head keeps going.
    pub fn pound_mobs(&mut self, a: V3, b: V3, power: f64) {
        let w = self.who;
        let (mode, stamp, aim_yaw, over, fdir) = {
            let f = &self.crew[w].f;
            (f.mode, f.stamp as i32, f.aim_yaw, f.over, f.dir)
        };
        let slam = mode == "leap";
        let mv = b - a;
        let u = yaw_dir(aim_yaw);
        let dir = if slam || over {
            u
        } else {
            u.add_scaled(
                yaw_dir(aim_yaw + PI / 2.0),
                (if fdir != 0.0 { fdir } else { 1.0 }) * 0.6,
            )
            .normalize()
        };
        for zid in self.mobs.live.clone() {
            let z = self.mobs.get(zid);
            if !z.alive || z.hit_by == stamp || z.pos.distance_to(b) > 2.2 {
                continue;
            }
            let mut at = None;
            let mut hit = None;
            let mut i = 1;
            while i <= 3 && at.is_none() {
                let c = a.add_scaled(mv, i as f64 / 3.0);
                for (_, p) in self.mobs.get(zid).parts.iter() {
                    let part = &self.parts[p];
                    if part.p.distance_to(c) > part.rad + 0.3 {
                        continue;
                    }
                    at = self.touch(p, c, 0.3);
                    if at.is_some() {
                        hit = Some(p);
                        break;
                    }
                }
                i += 1;
            }
            let Some(at) = at else { continue };
            self.zm(zid).hit_by = stamp;
            self.log.met.push(format!("{mode} robot"));
            self.emit(
                "pound",
                ev!["p" => at, "dir" => dir, "power" => power * 0.6, "what" => "robot"],
            );
            self.hurt_mob(
                zid,
                (if slam { HARM::LEAP } else { HARM::MALLET }) * power,
                MobHow::new("blunt", at, dir.set_y(0.15), 0.7),
            );
            // the pinch's coil, with its bank full, on what the blow left standing: the joint under the face is
            // crushed and the robot seizes where it stands (pinch.rs) instead of flying
            if self.pinch_mob(zid, hit, at, dir) {
                continue;
            }
            self.knock_mob(zid, dir.scale(7.0 * power).set_y(2.5));
        }
    }
    /// A slam's shock through the floor: robots near it are thrown and hurt.
    pub fn quake_mobs(&mut self, at: V3, scale: f64) {
        let stamp = self.crew[self.who].f.stamp as i32;
        for zid in self.mobs.live.clone() {
            let z = self.mobs.get(zid);
            // a robot this blow has struck already (a pinched one seized where it stands) is not struck again
            if !z.alive || z.hit_by == stamp {
                continue;
            }
            let d = (z.pos - at).set_y(0.0);
            let r = d.length();
            if r > 3.2 {
                continue;
            }
            // (JS normalized d in place, so the blow's dir below starts from the thrown speed, not from d)
            let kv = d.normalize().scale((3.2 - r) * 2.0 * scale + 1.0).set_y(3.0 * scale);
            self.knock_mob(zid, kv);
            let zp = self.mobs.get(zid).pos;
            self.hurt_mob(
                zid,
                HARM::QUAKE * scale * (1.4 - (r / 3.2) * 0.8),
                MobHow::new("blunt", zp.set_y(0.8), kv.set_y(0.4), 0.6),
            );
        }
    }
    /// A bolt into a robot's part.
    pub fn shot_mob(&mut self, p: PartId, at: V3, dir: V3, amount: f64, r: f64) {
        let zid = self.parts[p].z.expect("shot_mob on a part that is not a robot's");
        let (rag, root, alive) = {
            let z = self.mobs.get(zid);
            (z.rag, z.root, z.alive)
        };
        if !rag && let Some(b) = self.world.bodies.get_mut(root) {
            b.apply_impulse(dir.set_y(0.0).scale((amount * 50.0).min(90.0)).r(), true);
        }
        self.scorch_mob(p, at, r);
        if alive {
            self.hurt_mob(
                zid,
                amount,
                MobHow {
                    kind: "pierce",
                    at,
                    dir,
                    n: None,
                    part: Some(p),
                    size: 0.26,
                },
            );
        }
    }
    /// The giant's killing blow reaches anything else in its way. plane: the cut's, for a cut.
    pub fn finish_mobs(&mut self, f: &How, plane: Option<&Plane>) {
        for zid in self.mobs.live.clone() {
            let z = self.mobs.get(zid);
            if !z.alive {
                continue;
            }
            let c = z.pos.set_y(1.1);
            if let Some(pl) = plane {
                let d = c - pl.from;
                let along = d.dot(pl.e);
                let off = d.dot(pl.n);
                if along > 0.3 && d.length() < pl.r && off.abs() < 0.7 {
                    self.kill_mob(
                        zid,
                        MobHow {
                            kind: "cut",
                            at: c.add_scaled(pl.n, -off),
                            dir: pl.side,
                            n: Some(pl.n),
                            part: None,
                            size: 0.0,
                        },
                    );
                }
            } else if f.kind == "blunt" {
                if c.distance_to(f.at) < (if f.size != 0.0 { f.size } else { 1.6 }) + 1.8 {
                    let dir = (c - f.at).set_y(0.3).normalize();
                    self.kill_mob(zid, MobHow::new("blunt", c, dir, 0.8));
                }
            } else {
                let d = c - f.at;
                let a = d.dot(f.dir);
                if a > -0.5
                    && a < 14.0
                    && d.add_scaled(f.dir, -a).length() < (if f.size != 0.0 { f.size } else { 0.55 }) + 0.45
                {
                    self.kill_mob(zid, MobHow::new("pierce", f.at.add_scaled(f.dir, a), f.dir, 0.3));
                }
            }
        }
    }
    /// A robot coming in to swipe, as the bound fighter would see it.
    pub fn mob_threat(&self) -> Option<MobThreat> {
        let fpos = self.f().pos;
        let mut best: Option<MobThreat> = None;
        for z in self.mobs.alive() {
            if z.rag || (z.mode != "reach" && !(z.mode == "swipe" && z.t < 0.13)) {
                continue;
            }
            let d = (z.pos - fpos).set_y(0.0);
            if d.length() > 2.3 {
                continue;
            }
            let t = if z.mode == "reach" {
                (0.7 - z.t).max(0.0) + 0.13
            } else {
                0.13 - z.t
            };
            if best.is_none_or(|b| t < b.t) {
                best = Some(MobThreat {
                    t,
                    yaw: yaw_of(d),
                    h: 1.3,
                    rb: z.root,
                    name: "robot",
                    sg: 1.0,
                });
            }
        }
        best
    }

    // ================================================================ pose: slumped, lopsided, arms out in front
    /// JS poseMob's `set`: a part placed, eased in from where it lay while the robot gets up.
    fn place_mob_part(&mut self, zid: MobId, k: &str, p: V3, q: Q4) {
        let z = self.mobs.get(zid);
        let Some(id) = z.parts.get(k) else { return };
        let (p, q) = match z.from.get(k) {
            Some(&(fp, fq)) if z.rise < 1.0 => {
                let e = z.rise * z.rise * (3.0 - 2.0 * z.rise);
                (fp.lerp(p, e), fq.slerp(q, e))
            }
            _ => (p, q),
        };
        self.parts[id].place(p, q);
    }
    pub fn pose_mob(&mut self, zid: MobId) {
        {
            let z = self.mobs.get(zid);
            if z.rag || !z.alive {
                return;
            }
        }
        let w = self.who;
        let (fpos, fair) = (self.crew[w].f.pos, self.crew[w].f.air);
        let root = self.mobs.get(zid).root;
        let (rp, vel) = {
            let b = &self.world.bodies[root];
            (V3::from(b.translation()), V3::from(b.linvel()).set_y(0.0))
        };
        let z = self.zm(zid);
        z.pos = V3::new(rp.x, 0.0, rp.z);
        let (yaw, mode, t) = (z.yaw, z.mode, z.t);
        let fwd = yaw_dir(yaw);
        let left = yaw_dir(yaw + PI / 2.0);
        let tt = self.time + self.mobs.get(zid).seed;
        let reach = if mode == "reach" { (t / 0.5).min(1.0) } else { 0.0 };
        let swipe = if mode == "swipe" { (t / 0.18).min(1.0) } else { 0.0 };
        let hold = mode == "hold";
        let doze = if mode == "doze" { 1.0 } else { 0.0 };
        if self.mobs.get(zid).crawl {
            return self.pose_crawl(zid, fwd, left, tt);
        }
        let sz = self.mob_sizes(zid);
        let z = self.zm(zid);
        let pos = z.pos;
        z.gait.step(DT, pos, vel, yaw, 0.24, 0.0);
        let lean = fwd
            .scale(0.3 + 0.12 * doze + 0.4 * swipe - 0.28 * reach + if hold { 0.15 } else { 0.0 })
            .add_scaled(left, z.limp * 0.07 + (tt * 1.3).sin() * 0.05 * (1.0 - doze * 0.5))
            .add_scaled(vel, 0.04);
        z.ls = Some(match z.ls {
            Some(ls) => ls.lerp(lean, 0.2),
            None => lean,
        });
        let l = z.ls.unwrap();
        let mut hip = pos;
        let gt = &z.gait;
        // the hips as high as its shorter leg holds them (a lopsided robot limps on it)
        hip.y = 0.98 * sz.leg()
            - 0.05 * doze
            - if gt.going {
                gt.mid() * 0.06 + (gt.side() * z.limp).max(0.0) * 0.05
            } else {
                0.0
            };
        z.tw += ((if swipe != 0.0 { -0.5 + swipe } else { reach * -0.25 }) + (tt * 0.7).sin() * 0.1 - z.tw) * 0.15;
        let tw = z.tw;
        let tilt = UP.add_scaled(l, 0.9).normalize();
        let pq = frame(UP.add_scaled(l, 0.3).normalize(), yaw_dir(yaw - tw * 0.3));
        let tq = frame(tilt, yaw_dir(yaw + tw));
        self.place_mob_part(zid, "pelvis", hip, pq);
        let waist = hip.add_scaled(tilt, 0.16 * sz.hips);
        self.place_mob_part(zid, "torso", waist, tq);
        let neck = waist.add_scaled(tilt, 0.71 * sz.torso);
        let awake = mode != "doze" && mode != "stall";
        let look = fpos.set_y(1.4 + fair) - neck;
        let ly = if awake {
            clamp(wrap(yaw_of(look) - yaw - tw), -1.0, 1.0)
        } else {
            (tt * 0.4).sin() * 0.3
        };
        let z = self.zm(zid);
        let nod_to = if doze != 0.0 {
            0.85
        } else if mode == "stall" {
            0.6
        } else if reach != 0.0 || swipe != 0.0 {
            -0.15
        } else {
            0.32
        };
        z.nod += (nod_to + z.jerk * -0.5 - z.nod) * 0.08;
        let (nod, roll, jerk) = (z.nod, z.roll, z.jerk);
        self.place_mob_part(
            zid,
            "head",
            neck,
            tq.multiply(yaw_q(ly))
                .multiply(turn_x(nod))
                .multiply(turn_z(roll + (tt * 1.1).sin() * 0.12 + jerk * 0.3)),
        );
        let zpos = pos;
        // where a cutter's laser points while it aims and fires
        let aim = self.mobs.get(zid).laser.filter(|_| matches!(mode, "aim" | "fire")).map(|l| l.aim);
        for s in [1.0f64, -1.0] {
            let (n, side) = if s > 0.0 { ("L", 0) } else { ("R", 1) };
            let sh = waist + V3::new(s * 0.47, 0.56, 0.0).scale(sz.torso).apply_quaternion(tq);
            let ar = sz.reach(side);
            let sway = (tt * 2.0 + s).sin() * 0.07;
            let hand = if doze != 0.0 || mode == "stall" {
                sh + V3::new(s * 0.12 + sway, -0.95, 0.16).scale(ar).apply_quaternion(tq) // hanging
            } else if side == 1
                && let Some(a) = aim
            {
                sh.add_scaled(a, 1.07 * ar * 0.96) // a cutter's laser arm held out straight along its aim
            } else if hold {
                fpos.set_y(1.25 + fair)
                    .add_scaled(yaw_dir(yaw_of(fpos - zpos) + PI / 2.0), s * 0.22) // hands on the fighter
            } else {
                let out = sh
                    .add_scaled(fwd, 0.8 * ar)
                    .add_scaled(left, (-s * 0.06 + sway * 0.5) * ar)
                    .set_y(sh.y - 0.12 * ar + (tt * 2.6 + s).sin() * 0.04 * ar);
                let up = sh.add_scaled(fwd, 0.45 * ar).add_scaled(left, s * 0.3 * ar).set_y(sh.y + 0.5 * ar);
                let down = sh.add_scaled(fwd, 0.85 * ar).add_scaled(left, -s * 0.2 * ar).set_y(sh.y - 0.55 * ar);
                if swipe != 0.0 {
                    up.lerp(down, swipe)
                } else {
                    out.lerp(up, reach)
                }
            };
            let mem = &mut self.zm(zid).limbs[side];
            let (mid, _end) = knee(
                sh,
                hand,
                0.47 * sz.uarm[side],
                0.6 * sz.farm[side],
                V3::new(s * 0.9, -0.7, -0.5).apply_quaternion(tq),
                Some(&mut mem.n),
            );
            mem.u = Some(follow(mem.u, (sh - mid).normalize(), fwd));
            mem.f = Some(follow(mem.f, (mid - _end).normalize(), fwd));
            let (mu, mf) = (mem.u.unwrap(), mem.f.unwrap());
            self.place_mob_part(zid, &format!("uarm{n}"), sh, mu);
            self.place_mob_part(zid, &format!("farm{n}"), mid, mf);
            if side == 1 {
                self.aim_lens(zid, mid, mf);
            }
            let gt = &self.mobs.get(zid).gait;
            let f = gt.feet[side];
            let hj = hip + V3::new(s * 0.15, -0.06, 0.0).scale(sz.hips).apply_quaternion(pq);
            let ank = gt.ankle(&f);
            let (lmid, lend) = knee(hj, ank, 0.47 * sz.thigh[side], 0.5 * sz.shin[side], fwd.add_scaled(left, s * 0.25), None);
            self.place_mob_part(zid, &format!("thigh{n}"), hj, frame((hj - lmid).normalize(), fwd));
            self.place_mob_part(zid, &format!("shin{n}"), lmid, frame((lmid - lend).normalize(), fwd));
            self.place_mob_part(zid, &format!("foot{n}"), lend, yaw_q(f.yaw).multiply(turn_x(f.pitch)));
        }
        let z = self.zm(zid);
        if z.rise < 1.0 {
            z.rise += DT / 0.7;
        }
    }
    /// A robot's sizes from its kit (MobSizes::ONE for the plain robot).
    pub fn mob_sizes(&self, zid: MobId) -> MobSizes {
        self.mobs.get(zid).kit.as_ref().map_or(MobSizes::ONE, |b| MobSizes::of(b, &self.body.tune))
    }
    /// Face down, head up, dragging itself on its hands.
    fn pose_crawl(&mut self, zid: MobId, fwd: V3, left: V3, tt: f64) {
        let fpos = self.f().pos;
        let (pos, roll) = (self.mobs.get(zid).pos, self.mobs.get(zid).roll);
        let ax = fwd.set_y(0.28).normalize();
        let down = V3::new(0.0, -1.0, 0.0);
        let sz = self.mob_sizes(zid);
        let hip = pos.set_y(0.24 * sz.torso);
        let pq = frame(fwd.set_y(0.12).normalize(), down);
        let tq = frame(ax, down);
        self.place_mob_part(zid, "pelvis", hip, pq);
        let waist = hip.add_scaled(ax, 0.16 * sz.hips);
        self.place_mob_part(zid, "torso", waist, tq);
        let neck = waist.add_scaled(ax, 0.71 * sz.torso);
        let look = fpos.set_y(1.0) - neck;
        self.place_mob_part(
            zid,
            "head",
            neck,
            frame(UP.add_scaled(fwd, 0.5).normalize(), yaw_dir(yaw_of(look))).multiply(turn_z(roll * 0.5)),
        );
        for s in [1.0f64, -1.0] {
            let (n, side) = if s > 0.0 { ("L", 0) } else { ("R", 1) };
            let sh = waist + V3::new(s * 0.47, 0.56, 0.0).scale(sz.torso).apply_quaternion(tq);
            let ph = tt * 1.7 + if s > 0.0 { 0.0 } else { PI };
            let hand = sh
                .add_scaled(fwd, 0.3 + 0.3 * ph.sin())
                .add_scaled(left, s * 0.22)
                .set_y(0.05 + ph.cos().max(0.0) * 0.12);
            let mem = &mut self.zm(zid).limbs[side];
            let (mid, end) = knee(sh, hand, 0.47 * sz.uarm[side], 0.6 * sz.farm[side], UP.add_scaled(left, s * 0.6), Some(&mut mem.n));
            mem.u = Some(follow(mem.u, (sh - mid).normalize(), fwd));
            mem.f = Some(follow(mem.f, (mid - end).normalize(), fwd));
            let (mu, mf) = (mem.u.unwrap(), mem.f.unwrap());
            self.place_mob_part(zid, &format!("uarm{n}"), sh, mu);
            self.place_mob_part(zid, &format!("farm{n}"), mid, mf);
            let hj = hip + V3::new(s * 0.15, -0.06, 0.0).scale(sz.hips).apply_quaternion(pq);
            let foot = hip
                .add_scaled(fwd, -0.95)
                .add_scaled(left, s * (0.22 + (tt + s).sin() * 0.04))
                .set_y(0.08);
            let (lmid, lend) = knee(hj, foot, 0.47 * sz.thigh[side], 0.5 * sz.shin[side], UP.negate(), None);
            self.place_mob_part(zid, &format!("thigh{n}"), hj, frame((hj - lmid).normalize(), down));
            self.place_mob_part(zid, &format!("shin{n}"), lmid, frame((lmid - lend).normalize(), down));
            self.place_mob_part(zid, &format!("foot{n}"), lend, frame(fwd.negate(), down));
        }
        let z = self.zm(zid);
        if z.rise < 1.0 {
            z.rise += DT / 0.7;
        }
    }

}

/// The index of the first biggest size (JS sizes.indexOf(Math.max(...sizes))).
fn first_max(sizes: &[usize]) -> usize {
    let mx = sizes.iter().copied().max().unwrap_or(0);
    sizes.iter().position(|&s| s == mx).unwrap_or(0)
}
