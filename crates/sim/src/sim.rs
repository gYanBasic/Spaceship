//! The whole fight, with no rendering (src/sim.js). Nothing here scripts an outcome: attacks are forces and
//! intentions, and whatever meets, meets.
//!
//! `Sim` holds the shared state of every subsystem. The JS mixins (monster, fighter, contact, arms, mobs, mines, ship)
//! became `impl Sim` blocks in their own files, each keeping its own state in its own struct here (`monster`, `crew`,
//! `arms`, `mobs`, `mines`, `ship`). How that fits together is in crates/sim/DESIGN.md.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::f64::consts::PI;

use rapier3d::prelude::*;

use crate::arms::{self, Arms, How};
use crate::core::{DT, GROUP, Owner, Part, PartId, Parts, groups};
use crate::fighter::{Clash, Crew, Fighter, Sword};
use crate::map::{Box3, BoxOf, Machine, RayHit, ShipMap, Spot, map_named};
use crate::math::{Q4, Rng, UP, V3, Z, clamp, yaw_dir};
use crate::charges::Charges;
use crate::pinch::Pinch;
use crate::ablate::Ablate;
use crate::whips::Whips;
use crate::mobs::Mobs;
use crate::monster::{HULL_I, HULL_KG, Monster};
use crate::places::{Solid, Start};
use crate::ship::Ship;
use crate::systems::Systems;
use crate::voxels::{TOUGH, V};

use crate::places::{deep, hall};

/// A place with ground at any height: its solids, where a fighter starts; the giant waits in a pen far off.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub name: &'static str,
    pub solids: fn() -> Vec<Solid>,
    pub start: fn() -> Start,
    pub pen: f64,
}

/// The places with ground at any height (JS PLACES).
pub const PLACES: [Place; 3] = [
    // a pit 24 m deep with a spiral ramp (places/deep.rs)
    Place {
        name: "deep",
        solids: deep::solids,
        start: deep::start,
        pen: 75.0,
    },
    // the great hall, a look test after reference #49 (places/hall.rs)
    Place {
        name: "hall",
        solids: hall::solids,
        start: hall::start,
        pen: 420.0,
    },
    // the climbing test: ledges, a ladder up a tower, a machine to climb onto (climb/place.rs)
    Place {
        name: "climb",
        solids: crate::climb::place::solids,
        start: crate::climb::place::start,
        pen: 200.0,
    },
];
pub fn place_named(name: &str) -> Option<Place> {
    PLACES.iter().find(|p| p.name == name).copied()
}

/// The settings (JS DEFAULTS, merged with what `new Sim(cfg)` was given).
#[derive(Clone, Debug)]
pub struct Cfg {
    /// seconds before the fighter notices a limb coming
    pub reaction: f64,
    /// plasma heat: how cheaply cubes melt
    pub heat: f64,
    /// kg
    pub sword_mass: f64,
    /// body weight behind the slam and the shield bash
    pub force: f64,
    /// grip and balance of the fighter
    pub footing: f64,
    /// monster limb weight, multiplier
    pub limb_mass: f64,
    /// monster armour, multiplier
    pub toughness: f64,
    /// how hard the monster swings
    pub speed: f64,
    /// how hard the monster is to move or stagger
    pub poise: f64,
    /// monster health, multiplier
    pub life: f64,
    /// auto | across | down: which way the sword swings
    pub stroke: String,
    /// how many small robots to keep in the arena (the page starts with 6)
    pub mobs: usize,
    /// any | tail | claw | wing | leg | swat | guard | none
    pub foe: String,
    /// fighters in the arena; each is driven by its own player
    pub players: usize,
    /// gravity as a multiple of normal (in the ship the engine throttle sets it instead)
    pub gravity: f64,
    /// air in the open places (arena, deep room, great hall); the ship keeps it per room. B vents it to test the
    /// lightning charges, which need air.
    pub air: bool,
    /// arena: the open disc of the first demo | ship: the rooms, doors and machines in data/rooms.json | deep: a pit
    /// 24 m deep with a spiral ramp | hall: the great hall
    pub map: String,
    /// the weapon the first fighters start with (sword when unset)
    pub arm: Option<String>,
    /// the dice: every Math.random of the JS draws from this seed (Rust only; same.mjs used 12345)
    pub seed: u32,
    /// enemy robots built from parts of their own (crate::body::Body::robot): scrap ones patched together from
    /// mismatched parts, soldiers and heavies in full proper sets (Rust only; off, every robot is the plain one)
    pub mixed_robots: bool,
    /// with mixed robots, every robot of this one rank (to try one kind out: the graft example's --cutters)
    pub only_rank: Option<&'static str>,
}

impl Default for Cfg {
    fn default() -> Self {
        Cfg {
            reaction: 0.12,
            heat: 1.0,
            sword_mass: 7.0,
            force: 1.0,
            footing: 1.0,
            limb_mass: 1.0,
            toughness: 1.0,
            speed: 1.0,
            poise: 1.0,
            life: 1.0,
            stroke: "auto".into(),
            mobs: 0,
            foe: "any".into(),
            players: 1,
            gravity: 1.0,
            air: true,
            map: "arena".into(),
            arm: None,
            seed: 12345,
            mixed_robots: false,
            only_rank: None,
        }
    }
}

/// One value an event carries.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    N(f64),
    B(bool),
    S(String),
    V(V3),
    Pts(Vec<V3>),
}
impl From<f64> for Val {
    fn from(v: f64) -> Val {
        Val::N(v)
    }
}
impl From<usize> for Val {
    fn from(v: usize) -> Val {
        Val::N(v as f64)
    }
}
impl From<u32> for Val {
    fn from(v: u32) -> Val {
        Val::N(v as f64)
    }
}
impl From<i32> for Val {
    fn from(v: i32) -> Val {
        Val::N(v as f64)
    }
}
impl From<bool> for Val {
    fn from(v: bool) -> Val {
        Val::B(v)
    }
}
impl From<&str> for Val {
    fn from(v: &str) -> Val {
        Val::S(v.to_string())
    }
}
impl From<String> for Val {
    fn from(v: String) -> Val {
        Val::S(v)
    }
}
impl From<&String> for Val {
    fn from(v: &String) -> Val {
        Val::S(v.clone())
    }
}
impl From<V3> for Val {
    fn from(v: V3) -> Val {
        Val::V(v)
    }
}
impl From<Vec<V3>> for Val {
    fn from(v: Vec<V3>) -> Val {
        Val::Pts(v)
    }
}

/// Something that happened this step, for the view, the sound and the checks: its type, whose it was (the bound
/// fighter's crew index, JS `who`), and named values (JS spread them into the object).
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub kind: &'static str,
    pub who: usize,
    pub data: Vec<(&'static str, Val)>,
}
impl Event {
    pub fn get(&self, k: &str) -> Option<&Val> {
        self.data.iter().find(|(n, _)| *n == k).map(|(_, v)| v)
    }
    pub fn num(&self, k: &str) -> Option<f64> {
        match self.get(k)? {
            Val::N(v) => Some(*v),
            _ => None,
        }
    }
    pub fn v3(&self, k: &str) -> Option<V3> {
        match self.get(k)? {
            Val::V(v) => Some(*v),
            _ => None,
        }
    }
    pub fn text(&self, k: &str) -> Option<&str> {
        match self.get(k)? {
            Val::S(v) => Some(v),
            _ => None,
        }
    }
    pub fn flag(&self, k: &str) -> Option<bool> {
        match self.get(k)? {
            Val::B(v) => Some(*v),
            _ => None,
        }
    }
}

/// The counters the checks read (JS sim.log). Fields the JS added later are here from the start.
#[derive(Clone, Debug, Default)]
pub struct Log {
    pub cut: usize,
    pub severed: Vec<String>,
    pub plan: Vec<String>,
    pub met: Vec<String>,
    pub shield: Vec<String>,
    pub contest: Vec<String>,
    pub shove: Vec<String>,
    pub fell: bool,
    pub shock: f64,
    pub disarmed: bool,
    pub stagger: u32,
    pub toppled: u32,
    pub sprung: u32,
    pub pushed: f64,
    pub tilt: f64,
    pub down: bool,
    pub harm: f64,
    pub finish: Option<String>,
    pub blasts: u32,
    pub dragged: u32,
    pub robot_hits: u32,
    pub robots_down: u32,
    pub robots: u32,
    pub robot_ends: BTreeMap<String, u32>,
}

/// Speed energy a blade loses per cube it pushes aside.
const DRAG: f64 = 1.5;
/// A limp body swings naturally when its limbs get lighter toward the ends.
fn heft(role: &str) -> Option<f64> {
    Some(match role {
        "pelvis" => 0.28,
        "torso" => 0.1,
        "thigh" => 0.32,
        "shin" => 0.07,
        "foot" => 0.03,
        "uarm" => 0.1,
        "farm" => 0.045,
        "head" => 0.05,
        _ => return None,
    })
}

/// Where the blade meets a part: relative motion, effective mass and the energy there is to spend.
#[derive(Clone, Copy, Debug)]
pub struct Meeting {
    pub p: V3,
    pub rel: V3,
    pub s: f64,
    pub dir: V3,
    pub m: f64,
    pub share: f64,
    /// `E` of the JS
    pub e: f64,
    /// the part's own speed there
    pub v: V3,
}

/// A body's motion: linear and angular speed, and its centre of mass.
#[derive(Clone, Copy, Debug)]
pub struct Vel {
    pub l: V3,
    pub a: V3,
    pub c: V3,
}

pub struct Sim {
    pub cfg: Cfg,
    pub events: Vec<Event>,
    pub world: PhysicsWorld,
    pub time: f64,
    /// steps taken (JS tick)
    pub tick: u64,
    /// the dice (JS Math.random): draw with `random()`
    pub rng: Rng,
    /// the gravity in force, as a multiple of normal: see pull()
    pub g_now: f64,
    /// the arena's roof, made the first time gravity drops
    pub lid: Option<ColliderHandle>,
    pub parts: Parts,
    /// collider -> the part it belongs to (robots' capsules point at a bare stand-in part, see mobs.rs)
    pub by_col: HashMap<ColliderHandle, PartId>,
    pub log: Log,
    /// a place with ground at any height (the deep room, the great hall)
    pub place: Option<Place>,
    /// JS `deep`: true in any place with ground at any height
    pub deep: bool,
    pub deep_solids: Vec<Solid>,
    /// the carriers' cars (climb::gear), moved by the tick
    pub cars: Vec<crate::climb::gear::Car>,
    /// the arena's floor (in a place: the giant's pen)
    pub ground: ColliderHandle,
    pub ground_body: RigidBodyHandle,
    /// the body every wall, machine, door and solid hangs on
    pub fixed_body: Option<RigidBodyHandle>,
    /// fixed colliders: walls, machines, shut doors, a place's solids. Fighter contacts ignore them
    pub statics: HashSet<ColliderHandle>,
    /// the ship's machines, each with its collider (JS a Map by id, in data order)
    pub machines: Vec<Machine>,
    /// door id -> the slab that holds it shut
    pub door_cols: BTreeMap<String, ColliderHandle>,
    pub map: Option<ShipMap>,
    pub systems: Option<Systems>,
    pub crew: Vec<Crew>,
    /// part trees, loose parts and their tuning, for fighters that graft (crate::body, crate::graft)
    pub body: crate::body::Bodies,
    /// the crew member this page plays
    pub me: usize,
    /// the bound crew member (JS this.F / this.S / this.who): see bind
    pub who: usize,
    /// the bound fighter's weapon (JS this.arm, which also outlives a reset)
    pub arm: &'static str,
    pub monster: Monster,
    pub arms: Arms,
    pub charges: Charges,
    /// every crew member's whip line
    pub whips: Whips,
    pub pinch: Pinch,
    /// every crew member's laser heat
    pub ablate: Ablate,
    pub mobs: Mobs,
    pub ship: Ship,
}

impl Sim {
    pub fn new(cfg: Cfg) -> Sim {
        let ground_body = RigidBodyHandle::invalid();
        let mut s = Sim {
            rng: Rng::new(cfg.seed),
            arm: cfg.arm.as_deref().and_then(arms::arm_named).unwrap_or("sword"),
            cfg,
            events: Vec::new(),
            world: PhysicsWorld::new(),
            time: 0.0,
            tick: 0,
            g_now: 1.0,
            lid: None,
            parts: Parts::default(),
            by_col: HashMap::new(),
            log: Log::default(),
            place: None,
            deep: false,
            deep_solids: Vec::new(),
            cars: Vec::new(),
            ground: ColliderHandle::invalid(),
            ground_body,
            fixed_body: None,
            statics: HashSet::new(),
            machines: Vec::new(),
            door_cols: BTreeMap::new(),
            map: None,
            systems: None,
            crew: Vec::new(),
            body: crate::body::Bodies::default(),
            me: 0,
            who: 0,
            monster: Monster::default(),
            arms: Arms::default(),
            charges: Charges::default(),
            whips: Whips::default(),
            pinch: Pinch::default(),
            ablate: Ablate::default(),
            mobs: Mobs::default(),
            ship: Ship::default(),
        };
        s.reset();
        s
    }
    /// Math.random of the JS.
    pub fn random(&mut self) -> f64 {
        self.rng.next()
    }

    pub fn reset(&mut self) {
        self.world = PhysicsWorld::new();
        self.world.gravity = Vector::new(0.0, -9.81, 0.0);
        self.world.integration_parameters.dt = DT as f32;
        self.world.integration_parameters.num_solver_iterations = 8;
        self.time = 0.0;
        self.lid = None;
        self.g_now = 1.0; // the gravity in force, as a multiple of normal: see pull()
        self.parts = Parts::default();
        self.by_col.clear();
        self.events.clear();
        self.arms = Arms::default();
        self.charges = Charges::default();
        self.whips = Whips::default();
        self.pinch = Pinch::default();
        self.ablate = Ablate::default();
        self.log = Log::default();
        self.place = place_named(&self.cfg.map); // a place with ground at any height (the deep room, the great hall)
        self.deep = self.place.is_some();
        let pen = self.place.map_or(0.0, |p| p.pen);
        self.ground_body = self.world.insert_body(RigidBodyBuilder::fixed());
        self.ground = self.world.insert_collider(
            ColliderBuilder::cuboid(80.0, 20.0, 80.0)
                .translation(Vector::new(
                    if self.deep { (pen + 55.0) as f32 } else { 0.0 },
                    -20.0,
                    0.0,
                )) // such a place has its own floors; this one is the giant's pen
                .friction(0.9)
                .collision_groups(groups(GROUP::GROUND, 0xffff)),
            Some(self.ground_body),
        );
        // the ship: walls and machines are fixed bodies in the ground group, so everything that meets the floor meets
        // them too
        self.statics.clear();
        self.machines.clear();
        self.door_cols.clear();
        self.fixed_body = None;
        self.deep_solids.clear();
        self.cars.clear();
        self.map = if self.deep { None } else { map_named(&self.cfg.map) };
        self.systems = None;
        if self.deep {
            self.build_deep();
            self.make_monster(V3::new(pen, 0.0, 0.0), -PI / 2.0);
        } else if self.map.is_some() {
            self.build_map();
            self.make_ship();
            let s = self
                .map
                .as_ref()
                .and_then(|m| m.rooms.iter().flat_map(|r| r.giant.iter()).next().copied());
            let s = s.unwrap_or(Spot {
                x: 0.0,
                z: 0.0,
                yaw: 0.0,
            });
            self.make_monster(V3::new(s.x, 0.0, s.z), s.yaw);
        } else {
            self.make_monster(V3::ZERO, 0.0);
        }
        self.crew.clear();
        let n = self.cfg.players.max(1);
        for i in 0..n {
            self.make_fighter(i, n);
            self.crew[i].f.aim = V3::ZERO;
        }
        self.me = self.me.min(n - 1);
        self.bind(0);
        self.pose_monster();
        self.make_mobs();
        for id in self.parts.ids() {
            self.parts[id].save();
        }
        self.bind(self.me);
    }
    /// Something happened: tell the view, the sound and the checks. `who` is the bound fighter.
    pub fn emit(&mut self, kind: &'static str, data: Vec<(&'static str, Val)>) {
        self.events.push(Event {
            kind,
            who: self.who,
            data,
        });
    }

    // ================================================================ the ship's rooms (only when cfg.map is 'ship')
    /// Walls and machines become fixed boxes. Machines are unbreakable placeholders for now, each kept by id in
    /// Sim::machines.
    pub fn build_map(&mut self) {
        self.fixed_body = Some(self.world.insert_body(RigidBodyBuilder::fixed()));
        self.door_cols.clear();
        let map = self.map.as_ref().expect("build_map without a map");
        let walls = map.walls.clone();
        let machines = map.machines.clone();
        let props: Vec<Box3> = map.props.iter().map(|m| m.bx).collect();
        let locked: Vec<(String, Box3)> = map
            .doors
            .iter()
            .filter(|d| d.locked)
            .map(|d| (d.id.clone(), d.bx))
            .collect();
        let rooms: Vec<(usize, Box3)> = map
            .rooms
            .iter()
            .map(|r| {
                let b = Box3 {
                    x0: r.x0,
                    x1: r.x1,
                    z0: r.z0,
                    z1: r.z1,
                    y0: r.height,
                    y1: r.height + 1.0,
                    of: BoxOf::Room(r.i),
                };
                (r.i, b)
            })
            .collect();
        let doors: Vec<Box3> = map
            .doors
            .iter()
            .enumerate()
            .map(|(k, d)| {
                let (a, b) = (&map.rooms[d.rooms[0]], &map.rooms[d.rooms[1]]);
                let lo = a.height.min(b.height);
                Box3 {
                    x0: d.rect[0],
                    z0: d.rect[1],
                    x1: d.rect[2],
                    z1: d.rect[3],
                    y0: lo,
                    y1: a.height.max(b.height) + 1.0,
                    of: BoxOf::Door(k),
                }
            })
            .collect();
        for b in &walls {
            self.box_(b, 0xffff);
        }
        for m in machines {
            let col = self.box_(&m.bx, 0xffff);
            self.machines.push(Machine { col: Some(col), ..m });
        }
        for b in &props {
            self.box_(b, 0xffff);
        }
        for (id, b) in locked {
            let c = self.box_(&b, 0xffff);
            self.door_cols.insert(id, c);
        }
        // ceilings: never drawn (the camera looks in from above), but in weak gravity a jump or a loose piece meets
        // them. The giant passes through them: it is taller than some rooms, and its walking was made without roofs.
        let roof = 0xffff & !(GROUP::MONSTER | GROUP::LIMB);
        for (_, b) in &rooms {
            self.box_(b, roof);
        }
        for b in &doors {
            self.box_(b, roof);
        }
    }
    /// A place with ground at any height: every solid of it as a fixed box, turned as it says; and a walled pen far
    /// away for the giant, which has not learned heights yet.
    pub fn build_deep(&mut self) {
        let fixed = self.world.insert_body(RigidBodyBuilder::fixed());
        self.fixed_body = Some(fixed);
        let place = self.place.expect("build_deep without a place");
        self.deep_solids = (place.solids)();
        for b in self.deep_solids.clone() {
            if crate::climb::gear::volume(b.kind) {
                continue; // a lift's tube, a carrier's shaft: open air
            }
            let q = Q4::from_array(b.q);
            let c = self.world.insert_collider(
                ColliderBuilder::cuboid(b.h[0] as f32, b.h[1] as f32, b.h[2] as f32)
                    .position(Pose::from_parts(V3::from_array(b.c).r(), q.r()))
                    .friction(0.3)
                    .collision_groups(groups(GROUP::GROUND, 0xffff))
                    .user_data(crate::climb::tag(b.kind)), // ladder | noclimb, for climbing
                Some(fixed),
            );
            self.statics.insert(c);
        }
        self.build_gear();
        let p = place.pen;
        for (x0, x1, z0, z1) in [
            (p - 20.0, p + 20.0, -21.0, -20.0),
            (p - 20.0, p + 20.0, 20.0, 21.0),
            (p - 21.0, p - 20.0, -21.0, 21.0),
            (p + 20.0, p + 21.0, -21.0, 21.0),
        ] {
            self.box_(
                &Box3 {
                    x0,
                    x1,
                    z0,
                    z1,
                    y0: 0.0,
                    y1: 8.0,
                    of: BoxOf::Other,
                },
                0xffff,
            );
        }
    }
    /// The height of the ground under (x, z), looking down from y: the highest floor, ramp or stone below that point.
    /// Off every floor (only possible in a place) it is far below.
    pub fn ground_at(&self, x: f64, z: f64, y: f64) -> f64 {
        if !self.deep {
            return 0.0;
        }
        let ray = Ray::new(V3::new(x, y, z).r(), Vector::new(0.0, -1.0, 0.0));
        let filter = QueryFilter::default().groups(groups(0xffff, GROUP::GROUND));
        match self.world.cast_ray(&ray, 400.0, true, filter) {
            Some((_, toi)) => y - toi as f64,
            None => -400.0,
        }
    }
    /// The first solid along a line (a unit direction, up to len metres): the ship's walls, machines and shut doors,
    /// or a place's floors, ramp and walls. None in the arena (its floor is handled apart).
    pub fn solid_ray(&self, from: V3, dir: V3, len: f64) -> Option<RayHit> {
        if let Some(map) = &self.map {
            return map.ray(from, dir, len);
        }
        if !self.deep {
            return None;
        }
        let filter = QueryFilter::default().groups(groups(0xffff, GROUP::GROUND));
        let (_, hit) = self
            .world
            .cast_ray_and_get_normal(&Ray::new(from.r(), dir.r()), len as f32, true, filter)?;
        let t = hit.time_of_impact as f64;
        Some(RayHit {
            t,
            p: from.add_scaled(dir, t),
            n: V3::from(hit.normal),
            bx: None,
        })
    }
    /// One fixed box in the ground group (JS `box`).
    pub fn box_(&mut self, b: &Box3, hits: u32) -> ColliderHandle {
        let fixed = match self.fixed_body {
            Some(f) => f,
            None => {
                let f = self.world.insert_body(RigidBodyBuilder::fixed());
                self.fixed_body = Some(f);
                f
            }
        };
        let c = self.world.insert_collider(
            ColliderBuilder::cuboid(
                ((b.x1 - b.x0) / 2.0) as f32,
                ((b.y1 - b.y0) / 2.0) as f32,
                ((b.z1 - b.z0) / 2.0) as f32,
            )
            .translation(V3::new((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0, (b.z0 + b.z1) / 2.0).r())
            .friction(0.3)
            .collision_groups(groups(GROUP::GROUND, hits)),
            Some(fixed),
        );
        self.statics.insert(c);
        c
    }
    /// A locked door is a solid slab until opened. lock / unlock shut and open it; ship.rs decides when (its lock
    /// machine stops working, or the door is forced).
    pub fn lock(&mut self, id: &str) -> bool {
        let Some(map) = &self.map else { return false };
        let Some(d) = map.door(id) else { return false };
        if d.lock.is_none() || d.locked {
            return false;
        }
        let (bx, at) = (d.bx, d.at);
        self.map.as_mut().unwrap().set_locked(id, true);
        let c = self.box_(&bx, 0xffff);
        self.door_cols.insert(id.to_string(), c);
        self.emit("door", ev!["id" => id, "locked" => true, "p" => at]);
        true
    }
    pub fn unlock(&mut self, id: &str) -> bool {
        let Some(map) = &self.map else { return false };
        let Some(d) = map.door(id) else { return false };
        if !d.locked {
            return false;
        }
        let at = d.at;
        self.map.as_mut().unwrap().set_locked(id, false);
        if let Some(c) = self.door_cols.remove(id) {
            self.statics.remove(&c);
            self.world.remove_collider(c);
        }
        self.emit("door", ev!["id" => id, "locked" => false, "p" => at]);
        true
    }
    /// Gravity: the engine throttle's strength in the ship, the gravity setting in the arena. Everything with a body
    /// falls by the world's gravity; the giant's legs and the mines' flight read g_now.
    pub fn pull(&mut self) {
        let g = match self.systems.as_ref().and_then(|s| s.node("throttle")) {
            Some(n) => n.strength,
            None => self.cfg.gravity,
        };
        if g == self.g_now {
            return;
        }
        self.g_now = g;
        self.world.gravity = Vector::new(0.0, (-9.81 * g) as f32, 0.0);
        if self.map.is_none() && g < 1.0 && self.lid.is_none() {
            self.lid = Some(
                self.world.insert_collider(
                    ColliderBuilder::cuboid(80.0, 1.0, 80.0)
                        .translation(Vector::new(0.0, 13.0, 0.0))
                        .collision_groups(groups(GROUP::GROUND, 0xffff)),
                    Some(self.ground_body),
                ),
            ); // the arena's roof, 12 m up, so nothing floats away for good
        }
    }
    /// Asks for a gravity (multiple of normal): in the ship by setting the engine throttle, which the field follows at
    /// its own rate (a broken throttle is stuck); in the arena at once.
    pub fn set_gravity(&mut self, g: f64) {
        if let Some(s) = &mut self.systems {
            s.set("throttle", "level", g);
        } else {
            self.cfg.gravity = g.max(0.0);
        }
    }
    pub fn gravity_wanted(&self) -> f64 {
        match self.systems.as_ref().and_then(|s| s.node("throttle")) {
            Some(n) => n.level,
            None => self.cfg.gravity,
        }
    }
    /// The room a point stands in (an index in map.rooms), or None (arena, places, doorways).
    pub fn room_at(&self, x: f64, z: f64) -> Option<usize> {
        self.map.as_ref().and_then(|m| m.room_at(x, z))
    }
    /// The next point to walk toward on the way from `from` to `to` (straight there in the arena), for a walker of
    /// radius r; keys (door ids or lock nodes) let it be routed through those locked doors.
    pub fn route(&self, from: V3, to: V3, r: f64, keys: Option<&[String]>) -> V3 {
        match &self.map {
            Some(m) => m.route(from, to, r, keys).p,
            None => to.set_y(0.0),
        }
    }
    /// Where a giant comes in: the map's first giant spot well away from every fighter, or else the farthest one.
    pub fn giant_spot(&self) -> Spot {
        let spots: Vec<Spot> = self
            .map
            .as_ref()
            .map(|m| m.rooms.iter().flat_map(|r| r.giant.iter().copied()).collect())
            .unwrap_or_default();
        let mut best = spots.first().copied().unwrap_or(Spot {
            x: 0.0,
            z: 0.0,
            yaw: 0.0,
        });
        let mut bd = -1.0;
        for s in spots {
            let d = self
                .crew
                .iter()
                .map(|c| (c.f.pos.x - s.x).hypot(c.f.pos.z - s.z))
                .fold(f64::INFINITY, f64::min);
            if d > 9.0 {
                return s;
            }
            if d > bd {
                bd = d;
                best = s;
            }
        }
        best
    }

    // ================================================================ more than one fighter
    /// Fighter code works on the bound fighter (JS this.F and this.S). With several fighters, the one being handled is
    /// bound first. `c` is its crew index.
    pub fn bind(&mut self, c: usize) -> usize {
        self.who = c;
        self.arm = self.crew[c].f.arm;
        c
    }
    /// The bound fighter (JS this.F).
    pub fn f(&self) -> &Fighter {
        &self.crew[self.who].f
    }
    pub fn f_mut(&mut self) -> &mut Fighter {
        let w = self.who;
        &mut self.crew[w].f
    }
    /// The bound fighter's weapon (JS this.S).
    pub fn s(&self) -> &Sword {
        &self.crew[self.who].s
    }
    pub fn s_mut(&mut self) -> &mut Sword {
        let w = self.who;
        &mut self.crew[w].s
    }
    /// The standing fighter nearest to something that hunts (the giant, a robot) at pos, which hunts `foe` now and
    /// holds on with `grab`. It keeps its quarry unless another is clearly nearer, and never lets go of one it is
    /// holding. Returns the crew index, and writes the choice back into foe.
    pub fn foe_of(&self, pos: V3, foe: &mut Option<usize>, grab: f64) -> usize {
        let cs = &self.crew;
        if cs.len() == 1 {
            return 0;
        }
        let cur = foe.filter(|&i| i < cs.len());
        let far = |c: &Crew| (c.f.pos.x - pos.x).hypot(c.f.pos.z - pos.z);
        if let Some(cur) = cur
            && grab > 0.0
        {
            return cur;
        }
        let mut best = None;
        let mut bd = 1e9;
        for (i, c) in cs.iter().enumerate() {
            if c.f.up && far(c) < bd {
                bd = far(c);
                best = Some(i);
            }
        }
        let Some(mut best) = best else { return cur.unwrap_or(0) };
        if let Some(cur) = cur
            && cur != best
            && cs[cur].f.up
            && far(&cs[cur]) < bd + 3.0
        {
            best = cur;
        }
        *foe = Some(best);
        best
    }
    /// foe_of for the giant.
    pub fn monster_foe(&mut self) -> usize {
        let mut foe = self.monster.foe;
        let c = self.foe_of(self.monster.pos, &mut foe, 0.0);
        self.monster.foe = foe;
        c
    }

    pub fn density(&self, p: &Part) -> f64 {
        if let Some(d) = p.dens {
            return d;
        }
        let base = if p.owner == Owner::F || p.owner == Owner::Z {
            let role = p.role.strip_suffix(['L', 'R']).unwrap_or(&p.role);
            heft(role).unwrap_or(0.085) * if p.owner == Owner::Z { 0.75 } else { 1.0 }
        } else {
            0.00825
        };
        base * if p.limb.is_some() || p.limbish {
            self.cfg.limb_mass
        } else {
            1.0
        }
    }
    /// A free body for a part, where it is now, with its collider (JS bodyFor). The caller keeps the handle in p.rb.
    pub fn body_for(&mut self, id: PartId, me: u32, hits: u32, lin: Option<V3>, ang: Option<V3>) -> RigidBodyHandle {
        let (p, q) = (self.parts[id].p, self.parts[id].q);
        let mut d = RigidBodyBuilder::dynamic()
            .pose(Pose::from_parts(p.r(), q.r()))
            .linear_damping(0.15)
            .angular_damping(0.6);
        if let Some(l) = lin {
            d = d.linvel(l.r());
        }
        if let Some(a) = ang {
            d = d.angvel(a.r());
        }
        let rb = self.world.insert_body(d);
        let part = &mut self.parts[id];
        part.me = me;
        part.hits = hits;
        self.fit_collider(id, Some(rb));
        rb
    }
    /// A box collider fitted to the part's cubes, replacing any it had; its mass from its cubes.
    pub fn fit_collider(&mut self, id: PartId, rb: Option<RigidBodyHandle>) {
        if let Some(col) = self.parts[id].col.take() {
            self.by_col.remove(&col);
            self.world.remove_collider(col);
        }
        let dens = self.density(&self.parts[id]);
        let p = &mut self.parts[id];
        let rb = rb.or(p.rb).expect("fit_collider without a body");
        let half = p.b.half;
        let mid = p.b.mid;
        let h = half.map(|x| (x - 0.01).max(0.04));
        p.mass = (p.grid.count as f64 * dens).max(0.3);
        p.inertia = p.mass * (half[0].powi(2) + half[1].powi(2) + half[2].powi(2)) * 0.22 + 0.01;
        {
            let [x, y, z] = h.map(|v| (v * v) / 3.0);
            p.about = [y + z, x + z, x + y].map(|v| v * p.mass);
        } // how hard it is to turn, per axis
        let col = self.world.insert_collider(
            ColliderBuilder::cuboid(h[0] as f32, h[1] as f32, h[2] as f32)
                .translation(V3::from_array(mid).r())
                .mass(p.mass as f32)
                .friction(0.5)
                .restitution(0.15)
                .collision_groups(groups(p.me, p.hits)),
            Some(rb),
        );
        p.col = Some(col);
        self.by_col.insert(col, id);
    }

    // ================================================================ where blade meets robot
    /// The stretch of the bound fighter's weapon that can touch things, at p, q.
    pub fn blade(&self, p: V3, q: Q4) -> [V3; 2] {
        let d = Z.apply_quaternion(q);
        let [a, b] = arms::arm(self.f().arm).ends;
        [p.add_scaled(d, a), p.add_scaled(d, b)]
    }
    pub fn cut_pass(&mut self) {
        let w = self.who;
        let (grip, arm) = (self.crew[w].f.grip, self.crew[w].f.arm);
        if grip < 0.0 || arms::arm(arm).hip {
            return;
        }
        if arm == "mallet" {
            return self.mallet_pass();
        }
        let s = &self.crew[w].s;
        let (sp, spq, sp1, sq1) = (s.pp, s.pq, s.p, s.q);
        let a = self.blade(sp, spq);
        let b = self.blade(sp1, sq1);
        let live = self.striking();
        let mut touching = false;
        self.blade_mobs(a, b, live);
        for id in self.parts.ids() {
            let p = &self.parts[id];
            if p.owner == Owner::F || !self.parts.has(id) || p.z.is_some_and(|z| self.mobs.get(z).alive && !p.gone) {
                continue;
            }
            let r = p.rad + 1.1;
            if p.p.distance_to_sq(sp1) > r * r {
                continue;
            }
            if if live {
                self.cut_part(id, a, b)
            } else {
                self.brushes(id, b)
            } {
                touching = true;
            }
        }
        if touching {
            let f = &mut self.crew[w].f;
            if live {
                f.contact = 0.12;
            } else {
                f.brushed += 1;
                f.tuck = 0.3;
            }
        }
    }
    /// The blade only bites during a strike the player asked for. Otherwise it is carried, and tucked away from
    /// whatever it would touch.
    pub fn striking(&self) -> bool {
        let f = self.f();
        f.up && f.grip >= 1.0
            && (f.mode == "swing"
                || f.mode == "chop"
                || (f.mode == "leap" && f.fell)
                || (f.mode == "thrust" && f.jab > 0.2)
                || (f.mode == "recover" && f.t < 0.05 && f.struck))
    }
    pub fn brushes(&self, id: PartId, [a, b]: [V3; 2]) -> bool {
        let part = &self.parts[id];
        let g = &part.grid;
        let iq = part.q.invert();
        for i in 0..=8 {
            let o = (a.lerp(b, i as f64 / 8.0) - part.p).apply_quaternion(iq) / V;
            let x = (o.x + g.ox).floor() as i64;
            let y = (o.y + g.oy).floor() as i64;
            let z = (o.z + g.oz).floor() as i64;
            for k in -1..=1 {
                if g.get(x + k, y, z) != 0 || g.get(x, y, z + k) != 0 {
                    return true;
                }
            }
        }
        false
    }
    /// The blade swept from w0 to w1 this step, through one part: cubes it has the energy for melt, the rest give way
    /// and close behind it. Returns whether it touched at all.
    pub fn cut_part(&mut self, id: PartId, w0: [V3; 2], w1: [V3; 2]) -> bool {
        let w = self.who;
        let (heat, toughness, force) = (self.cfg.heat, self.cfg.toughness, self.cfg.force);
        let (iq0, iq1, pp, pnow, ox, oy, oz, nx, ny, nz) = {
            let part = &self.parts[id];
            let g = &part.grid;
            (
                part.pq.invert(),
                part.q.invert(),
                part.pp,
                part.p,
                g.ox,
                g.oy,
                g.oz,
                g.nx,
                g.ny,
                g.nz,
            )
        };
        let loc = |v: V3, p: V3, q: Q4| {
            let o = (v - p).apply_quaternion(q) / V;
            V3::new(o.x + ox, o.y + oy, o.z + oz)
        };
        let a0 = loc(w0[0], pp, iq0);
        let b0 = loc(w0[1], pp, iq0);
        let a1 = loc(w1[0], pnow, iq1);
        let b1 = loc(w1[1], pnow, iq1);
        let n = clamp((a0.distance_to(a1).max(b0.distance_to(b1)) / 0.6).ceil(), 1.0, 14.0) as usize;
        let r = 0.72;
        let r2 = r * r;
        let mut st: Option<Meeting> = None;
        let mut used = 0.0;
        let mut deep = 0;
        let mut melted: Vec<(usize, usize, usize)> = Vec::new();
        let unit = {
            let part = &self.parts[id];
            let kind_k = match part.limb {
                Some(l) => {
                    if self.monster.limbs.get(l).is_some_and(|l| l.kind == "leg") {
                        3.6
                    } else {
                        1.0
                    }
                }
                None => {
                    if part.role == "head" || part.role == "body" {
                        2.0
                    } else {
                        1.0
                    }
                }
            };
            (85.0 / (0.25 + 0.75 * heat.max(0.02))) * toughness * kind_k
        };
        for s in 1..=n {
            let a = a0.lerp(a1, s as f64 / n as f64);
            let d = b0.lerp(b1, s as f64 / n as f64) - a;
            let l2 = d.length_sq();
            let lo = |k: usize| {
                (a.get_component(k).min(a.get_component(k) + d.get_component(k)) - r)
                    .floor()
                    .max(0.0)
            };
            let hi = |k: usize, m: usize| {
                ((m as f64) - 1.0).min((a.get_component(k).max(a.get_component(k) + d.get_component(k)) + r).floor())
            };
            let (x0, x1) = (lo(0), hi(0, nx));
            let (y0, y1) = (lo(1), hi(1, ny));
            let (z0, z1) = (lo(2), hi(2, nz));
            if x1 < x0 || y1 < y0 || z1 < z0 {
                continue;
            }
            for z in z0 as usize..=z1 as usize {
                for y in y0 as usize..=y1 as usize {
                    for x in x0 as usize..=x1 as usize {
                        let (i, m, parted) = {
                            let g = &self.parts[id].grid;
                            let i = g.i(x, y, z);
                            (i, g.mat[i], g.parted[i])
                        };
                        if m == 0 || parted != 0 {
                            continue;
                        }
                        let px = x as f64 + 0.5 - a.x;
                        let py = y as f64 + 0.5 - a.y;
                        let pz = z as f64 + 0.5 - a.z;
                        let t = clamp((px * d.x + py * d.y + pz * d.z) / l2, 0.0, 1.0);
                        let ex = d.x * t - px;
                        let ey = d.y * t - py;
                        let ez = d.z * t - pz;
                        if ex * ex + ey * ey + ez * ez > r2 {
                            continue;
                        }
                        if st.is_none() {
                            let part = &self.parts[id];
                            let g = &part.grid;
                            let at = part.world(V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64)));
                            st = Some(self.meeting(id, at));
                        }
                        let e = st.as_ref().unwrap().e;
                        let cost = unit * TOUGH[m as usize] - self.parts[id].grid.dmg[i] as f64;
                        let left = e - used;
                        if left >= cost {
                            used += cost;
                            self.parts[id].grid.set(x, y, z, 0);
                            melted.push((x, y, z));
                            continue;
                        }
                        // The armour gives way but is not destroyed: it closes again behind the blade. Every cube
                        // pushed aside costs the blade some speed.
                        used += left.max(0.0).min(DRAG * TOUGH[m as usize].sqrt());
                        let until = self.time + 0.45 + self.random() * 0.5;
                        let g = &mut self.parts[id].grid;
                        g.dmg[i] += (e * 0.005) as f32;
                        g.part(i, until);
                        deep += 1;
                    }
                }
            }
        }
        let Some(st) = st else { return false };
        let what = self.what_is(id);
        let mode = self.crew[w].f.mode;
        let slam = mode == "thrust";
        if !self.crew[w].f.met && st.s > 4.0 && ["swing", "chop", "thrust"].contains(&mode) && what != "debris" {
            self.crew[w].f.met = true;
            self.log.met.push(format!("{mode} {what}"));
            self.emit("meet", ev!["what" => &what, "mode" => mode, "p" => st.p]);
            if self.parts[id].owner == Owner::M {
                let f = &self.crew[w].f;
                let how = if slam {
                    How {
                        kind: "pierce",
                        at: st.p,
                        dir: f.course.set_y(0.0).normalize(),
                        over: false,
                        size: 0.5,
                    }
                } else {
                    How {
                        kind: "cut",
                        at: st.p,
                        dir: st.dir,
                        over: f.over || mode != "swing",
                        size: 0.0,
                    }
                };
                let light = if mode == "swing" && crate::fighter::crossing(&self.crew[w].f) { crate::fighter::cross::HARM } else { 1.0 };
                let amount = arms::harm_of(mode).unwrap_or(3.0) * if slam { force.sqrt() } else { 1.0 } * light;
                self.hurt(amount, how);
            }
        } // run through: a hole
        // Energy spent melting comes out of the meeting speed; both sides feel that same impulse.
        let after = (st.s * st.s - (2.0 * used) / st.m).max(0.0).sqrt();
        let jj = st.m * (st.s - after);
        let j = st.dir.scale(jj);
        let (s_mass, s_rb) = (self.crew[w].s.mass, self.crew[w].s.rb);
        let share = st.share / (s_mass + st.share);
        let target = self.parts[id].rb.unwrap_or(self.monster.root);
        self.world.bodies[target].apply_impulse_at_point(j.r(), st.p.r(), true);
        self.struck(Some(id), jj);
        self.world.bodies[s_rb].apply_impulse_at_point(j.scale(share - 1.0).r(), st.p.r(), true);
        if share != 0.0 && self.crew[w].f.up {
            let root = self.crew[w].f.root;
            self.world.bodies[root].apply_impulse(j.scale(-share).r(), true);
            let f = &mut self.crew[w].f;
            let push = (jj * share) / f.kg;
            f.jar += push;
            if slam && what != "debris" && push > 0.05 {
                let c = f.clash.get_or_insert_with(|| Clash {
                    mode: "thrust",
                    what: what.clone(),
                    j: 0.0,
                    top: 0.0,
                });
                c.j += jj * share;
                if push > c.top {
                    c.top = push;
                    c.what = what.clone();
                }
                f.quiet = 0.0;
            }
        }
        if !melted.is_empty() {
            self.log.cut += melted.len();
            let time = self.time;
            let g = &mut self.parts[id].grid;
            for &(x, y, z) in &melted {
                for dz in -1i64..=1 {
                    for dy in -1i64..=1 {
                        for dx in -1i64..=1 {
                            let (qx, qy, qz) = (x as i64 + dx, y as i64 + dy, z as i64 + dz);
                            if g.get(qx, qy, qz) != 0 {
                                let i = g.i(qx as usize, qy as usize, qz as usize);
                                let h = (time - if dx * dx + dy * dy + dz * dz > 1 { 0.5 } else { 0.0 }) as f32;
                                g.heat[i] = g.heat[i].max(h);
                            }
                        }
                    }
                }
            }
            let part = &self.parts[id];
            let pts: Vec<V3> = melted
                .iter()
                .map(|&(x, y, z)| {
                    part.world(V3::new(
                        part.grid.lx(x as f64),
                        part.grid.ly(y as f64),
                        part.grid.lz(z as f64),
                    ))
                })
                .collect();
            self.emit("melt", ev!["pts" => pts, "v" => st.v, "dir" => st.dir, "s" => st.s]);
            self.settle(id, &what);
        } else if deep > 0 {
            self.parts[id].version += 1;
        }
        if deep > 0 && st.s > 2.5 {
            for _ in 0..3 {
                self.emit(
                    "melt",
                    ev!["pts" => vec![st.p], "v" => st.v, "dir" => st.dir, "s" => st.s],
                );
            }
        }
        if st.s > 4.0 {
            self.emit(
                if deep > 12 { "clang" } else { "slice" },
                ev!["p" => st.p, "dir" => st.dir, "s" => st.s, "J" => jj, "what" => &what],
            );
        }
        let (kg, course) = (self.crew[w].f.kg, self.crew[w].f.course);
        if slam && deep > 0 && what != "debris" {
            self.driven_home(kg * course.length().hypot(9.0), course, st.p);
        }
        if slam && deep > 0 && self.crew[w].f.jar > 2.6 * force.sqrt() && what != "debris" {
            self.log.contest.push(format!("thrust stopped by {what}"));
            self.emit(
                "stopped",
                ev!["mode" => "thrust", "what" => &what, "p" => st.p, "J" => jj],
            );
            let root = self.crew[w].f.root;
            let v = V3::from(self.world.bodies[root].linvel()).scale(0.2);
            self.world.bodies[root].set_linvel(v.r(), true);
            let f = &mut self.crew[w].f;
            f.mode = "recover";
            f.t = 0.0;
            f.rest = -1.0;
            f.struck = true;
            f.flat = false;
        }
        true // buried in something too big to go through
    }
    /// What a part is called when the blade meets it: a limb's name ('raised leg' for the leg the giant is lifting),
    /// 'debris' for loose pieces, else its role.
    pub fn what_is(&self, id: PartId) -> String {
        let part = &self.parts[id];
        if part.attached {
            let l = part.limb.expect("an attached part belongs to a limb");
            let limb = &self.monster.limbs[l];
            let raised = limb.kind == "leg"
                && self
                    .monster
                    .act
                    .as_ref()
                    .is_some_and(|a| a.kind == "leg" && a.limb == l);
            if raised { "raised leg".into() } else { limb.name.into() }
        } else if part.limb.is_some() || part.role == "chunk" {
            "debris".into()
        } else {
            part.role.clone()
        }
    }
    /// Relative motion and effective mass where the blade touches a part.
    pub fn meeting(&self, id: PartId, p: V3) -> Meeting {
        let c = &self.crew[self.who];
        let (s, f) = (&c.s, &c.f);
        let d = Z.apply_quaternion(s.q);
        let srb = &self.world.bodies[s.rb];
        let rs = p - V3::from(srb.center_of_mass());
        let vs = V3::from(srb.angvel()).cross(rs) + V3::from(srb.linvel());
        let part = &self.parts[id];
        let rbh = part.rb.unwrap_or(self.monster.root);
        let rb = &self.world.bodies[rbh];
        let rr = p - V3::from(rb.center_of_mass());
        let vp = V3::from(rb.angvel()).cross(rr) + V3::from(rb.linvel());
        let rel = vs - vp;
        let perp = if f.mode == "thrust" {
            rel
        } else {
            rel.add_scaled(d, -rel.dot(d))
        };
        let sp = perp.length();
        let dir = if sp > 1e-3 { perp / sp } else { UP };
        let share = if f.mode == "thrust" { 26.0 * self.cfg.force } else { 0.0 };
        // in a slam the arms are locked and the body falls behind the blade
        let k =
            1.0 / (s.mass + share) + (rs.cross(dir).length_sq() / s.inertia) * if share != 0.0 { 0.12 } else { 1.0 };
        let fk = if part.attached { 2.2 } else { 1.0 }; // an attached segment drags its neighbours along
        let mm = if part.rb.is_some() { part.mass * fk } else { HULL_KG };
        let ii = if part.rb.is_some() { part.inertia * fk } else { HULL_I };
        let m = 1.0 / (k + 1.0 / mm + rr.cross(dir).length_sq() / ii);
        let e = (if share != 0.0 {
            0.16
        } else if f.mode == "swing" {
            0.5
        } else {
            0.8
        }) * m
            * sp
            * sp;
        Meeting {
            p,
            rel,
            s: sp,
            dir,
            m,
            share,
            e,
            v: vp,
        }
    }

    /// The monster's body closes its own wounds; dead or severed parts stay open.
    pub fn heal(&mut self) {
        let alive = self.monster.alive;
        let time = self.time;
        for id in self.parts.ids() {
            let p = &mut self.parts[id];
            if !p.grid.wounds.is_empty()
                && alive
                && p.owner == Owner::M
                && (p.limb.is_none() || p.attached)
                && p.grid.mend(time)
            {
                p.version += 1;
            }
        }
    }
    /// After cubes are gone: what is still holding on to what?
    pub fn settle(&mut self, id: PartId, what: &str) {
        if self.parts[id].limb.is_some() {
            let k = clamp(0.3 * self.cfg.limb_mass.sqrt(), 0.2, 0.6);
            let part = &mut self.parts[id];
            let g = &mut part.grid;
            let mut n = vec![0usize; g.nz];
            g.each(|_, _, z, _, _| n[z] += 1);
            for z in 0..g.nz {
                if n[z] > 0 && (n[z] as f64) < part.full.get(z).copied().unwrap_or(0) as f64 * k {
                    for y in 0..g.ny {
                        for x in 0..g.nx {
                            if g.get(x as i64, y as i64, z as i64) != 0 {
                                g.set(x, y, z, 0);
                            }
                        }
                    }
                }
            }
        } // a sliver cannot carry a swinging limb: it tears
        if self.parts[id].grid.count == 0 {
            return self.drop(id, what);
        }
        let comps = self.parts[id].grid.components();
        let (label, sizes) = (comps.label, comps.sizes);
        let v = self.vel_of(id);
        let biggest = {
            let mx = sizes.iter().copied().max().unwrap_or(0);
            sizes.iter().position(|&s| s == mx).unwrap_or(0) as i64
        };
        let near = |sim: &Sim, x: f64, y: f64, z: f64, d: f64| -> i64 {
            match sim.parts[id].grid.nearest(x, y, z, d) {
                Some(i) => label[i] as i64,
                None => -1,
            }
        };
        if self.parts[id].limb.is_some() {
            let next = self.parts[id].next.filter(|&n| self.parts[n].joint.is_some());
            let mut keep = near(self, 0.0, 0.0, 0.04, 0.2);
            let len = self.parts[id].len;
            let far = if next.is_some() {
                near(self, 0.0, 0.0, len - 0.04, 0.2)
            } else {
                -1
            };
            if let Some(nx) = next
                && (far != keep || far < 0)
            {
                self.unlink(nx);
                self.sever(nx, what);
            }
            // (JS: `next && !next.joint`, read after the unlink above)
            let regrip = next.is_some_and(|n| self.parts[n].joint.is_none()) && far >= 0;
            if keep < 0 {
                if self.parts[id].joint.is_some() {
                    self.unlink(id);
                }
                self.sever(id, what);
                keep = if far >= 0 { far } else { biggest };
            } else if self.parts[id].attached
                && next.is_none()
                && sizes.iter().enumerate().any(|(i, &x)| i as i64 != keep && x > 190)
            {
                self.log.severed.push(what.to_string());
                let p = self.parts[id].p;
                self.emit("sever", ev!["p" => p, "what" => what]);
            }
            for (cid, &size) in sizes.iter().enumerate() {
                let cid = cid as i64;
                if cid != keep {
                    let b = self.break_off(id, &label, cid as i16, size, v);
                    if let Some(b) = b
                        && cid == far
                        && regrip
                    {
                        let (limb, rest, len, full) = {
                            let p = &self.parts[id];
                            (p.limb, p.rest, p.len, p.full.clone())
                        };
                        let bp = &mut self.parts[b];
                        bp.limb = limb;
                        bp.rest = rest;
                        bp.len = len;
                        bp.full = full;
                        bp.attached = false;
                        self.link(b, next.unwrap());
                    }
                }
            }
            if regrip && keep == far {
                self.link(id, next.unwrap());
            }
            self.parts[id].refresh();
            self.fit_collider(id, None);
            return;
        }
        let keep = if self.parts[id].rb.is_some() || self.parts[id].role == "body" {
            biggest
        } else {
            near(self, 0.0, 0.0, 0.05, 0.6)
        };
        for (cid, &size) in sizes.iter().enumerate() {
            if cid as i64 != keep {
                self.break_off(id, &label, cid as i16, size, v);
            }
        }
        if keep < 0 {
            let p = &mut self.parts[id];
            p.on = false;
            let (pos, role) = (p.p, p.role.clone());
            self.parts.delete(id);
            self.log.severed.push(role.clone());
            self.emit("sever", ev!["p" => pos, "what" => &role]);
            if role == "head" {
                self.kill_monster();
            }
            return;
        } // came off its mount entirely
        self.parts[id].refresh();
        if self.parts[id].rb.is_some() {
            self.fit_collider(id, None);
        }
        let p = &self.parts[id];
        if id == self.monster.body && self.monster.alive && (p.grid.count as f64) < p.start as f64 * 0.7 {
            self.kill_monster();
        }
    }
    pub fn vel_of(&self, id: PartId) -> Vel {
        let part = &self.parts[id];
        let rb = part
            .rb
            .or_else(|| part.z.map(|z| self.mobs.get(z).root))
            .unwrap_or(self.monster.root);
        let b = &self.world.bodies[rb];
        Vel {
            l: V3::from(b.linvel()),
            a: V3::from(b.angvel()),
            c: V3::from(b.center_of_mass()),
        }
    }
    /// One group of a part's cubes leaves it: a new loose piece, or, if it is small, a spray of molten drops.
    pub fn break_off(&mut self, id: PartId, label: &[i16], cid: i16, size: usize, v: Vel) -> Option<PartId> {
        let g = self.parts[id].grid.extract(label, cid);
        if size < 24 {
            let part = &self.parts[id];
            let mut pts = Vec::new();
            g.each(|x, y, z, _, _| pts.push(part.world(V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64)))));
            self.emit("melt", ev!["pts" => pts, "v" => v.l, "dir" => UP, "s" => 3.0]);
            return None;
        }
        let (p, q, pp, pq, limbish) = {
            let part = &self.parts[id];
            (part.p, part.q, part.pp, part.pq, part.limb.is_some() || part.limbish)
        };
        let n = self.parts.make(g, Owner::D, "chunk");
        let np = &mut self.parts[n];
        np.p = p;
        np.q = q;
        np.pp = pp;
        np.pq = pq;
        np.limbish = limbish;
        let mid = np.mid();
        let lin = v.l + v.a.cross(mid - v.c);
        let rb = self.body_for(
            n,
            GROUP::DEBRIS,
            GROUP::GROUND | GROUP::FIGHTER | GROUP::RAG | GROUP::DEBRIS,
            Some(lin),
            Some(v.a),
        );
        self.parts[n].rb = Some(rb);
        self.parts.add(n);
        Some(n)
    }
    pub fn unlink(&mut self, s: PartId) {
        if let Some(j) = self.parts[s].joint.take() {
            self.world.remove_impulse_joint(j);
        }
        if let Some(prev) = self.parts[s].prev.take() {
            self.parts[prev].next = None;
        }
    }
    pub fn link(&mut self, a: PartId, next: PartId) {
        let (len, arb) = (
            self.parts[a].len,
            self.parts[a].rb.expect("link from a part without a body"),
        );
        let nrb = self.parts[next].rb.expect("link to a part without a body");
        let joint = SphericalJointBuilder::new()
            .local_anchor1(Vector::new(0.0, 0.0, len as f32))
            .local_anchor2(Vector::ZERO);
        self.parts[next].joint = Some(self.world.insert_impulse_joint(arb, nrb, joint));
        self.parts[a].next = Some(next);
        self.parts[next].prev = Some(a);
    }
    /// Past the cut nothing obeys the monster, but it keeps its speed.
    pub fn sever(&mut self, first: PartId, what: &str) {
        let mut any = false;
        let mut s = Some(first);
        while let Some(id) = s {
            if self.parts[id].attached {
                self.loosen(id);
                any = true;
            }
            s = self.parts[id].next;
        }
        if any {
            self.log.severed.push(what.to_string());
            let p = self.parts[first].p;
            self.emit("sever", ev!["p" => p, "what" => what]);
        }
    }
    /// A part with no cubes left leaves the fight.
    pub fn drop(&mut self, id: PartId, what: &str) {
        if let Some(n) = self.parts[id].next
            && self.parts[n].joint.is_some()
        {
            self.unlink(n);
            self.sever(n, what);
        }
        if self.parts[id].joint.is_some() {
            self.unlink(id);
        }
        if let Some(rb) = self.parts[id].rb.take() {
            self.world.remove_body(rb);
        }
        let p = &mut self.parts[id];
        p.attached = false;
        p.on = false;
        let limb = p.limb;
        self.parts.delete(id);
        if let Some(l) = limb
            && let Some(limb) = self.monster.limbs.get_mut(l)
        {
            limb.segs.retain(|&s| s != id);
        }
    }

    // ================================================================ one tick
    pub fn step(&mut self) {
        let n = self.crew.len();
        self.time += DT;
        for c in &mut self.crew {
            c.f.jar *= 0.985;
        }
        for l in &mut self.monster.limbs {
            l.jolt *= 0.93;
        }
        for id in self.parts.ids() {
            self.parts[id].save();
        }
        self.tick += 1;
        self.step_cars();
        if self.tick.is_multiple_of(8) {
            self.heal();
        }
        for c in &mut self.crew {
            c.s.pp = c.s.p;
            c.s.pq = c.s.q;
            c.f.sh.pp = c.f.sh.p;
            c.f.sh.pq = c.f.sh.q;
        }
        let foe = self.monster_foe();
        self.bind(foe);
        self.step_monster();
        for c in 0..n {
            self.bind(c);
            self.step_fighter();
        }
        self.step_mobs();
        for id in self.parts.ids() {
            let p = &mut self.parts[id];
            if p.twitch > 0.0
                && let Some(rb) = p.rb
            {
                p.twitch -= DT;
                let y = (self.time * 31.0 + p.id as f64).sin() * p.inertia * p.twitch * 1.1;
                self.world.bodies[rb].apply_torque_impulse(Vector::new(0.0, y as f32, 0.0), true);
            }
        } // cut wires keep firing for a moment
        for c in &mut self.crew {
            c.before = V3::from(self.world.bodies[c.f.root].linvel());
        }
        for id in self.parts.ids() {
            let p = &mut self.parts[id];
            if let Some(rb) = p.rb
                && p.attached
            {
                p.was = Some(V3::from(self.world.bodies[rb].linvel()));
            }
        }
        self.pull();
        self.monster.was = Some(V3::from(self.world.bodies[self.monster.root].linvel())); // how fast everything was going before it touched
        self.world.step();
        for c in 0..n {
            self.bind(c);
            if self.crew[c].f.up {
                let before = self.crew[c].before;
                self.contacts(before);
            }
        }
        for id in self.parts.ids() {
            let p = &mut self.parts[id];
            if let Some(rb) = p.rb {
                let b = &mut self.world.bodies[rb];
                p.p = V3::from(b.translation());
                p.q = Q4::from(b.rotation());
                if !p.attached {
                    let v = V3::from(b.linvel());
                    if v.length() > 16.0 {
                        b.set_linvel(v.set_length(16.0).r(), true);
                    }
                }
            }
        }
        let deep = self.deep;
        for c in &mut self.crew {
            let b = &self.world.bodies[c.s.rb];
            c.s.p = V3::from(b.translation());
            c.s.q = Q4::from(b.rotation());
            let f = &mut c.f;
            if f.up {
                let t = V3::from(self.world.bodies[f.root].translation());
                f.pos = V3::new(t.x, 0.0, t.z);
                f.air = if deep { t.y - 1.05 } else { (t.y - 1.05).max(0.0) }; // below 0 only in a place
                f.lift = f.air - f.gy;
                f.sh.p = f.pos.add_scaled(yaw_dir(f.sh.yaw), f.sh.dist);
                f.sh.p.y = f.sh.h + f.air;
            }
        }
        let foe = self.monster_foe();
        self.bind(foe);
        self.pose_monster();
        for c in 0..n {
            self.bind(c);
            self.pose_fighter();
        }
        self.mobs_after();
        for c in 0..n {
            self.bind(c);
            self.cut_pass();
        }
        self.step_bolts();
        for c in 0..n {
            self.bind(c);
            self.step_beam();
        }
        self.step_charges();
        self.step_whips();
        self.step_pinch();
        self.step_ablate();
        for c in 0..n {
            self.bind(c);
            self.strike_machines();
        }
        self.step_ship();
        if let Some(by) = self.arms.finish.as_ref().map(|f| f.by) {
            self.bind(if by < n { by } else { 0 });
            self.finish_now();
        }
        self.settled();
        self.bind(if self.me < n { self.me } else { 0 });
    }

    /// Everything a check might compare between two runs: every part's place and cubes, the bodies' places, and the
    /// events so far, folded into one number (FNV-1a over the bits).
    pub fn fingerprint(&self, events: &[Event]) -> u64 {
        let mut h = Fnv::default();
        for (id, p) in self.parts.iter() {
            h.u(id.0 as u64);
            h.v(p.p);
            h.q(p.q);
            h.u(p.grid.count as u64);
        }
        for (_, b) in self.world.bodies.iter() {
            h.v(V3::from(b.translation()));
            h.q(Q4::from(b.rotation()));
            h.v(V3::from(b.linvel()));
        }
        for c in &self.crew {
            h.v(c.f.pos);
            h.u(c.f.mode.len() as u64);
        }
        h.f(self.monster.hp);
        h.v(self.monster.pos);
        for e in events {
            h.s(e.kind);
            h.u(e.who as u64);
            for (k, v) in &e.data {
                h.s(k);
                match v {
                    Val::N(x) => h.f(*x),
                    Val::B(b) => h.u(*b as u64),
                    Val::S(s) => h.s(s),
                    Val::V(v) => h.v(*v),
                    Val::Pts(ps) => ps.iter().for_each(|p| h.v(*p)),
                }
            }
        }
        h.0
    }
}

/// FNV-1a, 64 bit: a hash that is the same on every run and every machine.
pub struct Fnv(pub u64);
impl Default for Fnv {
    fn default() -> Self {
        Fnv(0xcbf29ce484222325)
    }
}
impl Fnv {
    pub fn u(&mut self, x: u64) {
        for b in x.to_le_bytes() {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }
    pub fn f(&mut self, x: f64) {
        self.u(x.to_bits());
    }
    pub fn v(&mut self, v: V3) {
        self.f(v.x);
        self.f(v.y);
        self.f(v.z);
    }
    pub fn q(&mut self, q: Q4) {
        self.f(q.x);
        self.f(q.y);
        self.f(q.z);
        self.f(q.w);
    }
    pub fn s(&mut self, s: &str) {
        for b in s.bytes() {
            self.u(b as u64);
        }
    }
}
