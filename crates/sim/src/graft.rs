//! Body size and field grafting on the fighter (crate::body holds the tree and the tuning; this applies it).
//!
//! A fighter with a part tree (`Sim::start_body`) is posed at its frame's size, each part at its own size, with the
//! gaps drawn as nano-matter. A zombie limb that comes off whole lies on the floor as loot; taking it opens the
//! construction screen (the game draws it from `Body::choosing` and `Body::fits`), and choosing a coupling starts a
//! few seconds of grafting. What the parts do: arm strength pulls the sword harder and cuts deeper, arm and leg
//! sizes set reach and stride, an oversized part turns the body slower, makes it lopsided, draws power and comes
//! off more easily. Fighters without a tree are untouched: every query here answers 1 for them.
use rapier3d::prelude::*;

use crate::body::{Body, Build, Fill, Grafting, Job, Loot, Maker, NANO, Piece, Tune, kind_of, scale_of};
use crate::kit;
use crate::core::{GROUP, Owner, PartId, groups};
use crate::fighter::{FIGHTER_KG, HITS, STAND, Target};
use crate::math::{V3, yaw_dir};
use crate::sim::Sim;
use crate::voxels::{Grid, fighter_grids, mirror, robot_grids};

/// The sizes the pose works with: the frame's, and each limb segment's, left (0) then right (1); plus how the body
/// leans to a heavy side and how much it limps.
#[derive(Clone, Copy, Debug)]
pub struct Sizes {
    pub body: f64,
    pub uarm: [f64; 2],
    pub farm: [f64; 2],
    pub thigh: [f64; 2],
    pub shin: [f64; 2],
    /// -1..1: toward the left (+) or right (-) side, where an oversized part pulls
    pub heavy: f64,
    /// hip drop over the heavy side each step (m, at medium size)
    pub limp: f64,
    /// how far the body leans toward the heavy side
    pub lean: f64,
    /// what it stands on
    pub feet: Feet,
    /// 0..1: how well a flyer's jets would hold it up in the air (0 for a bot that cannot fly)
    pub lift: f64,
}

/// What a body stands on: two legs (the gait's), many (a spider hub's, stepping on their own), or treads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feet {
    Two,
    Many,
    Track,
}

impl Sizes {
    pub const ONE: Sizes = Sizes {
        body: 1.0,
        uarm: [1.0; 2],
        farm: [1.0; 2],
        thigh: [1.0; 2],
        shin: [1.0; 2],
        heavy: 0.0,
        limp: 0.0,
        lean: 0.0,
        feet: Feet::Two,
        lift: 0.0,
    };
    /// An arm's reach against a medium arm (upper arm 0.47, forearm 0.6).
    pub fn arm(&self, si: usize) -> f64 {
        if self.uarm[si] == 1.0 && self.farm[si] == 1.0 {
            return 1.0; // exactly: a fighter without a tree is posed as it always was
        }
        (0.47 * self.uarm[si] + 0.6 * self.farm[si]) / 1.07
    }
    /// A leg's length against a medium leg (thigh 0.47, shin 0.5).
    pub fn leg(&self, si: usize) -> f64 {
        if self.thigh[si] == 1.0 && self.shin[si] == 1.0 {
            return 1.0;
        }
        (0.47 * self.thigh[si] + 0.5 * self.shin[si]) / 0.97
    }
}

/// The test racks, in the order N drops them; "yard" lays out whole bodies to rebuild, tier by tier.
pub const RACKS: [&str; 4] = ["sizes", "builds", "wrecks", "yard"];

/// One loose chain on a test rack: each segment's slot, class, maker and build, top first.
struct Spec {
    segs: Vec<(&'static str, usize, Maker, Build)>,
    worn: bool,
    /// the type of bot it is made for
    bot: &'static str,
}

/// A rack's limb, as the type of bot it is for has it: a spider's legs for an upright's (thigh to the front upper leg,
/// shin to its lower), treads for a tracked bot's; a foot has no place on either.
fn for_type(slots: &[&'static str], ty: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for &s in slots {
        let (kind, side) = kind_of(s);
        let lr = if side > 0.0 { "L" } else { "R" };
        let t = match (ty, kind) {
            ("spider", "thigh") => Some(crate::body::slot_of("sleg", if side > 0.0 { "L1" } else { "R1" })),
            ("spider", "shin") => Some(crate::body::slot_of("stip", if side > 0.0 { "L1" } else { "R1" })),
            ("spider", "foot") | ("tracked", "shin") | ("tracked", "foot") => None,
            ("tracked", "thigh") => Some(crate::body::slot_of("tread", lr)),
            _ => Some(s),
        };
        if let Some(t) = t
            && !out.contains(&t)
        {
            out.push(t);
        }
    }
    out
}

fn side_i(side: f64) -> usize {
    if side > 0.0 { 0 } else { 1 }
}

/// The envoy's own model of a part kind on a side, for a type of bot (what nano-matter takes the shape of).
fn own_grid(kind: &str, side: f64, plan: &str) -> Grid {
    let mut g = kit::grid(kind, side, Maker::Envoy, &fighter_grids(), plan);
    g.form = kit::form(&Build::PLAIN, kind, plan);
    g
}

/// A grid turned to the other side: the cubes mirrored, and a drawn body's name with it.
fn to_side(g: &Grid, from: f64, to: f64) -> Grid {
    if from == to || from == 0.0 || to == 0.0 {
        return g.clone();
    }
    let mut m = mirror(g);
    m.heat = g.heat.clone();
    m.skin = g.skin.as_ref().map(|s| {
        let mut s = s.clone();
        if s.ends_with('L') || s.ends_with('R') {
            s.pop();
            s.push(if to > 0.0 { 'L' } else { 'R' });
        }
        s
    });
    m
}

impl Sim {
    // ================================================================ queries the fighter's code asks
    pub fn body_of(&self, w: usize) -> Option<&Body> {
        self.body.get(w)
    }
    pub fn sizes(&self, w: usize) -> Sizes {
        let Some(b) = self.body.get(w) else {
            return Sizes::ONE;
        };
        let t = &self.body.tune;
        let feet = match b.hips() {
            "hub" => Feet::Many,
            "tracks" => Feet::Track,
            _ => Feet::Two,
        };
        // the hips stand as high as legs their own size would hold them
        let hips = b.slot_len("pelvis");
        let two = |l: &str, r: &str| {
            if feet == Feet::Two {
                [b.slot_len(l), b.slot_len(r)]
            } else {
                [hips; 2]
            }
        };
        let mut heavy = 0.0;
        let mut lop = false;
        for i in 0..b.nodes.len() {
            if b.oversized(i) {
                heavy += b.nodes[i].side;
                lop = true;
            }
        }
        let s = Sizes {
            body: b.size(),
            uarm: two("uarmL", "uarmR"),
            farm: two("farmL", "farmR"),
            thigh: two("thighL", "thighR"),
            shin: two("shinL", "shinR"),
            heavy: heavy.clamp(-1.0, 1.0),
            limp: 0.0,
            lean: heavy.clamp(-1.0, 1.0) * t.oversized_lean,
            feet,
            lift: if b.plan == "flyer" { self.lift_of(b) } else { 0.0 },
        };
        let uneven = (s.leg(0) - s.leg(1)).abs() > 0.02;
        Sizes {
            limp: if (lop || uneven) && feet == Feet::Two { t.limp } else { 0.0 },
            heavy: if uneven && s.heavy == 0.0 {
                if s.leg(0) > s.leg(1) { 0.5 } else { -0.5 }
            } else {
                s.heavy
            },
            ..s
        }
    }
    /// How well a flyer's jets hold it up, 0..1: the upper pair carries 0.3 each, the lower 0.2; a nano-matter jet
    /// carries less, and as the store runs low they all weaken, down to nothing when it is empty.
    fn lift_of(&self, b: &Body) -> f64 {
        let t = &self.body.tune;
        let jets: f64 = (0..b.nodes.len())
            .filter(|&i| b.nodes[i].kind == "jet")
            .map(|i| {
                let share = if b.nodes[i].sfx.ends_with('1') { 0.3 } else { 0.2 };
                share
                    * match b.nodes[i].fill {
                        Fill::Liquid => t.liquid_lift,
                        Fill::Part(_) => 1.0,
                    }
            })
            .sum();
        jets.min(1.0) * (b.power / t.low_power).min(1.0)
    }
    /// Whether crew member w is up on its jets now: a flyer off the floor, or taking off.
    pub fn flying(&self, w: usize) -> bool {
        let f = &self.crew[w].f;
        f.up && self.sizes(w).lift > 0.0 && (f.lift > 0.06 || f.wish.y > 0.05)
    }
    /// A flyer in the air, flown for one step toward `want` (the flat velocity the feet would have pushed for) and
    /// the up-down keys: the jets carry its weight, it answers the keys like a racing drone with the hover held for
    /// it (let go and it brakes and holds its height), it sinks as the lift fails and can climb no higher than
    /// `Tune::flyer_top` over the floor. On the floor, or with no lift at all, its own weight comes back and this
    /// answers false: it walks, or falls.
    pub fn fly_step(&mut self, w: usize, want: V3, v: V3) -> bool {
        let root = self.crew[w].f.root;
        let normal = (crate::fighter::G / 9.81) as f32;
        if !self.flying(w) {
            if self.body.get(w).is_some_and(|b| b.plan == "flyer") {
                self.world.bodies[root].set_gravity_scale(normal, true);
            }
            return false;
        }
        let t = &self.body.tune;
        let lift = self.sizes(w).lift;
        let f = &self.crew[w].f;
        let (high, up_in) = (f.lift, f.wish.y.clamp(-1.0, 1.0));
        self.world.bodies[root].set_gravity_scale(0.0, true);
        let mut vy = up_in * t.flyer_climb * lift - (1.0 - lift) * t.flyer_sink;
        if high > t.flyer_top {
            vy = vy.min((t.flyer_top - high) * 3.0);
        }
        let flat = want.set_y(0.0) - v.set_y(0.0);
        let flat = flat.scale(t.flyer_answer);
        let flat = if flat.length() > t.flyer_accel { flat.set_length(t.flyer_accel) } else { flat };
        let up = ((vy - v.y) * t.flyer_answer * 1.6).clamp(-t.flyer_accel_y, t.flyer_accel_y);
        let j = V3::new(flat.x, up, flat.z).scale(FIGHTER_KG * crate::core::DT);
        self.world.bodies[root].apply_impulse(j.r(), true);
        true
    }
    /// The power store's effect: full strength until it runs low.
    fn power_k(&self, b: &Body) -> f64 {
        let low = self.body.tune.low_power;
        if b.power >= low {
            1.0
        } else {
            0.45 + 0.55 * (b.power / low).max(0.0)
        }
    }
    /// One arm's strength (side +1 left, -1 right), with the power store's: 1 for a fighter without a tree.
    pub fn arm_power(&self, w: usize, side: f64) -> f64 {
        let Some(b) = self.body.get(w) else { return 1.0 };
        let t = &self.body.tune;
        let (u, f) = if side > 0.0 {
            ("uarmL", "farmL")
        } else {
            ("uarmR", "farmR")
        };
        let s = |slot: &str| b.slot(slot).map_or(1.0, |i| b.strength(i, t));
        (0.4 * s(u) + 0.6 * s(f)) * self.power_k(b)
    }
    /// The couplings a fall joins beyond the biped's skeleton: (parent slot, slot) for each part the biped has not.
    pub fn body_joints(&self, w: usize) -> Vec<(&'static str, &'static str)> {
        let Some(b) = self.body.get(w) else { return Vec::new() };
        b.nodes
            .iter()
            .filter(|n| !crate::voxels::FighterGrids::ROLES.contains(&n.slot) && n.job != Job::Inner)
            .filter_map(|n| n.parent.map(|p| (b.nodes[p].slot, n.slot)))
            .collect()
    }
    /// How fast the body can turn: slower with each oversized part.
    pub fn turn_k(&self, w: usize) -> f64 {
        let Some(b) = self.body.get(w) else { return 1.0 };
        let t = &self.body.tune;
        let fly = self.flying(w);
        b.turn(t)
            * match b.hips() {
                "tracks" => t.track_turn,
                "hub" => t.spider_turn,
                _ if fly => t.flyer_turn,
                _ => 1.0,
            }
    }
    /// How fast it walks and runs: a nano-matter leg drags; treads roll faster than legs walk; a spider's legs share
    /// the load, so each nano-matter one drags only its share; a flyer in the air flies as fast as its jets carry
    /// it.
    pub fn legs_k(&self, w: usize) -> f64 {
        let Some(b) = self.body.get(w) else { return 1.0 };
        let t = &self.body.tune;
        // each leg segment: a real one 1, nano-matter drags
        let legs: Vec<f64> = (0..b.nodes.len())
            .filter(|&i| b.nodes[i].job == Job::Leg)
            .map(|i| match b.nodes[i].fill {
                Fill::Liquid => t.liquid_leg_speed,
                Fill::Part(_) => 1.0,
            })
            .collect();
        let worst = legs.iter().copied().fold(1.0, f64::min);
        match b.hips() {
            // six legs share the load: each drags only its share
            "hub" => t.spider_speed * legs.iter().sum::<f64>() / legs.len().max(1) as f64,
            "tracks" => t.track_speed * worst,
            _ if self.flying(w) => t.flyer_speed * (0.35 + 0.65 * self.lift_of(b)),
            _ => worst,
        }
    }
    /// Where the weapon is held, for this body: the whole stance shrunk to the frame's size about the feet, then the
    /// hand moved along the arm by how much longer or shorter the weapon arm is than the frame's own.
    pub fn sized_target(&self, w: usize, t: Target, side: f64) -> Target {
        if self.body.get(w).is_none() {
            return t;
        }
        let s = self.sizes(w);
        let f = &self.crew[w].f;
        let foot = V3::new(f.pos.x, f.air, f.pos.z);
        let k = s.body;
        let squeeze = |p: V3| foot + (p - foot).scale(k);
        let mut grip = squeeze(t.grip);
        if let Some(id) = f.parts.get("torso") {
            let (tp, tq) = (self.parts[id].p, self.parts[id].q);
            let sh = tp + V3::new(side * 0.47 * k, 0.56 * k, 0.0).apply_quaternion(tq);
            let r = s.arm(side_i(side)) / k;
            grip = sh + (grip - sh).scale(r);
        }
        // the weapon itself keeps its size: its balance point stays as far from the hand as it is
        let com = grip + (t.com - t.grip);
        Target { grip, d: t.d, com }
    }

    // ================================================================ a body for a fighter
    /// Gives crew member w a part tree (the biped, small, with the tuning's gaps) and fits the fighter to it.
    pub fn start_body(&mut self, w: usize) {
        while self.body.of.len() <= w {
            self.body.of.push(None);
        }
        let b = Body::of_type(&self.body.tune, self.body.start_type);
        // every part of the new body in its own look (the type's colours), whatever the slot held before
        let mine = fighter_grids();
        for n in &b.nodes {
            if let (Fill::Part(p), Some(id)) = (&n.fill, self.crew[w].f.parts.get(n.slot)) {
                // a head is made for any type, and takes the look of the type it starts on
                let bot = if p.bot.is_empty() { b.plan } else { p.bot };
                let g = kit::grid(n.kind, n.side, p.maker, &mine, bot);
                self.set_grid(id, g);
            }
        }
        self.body.of[w] = Some(b);
        self.apply_body(w);
    }
    /// Starts crew member w again small as a bot of this type (crate::body::TYPES), and new bodies after a reset too.
    pub fn start_as(&mut self, w: usize, ty: &'static str) {
        self.body.start_type = ty;
        self.start_body(w);
        let name = crate::body::TYPES.iter().find(|(n, _)| *n == ty).map_or("upright", |(n, _)| *n);
        self.say(w, format!("Starting again as a small {name} bot"));
    }
    /// The fighter's parts, gait and capsule made to match the tree: a part for every slot the tree has (new ones
    /// made where the old torso was), none for slots it no longer has.
    fn apply_body(&mut self, w: usize) {
        let Some(b) = self.body.get(w).cloned() else { return };
        let stale: Vec<(String, PartId)> = self.crew[w]
            .f
            .parts
            .iter()
            .filter(|(n, _)| !b.nodes.iter().any(|nd| nd.slot == *n))
            .map(|(n, id)| (n.to_string(), id))
            .collect();
        for (n, id) in stale {
            self.crew[w].f.parts.remove(&n);
            self.drop_part(id);
        }
        let at = self.crew[w].f.parts.get("torso").map(|id| (self.parts[id].p, self.parts[id].q));
        for n in &b.nodes {
            // internals sit inside the torso: no part of their own on the fighter
            if self.crew[w].f.parts.get(n.slot).is_some() || n.job == Job::Inner {
                continue;
            }
            let g = match &n.fill {
                Fill::Liquid => Self::nano(n.kind, n.side, b.size(), b.plan),
                Fill::Part(p) => kit::grid(n.kind, n.side, p.maker, &fighter_grids(), if p.bot.is_empty() { b.plan } else { p.bot }),
            };
            let id = self.parts.make(g, Owner::F, n.slot);
            self.parts[id].fi = Some(w);
            if let Some((p, q)) = at {
                self.parts[id].place(p, q);
            }
            self.parts.add(id);
            self.crew[w].f.parts.insert(n.slot, id);
        }
        for (i, n) in b.nodes.iter().enumerate() {
            let Some(id) = self.crew[w].f.parts.get(n.slot) else { continue };
            let k = b.scale(i);
            match &n.fill {
                Fill::Liquid => self.set_grid(id, Self::nano(n.kind, n.side, k, b.plan)),
                Fill::Part(p) => {
                    let mut g = self.parts[id].grid.clone();
                    g.k = k;
                    g.form = kit::form(&p.build, n.kind, p.bot);
                    self.set_grid(id, g);
                }
            }
        }
        let s = b.size();
        self.crew[w].f.gait.k = s;
        // its own weight (a flyer in the air sets its own each step)
        let root = self.crew[w].f.root;
        self.world.bodies[root].set_gravity_scale((crate::fighter::G / 9.81) as f32, true);
        let f = &self.crew[w].f;
        let (root, old) = (f.root, f.col);
        self.world.remove_collider(old);
        let min = CoefficientCombineRule::Min;
        // the same capsule, smaller, its bottom still at the root's feet (the root rides STAND above the ground)
        let col = self.world.insert_collider(
            ColliderBuilder::capsule_y((0.75 * s) as f32, (0.3 * s) as f32)
                .translation(Vector::new(0.0, (-STAND * (1.0 - s)) as f32, 0.0))
                .mass(FIGHTER_KG as f32)
                .friction(0.0)
                .friction_combine_rule(min)
                .restitution_combine_rule(min)
                .collision_groups(groups(GROUP::FIGHTER, HITS | GROUP::GROUND)),
            Some(root),
        );
        self.crew[w].f.col = col;
        let torso = self.crew[w].f.parts.get("torso");
        if let Some(b) = self.body.get_mut(w) {
            b.applied = torso;
            b.seen_stamp = self.crew[w].f.stamp;
            b.seen_hits = self.log.robot_hits;
        }
    }
    /// A part kind's shape in nano-matter, on a type of bot.
    fn nano(kind: &str, side: f64, k: f64, plan: &str) -> Grid {
        let mut g = own_grid(kind, side, plan);
        g.skin = Some(NANO.into());
        g.k = k;
        g
    }
    fn set_grid(&mut self, id: PartId, g: Grid) {
        let p = &mut self.parts[id];
        p.grid = g;
        p.start = p.grid.count;
        p.refresh();
        if p.rb.is_some() {
            self.fit_collider(id, None);
        }
    }
    pub fn say(&mut self, w: usize, what: String) {
        let t = self.time;
        if let Some(b) = self.body.get_mut(w) {
            b.note = Some((what, t));
        }
    }

    // ================================================================ loose parts
    /// A robot's limb came off whole (from sever_mob): if anyone grafts, it lies as loot instead of a corpse, each
    /// segment the part it was on the robot (its kit's, or the plain robot's).
    pub fn loot_from_robot(&mut self, names: &[String], ids: &[PartId], kit: Option<&Body>) {
        if self.body.of.iter().all(|b| b.is_none()) || ids.is_empty() {
            return;
        }
        let p0 = &self.parts[ids[0]];
        if (p0.grid.count as f64) < p0.start as f64 * 0.7 {
            return; // not whole enough to fit: stays a corpse
        }
        if let Some(i) = self.mobs.corpses.iter().rposition(|c| c.parts.first() == ids.first()) {
            self.mobs.corpses.remove(i);
        }
        let t = self.body.tune.clone();
        let pieces = names
            .iter()
            .zip(ids)
            .map(|(n, &id)| {
                let (k, side) = kind_of(n);
                let on = kit.and_then(|b| b.slot(n)).and_then(|i| match &kit.unwrap().nodes[i].fill {
                    Fill::Part(p) => Some(p.clone()),
                    Fill::Liquid => None,
                });
                (k, side, id, on.unwrap_or_else(|| Piece::robot(&t, crate::body::MADE).of("upright", k)))
            })
            .collect();
        self.add_loot(pieces, false);
    }
    fn add_loot(&mut self, pieces: Vec<(&'static str, f64, PartId, Piece)>, rack: bool) {
        let id = self.body.next;
        self.body.next += 1;
        let t = self.time;
        self.body.loot.push(Loot { id, pieces, t, rack });
    }
    fn drop_loot(&mut self, i: usize) {
        let l = self.body.loot.remove(i);
        for (_, _, id, _) in l.pieces {
            self.drop_part(id);
        }
    }
    /// The nearest loot crew member w could take, by index.
    pub fn loot_near(&self, w: usize) -> Option<usize> {
        let f = &self.crew[w].f;
        let r = self.body.tune.pick_range;
        self.body
            .loot
            .iter()
            .enumerate()
            .map(|(i, l)| (i, self.parts[l.pieces[0].2].mid().set_y(0.0).distance_to(f.pos.set_y(0.0))))
            .filter(|&(_, d)| d < r)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
    pub fn loot_by_id(&self, id: u32) -> Option<&Loot> {
        self.body.loot.iter().find(|l| l.id == id)
    }
    /// A loose part in the world: its cubes at a place, thrown with a speed. Kept as loot.
    fn throw_part(&mut self, g: Grid, p: V3, q: crate::math::Q4, v: V3) -> PartId {
        let n = self.parts.make(g, Owner::D, "chunk");
        let np = &mut self.parts[n];
        np.p = p;
        np.q = q;
        np.pp = p;
        np.pq = q;
        np.gone = true;
        let spin = V3::new(self.random() - 0.5, self.random() - 0.5, self.random() - 0.5).scale(6.0);
        let rb = self.body_for(
            n,
            GROUP::DEBRIS,
            GROUP::GROUND | GROUP::FIGHTER | GROUP::RAG | GROUP::DEBRIS,
            Some(v),
            Some(spin),
        );
        self.parts[n].rb = Some(rb);
        self.world.bodies[rb].set_angular_damping(0.6);
        self.parts.add(n);
        n
    }
    /// Drops the next test rack in a ring around crew member w, taking away the last one. The racks take turns:
    /// "sizes" (every limb kind in every size class, robot-made and the envoy's spares), "builds" (every build in
    /// the two sizes a small frame can take), "wrecks" (worn parts, chains of mixed builds and sizes, the envoy's
    /// big spares). Each part has a small random quirk to its strength and durability. For trying the fitting rules
    /// and what parts do without farming robots.
    /// Drops the named rack (see RACKS) next, then carries on in turn from it.
    pub fn drop_rack(&mut self, w: usize, name: &str) {
        if let Some(i) = RACKS.iter().position(|r| *r == name) {
            self.body.rack = i;
        }
        self.drop_test_parts(w);
    }
    pub fn drop_test_parts(&mut self, w: usize) {
        let chosen: Vec<u32> = self.body.of.iter().flatten().filter_map(|b| b.choosing).collect();
        let mut i = 0;
        while i < self.body.loot.len() {
            if self.body.loot[i].rack && !chosen.contains(&self.body.loot[i].id) {
                self.drop_loot(i);
            } else {
                i += 1;
            }
        }
        let t = self.body.tune.clone();
        let which = RACKS[self.body.rack % RACKS.len()];
        self.body.rack += 1;
        let plain = Build::PLAIN;
        let b = |name: &str| *t.builds.iter().find(|b| b.name == name).unwrap_or(&t.builds[0]);
        let (r, e) = (Maker::Robot, Maker::Envoy);
        let chains: [&[&str]; 5] = [&["uarmL", "farmL"], &["farmR"], &["thighL", "shinL", "footL"], &["shinR", "footR"], &["footL"]];
        // the test racks are for the type of bot you are; the yard has every type's
        let ty = self.body.get(w).map_or("upright", |b| b.plan);
        let even = |slots: &[&'static str], class: usize, m: Maker, bd: Build| -> Spec {
            Spec {
                segs: slots.iter().map(|&s| (s, class, m, bd)).collect(),
                worn: false,
                bot: ty,
            }
        };
        let mut specs: Vec<Spec> = Vec::new();
        // where each lies and which way it points (by default a ring round you, pointing out), and the signs
        let mut places: Vec<(V3, f64)> = Vec::new();
        self.body.signs.clear();
        let pos = self.crew[w].f.pos;
        match which {
            "yard" => {
                // whole bots to rebuild, tier by tier: in front of you every part of a medium (tier 1) robot of each
                // type, one row a type; behind you the same, large (tier 2)
                let legs: Vec<Vec<&'static str>> = ["L1", "L2", "L3", "R1", "R2", "R3"]
                    .into_iter()
                    .map(|n| vec![crate::body::slot_of("sleg", n), crate::body::slot_of("stip", n)])
                    .collect();
                let top = |hips: &'static str| -> Vec<Vec<&'static str>> {
                    vec![vec!["torso"], vec!["head"], vec![hips], vec!["uarmL", "farmL"], vec!["uarmR", "farmR"]]
                };
                let rows: [(&'static str, Vec<Vec<&'static str>>); 5] = [
                    ("upright", [top("pelvis"), vec![vec!["thighL", "shinL", "footL"], vec!["thighR", "shinR", "footR"]]].concat()),
                    ("tracked", [top("tracks"), vec![vec!["treadL"], vec!["treadR"]]].concat()),
                    ("spider", [top("hub"), legs].concat()),
                    (
                        "flyer",
                        [
                            top("pelvis"),
                            vec![vec!["thighL", "shinL", "footL"], vec!["thighR", "shinR", "footR"]],
                            ["jetL1", "jetR1", "jetL2", "jetR2"].map(|v| vec![v]).to_vec(),
                        ]
                        .concat(),
                    ),
                    // for any type: a power plant and as many batteries as the tier's torso has room for
                    ("internals", vec![vec!["plant"], vec!["cell1"], vec!["cell2"], vec!["cell3"]]),
                ];
                for (tier, class) in [(1usize, 1usize), (2, 2)] {
                    let k = scale_of(class);
                    // tier 1 ahead (+z), tier 2 behind; the parts point away from you so the rows stay apart
                    let (dir, gap_x, gap_z) = if tier == 1 { (1.0, 1.5, 2.2) } else { (-1.0, 1.5 * k, 2.2 * k) };
                    for (ri, (name, items)) in rows.iter().enumerate() {
                        let z = pos.z + dir * (3.0 + ri as f64 * gap_z);
                        let x0 = pos.x - 3.0 * gap_x;
                        self.body.signs.push((
                            V3::new(x0 - gap_x, 0.1, z),
                            format!("tier {tier} ({}): {name}", crate::body::CLASS_NAME[class]),
                        ));
                        for (j, slots) in items.iter().enumerate() {
                            if *name == "internals" && j > class + 1 {
                                break;
                            }
                            specs.push(Spec { bot: name, ..even(slots, class, r, plain) });
                            places.push((V3::new(x0 + j as f64 * gap_x, 0.5, z), dir * std::f64::consts::FRAC_PI_2));
                        }
                    }
                }
            }
            "sizes" => {
                for class in 0..4 {
                    for (ci, c) in chains.iter().enumerate() {
                        specs.push(even(c, class, r, plain));
                        // the envoy's spares only in its own two sizes, to keep the ring readable
                        if class <= 1 && ci % 2 == 0 {
                            specs.push(even(c, class, e, plain));
                        }
                    }
                }
            }
            "builds" => {
                for bd in t.builds.iter().skip(1) {
                    for class in 0..2 {
                        for c in &chains {
                            specs.push(even(c, class, r, *bd));
                        }
                    }
                }
            }
            _ => {
                let seg = |s: &'static str, class: usize, m: Maker, bd: Build| (s, class, m, bd);
                let worn = |mut sp: Spec| {
                    sp.worn = true;
                    sp
                };
                specs.extend([
                    worn(even(&["farmR"], 0, r, plain)),
                    worn(even(&["farmR"], 1, r, plain)),
                    worn(even(&["uarmL", "farmL"], 1, r, b("plated"))),
                    worn(even(&["thighL", "shinL", "footL"], 0, r, b("long"))),
                    worn(even(&["shinR", "footR"], 1, e, plain)),
                    // mixed chains: builds, then sizes, then both
                    Spec { segs: vec![seg("uarmL", 1, r, b("long")), seg("farmL", 1, r, b("plated"))], worn: false, bot: ty },
                    Spec { segs: vec![seg("uarmL", 0, r, b("strut")), seg("farmL", 1, r, plain)], worn: false, bot: ty },
                    Spec { segs: vec![seg("uarmL", 0, r, plain), seg("farmL", 2, r, plain)], worn: false, bot: ty },
                    Spec { segs: vec![seg("thighL", 0, r, b("stub")), seg("shinL", 1, r, b("long")), seg("footL", 0, r, b("plated"))], worn: false, bot: ty },
                    Spec { segs: vec![seg("thighL", 1, r, plain), seg("shinL", 0, r, b("strut")), seg("footL", 1, e, plain)], worn: false, bot: ty },
                    Spec { segs: vec![seg("thighL", 0, r, plain), seg("shinL", 2, r, plain), seg("footL", 1, r, plain)], worn: false, bot: ty },
                    Spec { segs: vec![seg("shinR", 1, e, b("long")), seg("footR", 0, r, b("stub"))], worn: false, bot: ty },
                    // the envoy's big spares
                    even(&["uarmL", "farmL"], 2, e, plain),
                    even(&["farmR"], 3, e, plain),
                    even(&["thighL", "shinL", "footL"], 2, e, b("plated")),
                    // a pair of strut legs, a pair of stub arms
                    even(&["thighL", "shinL", "footL"], 0, r, b("strut")),
                    even(&["thighR", "shinR", "footR"], 0, r, b("strut")),
                    even(&["farmL"], 0, r, b("stub")),
                    even(&["farmR"], 0, r, b("stub")),
                ]);
            }
        }
        if which != "yard" {
            // the racks' limbs as your type has them
            for sp in &mut specs {
                sp.segs = sp
                    .segs
                    .iter()
                    .filter_map(|&(s, c, m, bd)| for_type(&[s], ty).first().map(|&t| (t, c, m, bd)))
                    .collect();
            }
            specs.retain(|sp| !sp.segs.is_empty());
        }
        let robot = robot_grids(self.random());
        let mine = fighter_grids();
        let n = specs.len();
        for (k, sp) in specs.into_iter().enumerate() {
            let (at, a) = places.get(k).copied().unwrap_or_else(|| {
                let a = k as f64 * 0.47;
                let rr = 2.4 + 0.11 * k as f64;
                (pos + V3::new(a.cos() * rr, 0.5, a.sin() * rr), a)
            });
            // lying on the floor, pointing out from you
            let lie = crate::math::Q4::from_axis_angle(crate::math::UP, -a)
                .multiply(crate::math::Q4::from_axis_angle(crate::math::Z, std::f64::consts::FRAC_PI_2));
            let quirk = 0.8 + 0.4 * self.random();
            let mut pieces = Vec::new();
            let mut prev: Option<(PartId, V3)> = None;
            let mut p = at;
            for &(slot, class, maker, bd) in &sp.segs {
                let src = match maker {
                    Maker::Robot => &robot,
                    Maker::Envoy => &mine,
                };
                let (kind, side) = kind_of(slot);
                let mut g = kit::grid(kind, side, maker, src, sp.bot);
                g.k = scale_of(class) * t.type_size(sp.bot);
                g.form = kit::form(&bd, kind, sp.bot);
                let bottom = {
                    let bb = g.bounds();
                    bb.mid[1] - bb.half[1]
                };
                let id = self.throw_part(g, p, lie, V3::new(0.0, 0.5, 0.0));
                if let Some((pid, pp)) = prev {
                    let at = (p - pp).apply_quaternion(self.parts[pid].q.invert());
                    let (ra, rb) = (self.parts[pid].rb.unwrap(), self.parts[id].rb.unwrap());
                    self.world.insert_impulse_joint(
                        ra,
                        rb,
                        SphericalJointBuilder::new()
                            .local_anchor1(at.r())
                            .local_anchor2(Vector::ZERO)
                            .contacts_enabled(false), // joined segments overlap at the joint: never push apart
                    );
                }
                prev = Some((id, p));
                // the next segment hangs from this one's far end
                p = p + V3::new(0.0, bottom, 0.0).apply_quaternion(lie);
                let mut piece = match maker {
                    Maker::Robot => Piece::robot(&t, class),
                    Maker::Envoy => Piece::own(&t, class),
                }
                .built(bd)
                .of(sp.bot, kind);
                piece.strength *= quirk;
                piece.hp_max *= 2.0 - quirk;
                piece.hp = piece.hp_max * if sp.worn { t.worn } else { 1.0 };
                pieces.push((kind, side, id, piece));
            }
            self.add_loot(pieces, true);
        }
        let msg = if which == "yard" {
            format!("Parts yard: {n} parts, tier 1 ahead of you, tier 2 behind (N for the next rack)")
        } else {
            format!("Test rack \"{which}\": {n} parts around you (N for the next rack)")
        };
        self.say(w, msg);
    }

    // ================================================================ the construction screen and grafting
    /// Opens the construction screen for the loot at index i (standing, not already grafting).
    pub fn open_graft(&mut self, w: usize, i: usize) -> bool {
        let up = self.crew[w].f.up;
        let Some(id) = self.body.loot.get(i).map(|l| l.id) else {
            return false;
        };
        let Some(b) = self.body.get_mut(w) else { return false };
        if !up || b.graft.is_some() {
            return false;
        }
        b.choosing = Some(id);
        true
    }
    pub fn close_graft(&mut self, w: usize) {
        if let Some(b) = self.body.get_mut(w) {
            b.choosing = None;
        }
    }
    /// Where the open screen's part could go (see Body::fits).
    pub fn graft_options(&self, w: usize) -> Vec<(usize, Result<Vec<usize>, String>)> {
        let Some(b) = self.body.get(w) else { return Vec::new() };
        let Some(l) = b.choosing.and_then(|id| self.loot_by_id(id)) else {
            return Vec::new();
        };
        b.fits(l, &self.body.tune)
    }
    /// The open screen's part goes onto node `at`: nano-matter takes it in, and grafts it over a few seconds. Any real
    /// part it replaces falls to the floor as loot.
    pub fn start_graft(&mut self, w: usize, at: usize) -> Result<(), String> {
        let opts = self.graft_options(w);
        let into = match opts.into_iter().find(|(i, _)| *i == at) {
            Some((_, Ok(into))) => into,
            Some((_, Err(why))) => return Err(why),
            None => return Err("that coupling does not take this part".into()),
        };
        let b = self.body.get(w).expect("body");
        let li = self
            .body
            .loot
            .iter()
            .position(|l| Some(l.id) == b.choosing)
            .ok_or("the part is gone")?;
        let loot = self.body.loot[li].clone();
        let real = |s: &Sim, node: usize| matches!(s.body.get(w).unwrap().nodes[node].fill, Fill::Part(_));
        // what is there now comes off first: a limb with the rest of its chain, a torso, hips or head alone
        for &node in into.iter().rev() {
            if real(self, node) {
                let core = self.body.get(w).unwrap().nodes[node].job == Job::Core;
                self.pop_node(w, node, false, !core);
            }
        }
        let t = self.body.tune.clone();
        let mut filled = Vec::new();
        let at_p = self.parts[loot.pieces[0].2].mid();
        for (j, &node) in into.iter().enumerate() {
            let (_, from_side, lid, piece) = &loot.pieces[j];
            let mut piece = piece.clone();
            piece.graft(&t);
            let (slot, side) = {
                let n = &self.body.get(w).unwrap().nodes[node];
                (n.slot, n.side)
            };
            let mut g = to_side(&self.parts[*lid].grid, *from_side, side);
            g.k = scale_of(piece.class) * self.body.get(w).unwrap().k;
            g.form = kit::form(&piece.build, loot.pieces[j].0, piece.bot);
            if let Some(id) = self.crew[w].f.parts.get(slot) {
                self.set_grid(id, g);
            }
            self.body.get_mut(w).unwrap().nodes[node].fill = Fill::Part(piece.clone());
            filled.push((node, piece));
        }
        // a torso brings the core: the frame takes its size, and every gap with it
        let root = into.iter().find(|&&n| self.body.get(w).unwrap().nodes[n].parent.is_none()).copied();
        if let Some(r) = root {
            let class = filled.iter().find(|(n, _)| *n == r).map(|(_, p)| p.class);
            let b = self.body.get_mut(w).unwrap();
            if let Some(c) = class
                && c != b.class
            {
                b.class = c;
                self.apply_body(w);
                // a smaller torso: batteries past its room, and internals bigger than it, come out
                let b = self.body.get(w).unwrap();
                let out: Vec<usize> = (0..b.nodes.len())
                    .filter(|&i| b.nodes[i].job == Job::Inner && matches!(&b.nodes[i].fill, Fill::Part(p) if !b.open(i) || p.class > c))
                    .collect();
                for i in out {
                    self.pop_node(w, i, false, false);
                }
            }
        }
        // a chain longer than the limb it went into: the segments left over stay on the floor, a part of their own
        let li = self.body.loot.iter().position(|l| l.id == loot.id).expect("the part is still there");
        let mut taken = self.body.loot.remove(li);
        let left: Vec<_> = taken.pieces.split_off(into.len());
        for (_, _, id, _) in taken.pieces {
            self.drop_part(id);
        }
        if !left.is_empty() {
            self.add_loot(left, loot.rack);
        }
        self.emit("melt", ev!["pts" => vec![at_p, at_p, at_p], "v" => V3::new(0.0, 2.0, 0.0), "dir" => crate::math::UP, "s" => 6.0]);
        let name = loot.name();
        let b = self.body.get_mut(w).unwrap();
        b.choosing = None;
        let core = filled.iter().any(|(n, _)| b.nodes[*n].job == Job::Core && b.nodes[*n].kind != "head");
        b.graft = Some(Grafting {
            into: filled,
            t: 0.0,
            dur: t.graft_time * if core { t.core_graft } else { 1.0 },
        });
        self.say(w, format!("Grafting the {name}"));
        Ok(())
    }
    /// 0..1 through a graft under way, and the nodes being filled.
    pub fn graft_progress(&self, w: usize) -> Option<(f64, Vec<usize>)> {
        let g = self.body.get(w)?.graft.as_ref()?;
        Some(((g.t / g.dur).min(1.0), g.into.iter().map(|(n, _)| *n).collect()))
    }
    /// A part comes off the body whole, with the real parts beyond it down its chain if `follow`, and lies as loot;
    /// nano-matter fills the gap.
    pub fn pop_node(&mut self, w: usize, i: usize, thrown: bool, follow: bool) {
        let Some(b) = self.body.get(w).cloned() else { return };
        let mut chain = vec![i];
        let mut at = i;
        while follow {
            let next = b.children(at).find(|&c| matches!(b.nodes[c].fill, Fill::Part(_)));
            match next {
                Some(c) => {
                    chain.push(c);
                    at = c;
                }
                None => break,
            }
        }
        let f = &self.crew[w].f;
        let away = yaw_dir(f.facing + b.nodes[i].side * std::f64::consts::FRAC_PI_2);
        let v = V3::from(self.world.bodies[f.root].linvel()) + away.scale(if thrown { 3.5 } else { 1.5 }) + V3::new(0.0, 2.5, 0.0);
        let mut pieces = Vec::new();
        let mut prev: Option<PartId> = None;
        for &node in &chain {
            let n = &b.nodes[node];
            let Fill::Part(piece) = &n.fill else { continue };
            let fid = self.crew[w].f.parts.get(n.slot);
            let (g, p, q) = match fid {
                Some(id) => {
                    let part = &self.parts[id];
                    (part.grid.clone(), part.p, part.q)
                }
                None => {
                    // an internal, never drawn on the body: its own model, out of the chest
                    let mut g = kit::grid(n.kind, 0.0, piece.maker, &fighter_grids(), "");
                    g.k = scale_of(piece.class);
                    let chest = self.crew[w].f.parts.get("torso").map(|t| (self.parts[t].p, self.parts[t].q));
                    let (p, q) = chest.unwrap_or((self.crew[w].f.pos + V3::new(0.0, 1.3, 0.0), crate::math::Q4::IDENTITY));
                    (g, p + V3::new(0.0, 0.35 * b.size(), 0.0), q)
                }
            };
            let lid = self.throw_part(g, p, q, v);
            if let Some(pid) = prev {
                let at = (self.parts[lid].p - self.parts[pid].p).apply_quaternion(self.parts[pid].q.invert());
                let (ra, rb) = (self.parts[pid].rb.unwrap(), self.parts[lid].rb.unwrap());
                self.world.insert_impulse_joint(
                    ra,
                    rb,
                    SphericalJointBuilder::new()
                        .local_anchor1(at.r())
                        .local_anchor2(Vector::ZERO)
                        .contacts_enabled(false), // joined segments overlap at the joint: never push apart
                );
            }
            prev = Some(lid);
            pieces.push((n.kind, n.side, lid, piece.clone()));
            let k = b.size();
            if let Some(id) = fid {
                self.set_grid(id, Self::nano(n.kind, n.side, k, b.plan));
            }
            self.body.get_mut(w).unwrap().nodes[node].fill = Fill::Liquid;
        }
        if pieces.is_empty() {
            return;
        }
        let p0 = self.parts[pieces[0].2].p;
        self.add_loot(pieces, false);
        if thrown {
            let name = self.body.loot.last().unwrap().name();
            self.say(w, format!("Your {name} was knocked off"));
            self.emit("zsever", ev!["p" => p0, "what" => "arm", "dir" => away]);
        }
    }

    // ================================================================ once a frame
    /// Everything a body does over dt seconds of sim time: the power store, wear and knock-offs from hits, the graft
    /// under way, loose parts aging. Call after the frame's sim steps.
    pub fn step_body(&mut self, dt: f64) {
        for w in 0..self.body.of.len().min(self.crew.len()) {
            if self.body.of[w].is_none() {
                continue;
            }
            // a reset made a new fighter: a new small body, and the old loose parts are gone with the old world
            let torso = self.crew[w].f.parts.get("torso");
            if self.body.get(w).unwrap().applied != torso {
                self.body.loot.clear();
                self.start_body(w);
                continue;
            }
            self.step_one(w, dt);
        }
        let now = self.time;
        let keep = self.body.tune.loot_keep;
        let max = self.body.tune.loot_max;
        let chosen: Vec<u32> = self.body.of.iter().flatten().filter_map(|b| b.choosing).collect();
        let mut i = 0;
        while i < self.body.loot.len() {
            let l = &self.body.loot[i];
            let old = now - l.t > keep && !chosen.contains(&l.id) && !l.rack;
            let fell = self.parts[l.pieces[0].2].p.y < -5.0;
            if old || fell {
                self.drop_loot(i);
            } else {
                i += 1;
            }
        }
        // the test rack can hold more; only robot loot is capped
        let robots: Vec<usize> = (0..self.body.loot.len())
            .filter(|&i| {
                let l = &self.body.loot[i];
                l.pieces[0].3.maker == Maker::Robot && !l.rack && !chosen.contains(&l.id)
            })
            .collect();
        if robots.len() > max * 4 {
            self.drop_loot(robots[0]);
        }
    }
    fn step_one(&mut self, w: usize, dt: f64) {
        let t: Tune = self.body.tune.clone();
        let (stamp, hits, up) = (self.crew[w].f.stamp, self.log.robot_hits, self.crew[w].f.up);
        let speed = V3::from(self.world.bodies[self.crew[w].f.root].linvel()).length();
        let lifting = self.flying(w);
        let b = self.body.get_mut(w).unwrap();
        // the power store: a flyer's jets draw to hold it up, the more the faster it goes, while it is in the air
        let draw = b.draw(&t) + if lifting { t.lift_hover + t.lift_move * speed } else { 0.0 };
        let blows = stamp.wrapping_sub(b.seen_stamp).min(4);
        b.seen_stamp = stamp;
        // the store as a share of what the batteries hold: the plant fills it, the parts and blows drain it
        let store = b.store(&t);
        let regen = b.regen(&t);
        b.power = (b.power + ((regen - draw) * dt - blows as f64 * t.swing_cost) / store).clamp(0.0, 1.0);
        // hits taken: wear on the part struck, and an oversized coupling may let go
        let new_hits = if hits >= b.seen_hits { hits - b.seen_hits } else { 0 };
        b.seen_hits = hits;
        // a graft under way
        let mut done = None;
        if let Some(g) = &mut b.graft {
            g.t += dt;
            if g.t >= g.dur {
                let names: Vec<&str> = g.into.iter().map(|(n, _)| b.nodes[*n].slot).collect();
                done = Some(names.join(" and "));
            }
        }
        if let Some(what) = done {
            b.graft = None;
            self.say(w, format!("Grafted: {what}"));
        }
        if !up {
            return;
        }
        for _ in 0..new_hits {
            let b = self.body.get(w).unwrap();
            let pool: Vec<(usize, f64)> = (0..b.nodes.len())
                .filter(|&i| !matches!(b.nodes[i].job, Job::Core | Job::Inner) && matches!(b.nodes[i].fill, Fill::Part(_)))
                .map(|i| {
                    let wgt = if b.nodes[i].job == Job::Arm { 2.0 } else { 1.0 } * if b.oversized(i) { 2.0 } else { 1.0 };
                    (i, wgt)
                })
                .collect();
            let total: f64 = pool.iter().map(|p| p.1).sum();
            if total <= 0.0 {
                break;
            }
            let mut pick = self.random() * total;
            let mut hit = pool[0].0;
            for &(i, wgt) in &pool {
                if pick < wgt {
                    hit = i;
                    break;
                }
                pick -= wgt;
            }
            let roll = self.random();
            let b = self.body.get_mut(w).unwrap();
            let oversized = b.oversized(hit);
            let gone = if let Fill::Part(p) = &mut b.nodes[hit].fill {
                p.hp -= t.hit_wear;
                p.hp <= 0.0 || (oversized && roll < t.oversized_pop)
            } else {
                false
            };
            if gone {
                self.pop_node(w, hit, true, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::body::{Fill, NANO};
    use crate::sim::{Cfg, Sim};

    fn arena() -> Sim {
        let mut s = Sim::new(Cfg {
            mobs: 3,
            foe: "none".into(),
            ..Cfg::default()
        });
        s.start_body(0);
        s
    }
    fn run(s: &mut Sim, n: usize) {
        for _ in 0..n {
            s.bind(0);
            s.step();
            s.events.clear();
        }
        s.step_body(n as f64 * crate::core::DT);
    }

    /// Grafts the first loose part of this kind and class into a slot, at once (the graft's seconds skipped), then
    /// checks the fighter has a part for every slot of the tree and no other, and lets it stand a moment.
    fn graft(s: &mut Sim, kind: &str, class: usize, slot: &str) {
        let li = s
            .body
            .loot
            .iter()
            .position(|l| {
                let p = &l.pieces[0].3;
                let ty = s.body_of(0).unwrap().plan;
                l.pieces[0].0 == kind && p.class == class && (p.bot.is_empty() || p.bot == ty)
            })
            .unwrap_or_else(|| panic!("no loose {kind} of class {class} for this type"));
        let id = s.body.loot[li].id;
        s.body.get_mut(0).unwrap().choosing = Some(id);
        let node = s.body_of(0).unwrap().slot(slot).unwrap_or_else(|| panic!("no slot {slot}"));
        s.start_graft(0, node).unwrap_or_else(|e| panic!("{kind} into {slot}: {e}"));
        s.body.get_mut(0).unwrap().graft = None;
        let b = s.body_of(0).unwrap();
        let mut slots: Vec<&str> = b.nodes.iter().filter(|n| n.job != crate::body::Job::Inner).map(|n| n.slot).collect();
        let mut parts: Vec<&str> = s.crew[0].f.parts.iter().map(|(n, _)| n).collect();
        slots.sort();
        parts.sort();
        assert_eq!(slots, parts, "after {kind} into {slot}");
        run(s, 40);
        assert!(s.crew[0].f.up, "fell over after {kind} into {slot}");
    }
    /// Walks it forward a second, then knocks it down and lets it get up: everything stays finite and it stands
    /// again. Returns how far its feet got (the spider's own feet, if it has them).
    fn walk_and_fall(s: &mut Sim) -> f64 {
        let root = s.crew[0].f.root;
        let start = s.crew[0].f.pos;
        let feet0: Vec<crate::math::V3> = s.body_of(0).unwrap().feet.iter().map(|f| f.1.p).collect();
        for _ in 0..120 {
            s.world.bodies[root].set_linvel(rapier3d::prelude::Vector::new(0.0, 0.0, 2.0), true);
            s.bind(0);
            s.step();
            s.events.clear();
        }
        let moved = (s.crew[0].f.pos - start).length();
        assert!(moved > 1.0, "it did not move ({moved:.2} m)");
        let feet1: Vec<crate::math::V3> = s.body_of(0).unwrap().feet.iter().map(|f| f.1.p).collect();
        let stepped = feet0.iter().zip(&feet1).map(|(a, b)| (*a - *b).length()).fold(0.0, f64::max);
        s.bind(0);
        s.fall();
        run(s, 900);
        let f = &s.crew[0].f;
        assert!(f.up, "it did not get up");
        for (n, id) in f.parts.iter() {
            assert!(s.parts[id].p.y.is_finite(), "{n} is not finite");
        }
        stepped
    }

    /// The yard's loose parts settle on the floor and lie still: nothing keeps jumping about on its own.
    #[test]
    fn the_yard_lies_still() {
        let mut s = Sim::new(Cfg {
            mobs: 0,
            foe: "none".into(),
            ..Cfg::default()
        });
        s.start_body(0);
        s.drop_rack(0, "yard");
        run(&mut s, 600);
        let mut worst = (0.0f64, String::new());
        for _ in 0..240 {
            s.bind(0);
            s.step();
            s.events.clear();
            for l in &s.body.loot {
                for (k, _, id, p) in &l.pieces {
                    let rb = s.parts[*id].rb.unwrap();
                    let b = &s.world.bodies[rb];
                    let v = crate::math::V3::from(b.linvel()).length() + 0.3 * crate::math::V3::from(b.angvel()).length();
                    if v > worst.0 {
                        worst = (v, format!("class {} {k}", p.class));
                    }
                }
            }
        }
        for l in &s.body.loot {
            for (k, _, id, p) in &l.pieces {
                let rb = s.parts[*id].rb.unwrap();
                let b = &s.world.bodies[rb];
                let v = crate::math::V3::from(b.linvel()).length();
                if v > 1.0 {
                    eprintln!("{} {k} class {} rack {} at {:?} v {:.1} n {}", l.id, p.class, l.rack, s.parts[*id].p, v, l.pieces.len());
                }
            }
        }
        assert!(worst.0 < 0.3, "still moving after 5 s: {} at {:.2}", worst.1, worst.0);
    }

    /// The parts yard, for each bot type: started small as that type, then every part of a medium bot of the type
    /// grafted (torso first, so the frame grows and nothing is oversized), then the same large. Every step the fighter
    /// keeps a part for each slot and none else, walks, falls and gets up.
    #[test]
    fn rebuild_each_bot_type_from_the_yard() {
        for (ty, hips, limbs) in [
            ("upright", "pelvis", &[("thigh", "thighL"), ("thigh", "thighR")][..]),
            ("tracked", "tracks", &[("tread", "treadL"), ("tread", "treadR")][..]),
            (
                "spider",
                "hub",
                &[("sleg", "slegL1"), ("sleg", "slegL2"), ("sleg", "slegL3"), ("sleg", "slegR1"), ("sleg", "slegR2"), ("sleg", "slegR3")][..],
            ),
            (
                "flyer",
                "pelvis",
                &[("thigh", "thighL"), ("thigh", "thighR"), ("jet", "jetL1"), ("jet", "jetR1"), ("jet", "jetL2"), ("jet", "jetR2")][..],
            ),
        ] {
            let mut s = Sim::new(Cfg {
                mobs: 0,
                foe: "none".into(),
                ..Cfg::default()
            });
            s.start_body(0);
            s.start_as(0, ty);
            assert_eq!((s.body_of(0).unwrap().hips(), s.body_of(0).unwrap().plan), (hips, ty));
            s.drop_rack(0, "yard");
            assert_eq!(s.body.loot.len(), 79, "two tiers of 7 upright, 7 tracked, 11 spider, 11 flyer parts and the internals");
            assert_eq!(s.body.signs.len(), 10);
            for class in [1, 2] {
                for &(kind, slot) in [("torso", "torso"), ("head", "head"), (hips, "pelvis"), ("uarm", "uarmL"), ("uarm", "uarmR")]
                    .iter()
                    .chain(limbs)
                {
                    graft(&mut s, kind, class, slot);
                }
                for c in 1..=class + 1 {
                    graft(&mut s, "cell", class, &format!("cell{c}"));
                }
                graft(&mut s, "plant", class, "plant");
                let b = s.body_of(0).unwrap();
                assert_eq!(b.class, class, "{ty}: the torso brings the frame's size");
                for n in b.nodes.iter().enumerate().filter(|(i, _)| b.open(*i)).map(|(_, n)| n) {
                    assert!(matches!(&n.fill, Fill::Part(p) if p.class == class), "{ty}: {} is not class {class}", n.slot);
                }
                assert_eq!(b.n_oversized(), 0);
                if ty == "flyer" {
                    s.body.get_mut(0).unwrap().power = 1.0; // the lifters drain it as it flies about
                }
                let stepped = walk_and_fall(&mut s);
                if ty == "spider" {
                    assert!(stepped > 0.5, "the spider's feet did not step ({stepped:.2} m)");
                }
            }
            // the hips of another type never couple
            let other = if hips == "hub" { "tracks" } else { "hub" };
            let li = s.body.loot.iter().position(|l| l.pieces[0].0 == other).unwrap();
            s.body.get_mut(0).unwrap().choosing = Some(s.body.loot[li].id);
            assert!(s.graft_options(0).is_empty(), "{ty} took {other}");
            s.close_graft(0);
        }
    }

    /// The power plant and the batteries, inside the torso: a small bot's store and refill are what they always
    /// were; a medium battery will not fit in a small torso; a medium torso has room for two, and with medium
    /// batteries and plant the bot stores more and refills faster.
    #[test]
    fn internals_set_the_power() {
        let mut s = Sim::new(Cfg {
            mobs: 0,
            foe: "none".into(),
            ..Cfg::default()
        });
        s.start_body(0);
        let t = s.body.tune.clone();
        let b = s.body_of(0).unwrap();
        assert_eq!((b.room(), b.store(&t), b.regen(&t)), (1, t.cell_store, t.power_regen));
        s.drop_rack(0, "yard");
        let cell = s.body.loot.iter().find(|l| l.pieces[0].0 == "cell" && l.pieces[0].3.class == 1).unwrap().id;
        s.body.get_mut(0).unwrap().choosing = Some(cell);
        let opts = s.graft_options(0);
        assert_eq!(opts.len(), 4, "four battery sockets: {opts:?}");
        assert!(opts.iter().all(|(_, r)| r.is_err()), "a medium battery in a small torso: {opts:?}");
        s.close_graft(0);
        graft(&mut s, "torso", 1, "torso");
        assert_eq!(s.body_of(0).unwrap().room(), 2);
        let (store0, regen0) = (s.body_of(0).unwrap().store(&t), s.body_of(0).unwrap().regen(&t));
        graft(&mut s, "cell", 1, "cell1");
        graft(&mut s, "cell", 1, "cell2");
        graft(&mut s, "plant", 1, "plant");
        let b = s.body_of(0).unwrap();
        assert!(b.store(&t) > store0 * 1.4, "{} vs {store0}", b.store(&t));
        assert!(b.regen(&t) > regen0 * 1.1, "{} vs {regen0}", b.regen(&t));
        // the old small battery and plant lie on the floor, made for any type
        assert!(s.body.loot.iter().any(|l| l.pieces[0].0 == "cell" && l.pieces[0].3.class == 0 && l.pieces[0].3.bot.is_empty()));
        assert!(s.body.loot.iter().any(|l| l.pieces[0].0 == "plant" && l.pieces[0].3.class == 0));
        // back to a small torso: the second battery has no room and comes out
        let n = s.body.loot.len();
        let id = s.body.loot.iter().find(|l| l.pieces[0].0 == "torso" && l.pieces[0].3.class == 0).expect("the old small torso").id;
        s.body.get_mut(0).unwrap().choosing = Some(id);
        let at = s.body_of(0).unwrap().slot("torso").unwrap();
        s.start_graft(0, at).unwrap();
        let b = s.body_of(0).unwrap();
        assert_eq!(b.room(), 1);
        assert!(s.body.loot.len() > n, "a battery came out");
    }

    /// The flyer: built smaller than the others class for class. It walks; held up it takes off and climbs, let go it
    /// holds its height, flying costs power, down it lands and walks again; with the store empty in the air it drops.
    #[test]
    fn the_flyer_walks_and_flies() {
        let mut s = Sim::new(Cfg {
            mobs: 0,
            foe: "none".into(),
            ..Cfg::default()
        });
        s.start_body(0);
        let up_size = s.body_of(0).unwrap().size();
        s.start_as(0, "flyer");
        let t = s.body.tune.clone();
        let b = s.body_of(0).unwrap();
        assert!((b.size() - up_size * t.flyer_size).abs() < 1e-9);
        assert!((b.height() - 1.2 * t.flyer_size).abs() < 1e-9, "a small flyer is about a metre: {}", b.height());
        assert!(s.sizes(0).lift > 0.9, "{}", s.sizes(0).lift);
        let height = |s: &Sim| s.crew[0].f.lift;
        let go = |s: &mut Sim, wish: crate::math::V3, n: usize| {
            for _ in 0..n {
                s.crew[0].f.wish = wish;
                s.bind(0);
                s.step();
                s.events.clear();
                s.step_body(crate::core::DT);
            }
        };
        run(&mut s, 60);
        // walks on its legs, on the floor, drawing nothing for flight
        let x0 = s.crew[0].f.pos;
        go(&mut s, crate::math::V3::new(0.0, 0.0, 1.0), 120);
        assert!((s.crew[0].f.pos - x0).length() > 1.5, "it should walk");
        assert!(height(&s) < 0.06 && !s.flying(0));
        // up: off the floor and climbing
        go(&mut s, crate::math::V3::new(0.0, 1.0, 0.0), 120);
        assert!(height(&s) > 2.0, "it should climb: {:.2}", height(&s));
        assert!(s.body_of(0).unwrap().jets > 0.9, "the jets swing out");
        // let go: it holds its height
        go(&mut s, crate::math::V3::ZERO, 60);
        let h = height(&s);
        go(&mut s, crate::math::V3::ZERO, 120);
        assert!((height(&s) - h).abs() < 0.25, "it should hover: {h:.2} -> {:.2}", height(&s));
        // flying about costs power
        let p0 = s.body_of(0).unwrap().power;
        go(&mut s, crate::math::V3::new(1.0, 0.0, 0.0), 240);
        let p1 = s.body_of(0).unwrap().power;
        assert!(p1 < p0, "flying should drain the store: {p0:.2} -> {p1:.2}");
        assert!(s.crew[0].f.up);
        // down: it lands and walks again, the jets tucked in
        go(&mut s, crate::math::V3::new(0.0, -1.0, 0.0), 240);
        go(&mut s, crate::math::V3::ZERO, 60);
        assert!(height(&s) < 0.06 && !s.flying(0), "it should land: {:.2}", height(&s));
        assert!(s.body_of(0).unwrap().jets < 0.1, "the jets tuck in");
        // up again, then the store empties with the plant out: it drops
        go(&mut s, crate::math::V3::new(0.0, 1.0, 0.0), 90);
        assert!(height(&s) > 1.0);
        s.body.tune.power_regen = 0.0;
        s.body.get_mut(0).unwrap().power = 0.0;
        go(&mut s, crate::math::V3::ZERO, 240);
        assert_eq!(s.sizes(0).lift, 0.0);
        assert!(height(&s) < 0.1, "it should drop: {:.2}", height(&s));
    }

    /// Enemy robots built of their own parts (Cfg::mixed_robots): every rank comes, scrap ones are patched together
    /// from mismatched parts, each part is drawn at its own size and build, they walk and fight on it, and a limb cut
    /// off one is the part it was.
    #[test]
    fn enemy_robots_are_built_of_their_own_parts() {
        let mut s = Sim::new(Cfg {
            mobs: 24,
            foe: "none".into(),
            mixed_robots: true,
            ..Cfg::default()
        });
        s.start_body(0);
        let live = s.mobs.live.clone();
        assert!(live.len() >= 12, "{} robots", live.len());
        let mut ranks: Vec<&str> = live.iter().map(|&z| s.mobs.get(z).rank).collect();
        ranks.sort();
        ranks.dedup();
        assert_eq!(ranks, ["cutter", "heavy", "scrap", "soldier"], "every rank comes");
        let odd = |b: &crate::body::Body| {
            b.nodes.iter().any(|n| matches!(&n.fill, Fill::Part(p) if p.class != b.class || p.build.name != ""))
        };
        let mut patched = 0;
        for &z in &live {
            let m = s.mobs.get(z);
            let b = m.kit.as_ref().expect("a kit");
            match m.rank {
                "scrap" => patched += odd(b) as usize,
                // a proper set: every part the frame's size
                _ => assert!(b.nodes.iter().all(|n| matches!(&n.fill, Fill::Part(p) if p.class == b.class)), "{} is a full set", m.rank),
            }
            for (name, id) in m.parts.iter() {
                let i = b.slot(name).expect("a slot for each part");
                let Fill::Part(p) = &b.nodes[i].fill else { panic!() };
                assert!((s.parts[id].grid.k - crate::body::scale_of(p.class)).abs() < 1e-9, "{name} drawn at its size");
            }
        }
        assert!(patched > 0, "some scrap robot is patched together");
        // they come for you on whatever legs they have
        for _ in 0..600 {
            s.bind(0);
            s.step();
            s.events.clear();
        }
        for &z in &s.mobs.live.clone() {
            for (n, id) in s.mobs.get(z).parts.iter() {
                assert!(s.parts[id].p.y.is_finite() && s.parts[id].p.y > -1.0, "robot part {n}");
            }
        }
        // an arm cut off a robot lies as the part it was on it
        let z = *s.mobs.live.iter().find(|&&z| s.mobs.get(z).alive).expect("a robot standing");
        let b = s.mobs.get(z).kit.clone().unwrap();
        let want = match &b.nodes[b.slot("uarmL").unwrap()].fill {
            Fill::Part(p) => (p.class, p.build.name),
            _ => unreachable!(),
        };
        let n = s.body.loot.len();
        s.sever_mob(z, "uarmL", crate::math::V3::new(1.0, 0.0, 0.0));
        assert_eq!(s.body.loot.len(), n + 1, "the arm lies as loot");
        let l = s.body.loot.last().unwrap();
        assert_eq!((l.pieces[0].0, l.pieces[0].3.class, l.pieces[0].3.build.name), ("uarm", want.0, want.1));
    }

    /// Each type of bot has its own gear: a spider's arm will not couple on an upright bot, an upright's arm not on a
    /// spider; a head couples on any type, whoever it came off.
    #[test]
    fn gear_is_locked_to_its_type() {
        let mut s = Sim::new(Cfg {
            mobs: 0,
            foe: "none".into(),
            ..Cfg::default()
        });
        s.start_body(0);
        s.start_as(0, "spider");
        s.drop_rack(0, "yard");
        let pick = |s: &mut Sim, kind: &str, bot: &str| {
            let l = s.body.loot.iter().find(|l| l.pieces[0].0 == kind && l.pieces[0].3.class == 1 && l.pieces[0].3.bot == bot).unwrap();
            s.body.get_mut(0).unwrap().choosing = Some(l.id);
            s.graft_options(0)
        };
        let opts = pick(&mut s, "uarm", "upright");
        assert_eq!(opts.len(), 2, "both arm couplings are listed: {opts:?}");
        assert!(opts.iter().all(|(_, r)| r.as_ref().is_err_and(|e| e.contains("upright"))), "{opts:?}");
        let opts = pick(&mut s, "uarm", "spider");
        assert!(opts.iter().all(|(_, r)| r.is_ok()), "{opts:?}");
        let heads: Vec<u32> = s.body.loot.iter().filter(|l| l.pieces[0].0 == "head").map(|l| l.id).collect();
        assert!(heads.len() >= 3 && s.body.loot.iter().filter(|l| l.pieces[0].0 == "head").all(|l| l.pieces[0].3.bot.is_empty()));
        s.body.get_mut(0).unwrap().choosing = Some(heads[0]);
        assert!(s.graft_options(0).iter().all(|(_, r)| r.is_ok()), "a head fits any type");
        // the spider's own parts are its own colours, not the upright's
        let farm = s.crew[0].f.parts.get("farmL").unwrap();
        assert!(!s.parts[farm].grid.mat.contains(&crate::voxels::MAT::BONE), "the spider's arm is painted as a spider's");
        s.close_graft(0);
    }
    /// The envoy starts small with nano-matter gaps, stands and walks at its size.
    #[test]
    fn starts_small_with_gaps() {
        let mut s = arena();
        let b = s.body_of(0).unwrap();
        assert!((b.size() - 1.2 / 1.8).abs() < 1e-9);
        let farm = s.crew[0].f.parts.get("farmR").unwrap();
        assert_eq!(s.parts[farm].grid.skin.as_deref(), Some(NANO));
        run(&mut s, 240);
        let f = &s.crew[0].f;
        assert!(f.up, "it fell over standing still");
        let head = s.parts[f.parts.get("head").unwrap()].p;
        assert!(head.y > 0.9 && head.y < 1.45, "head at {}", head.y);
        // strength: the sword arm is half nano-matter
        assert!(s.arm_power(0, -1.0) < 0.8);
    }

    /// A robot forearm cut off whole lies as loot; grafted onto the gap it is the oversized part: a stronger arm with
    /// more reach, slower turning. A second one will not couple anywhere oversized.
    #[test]
    fn rip_and_graft_a_robot_forearm() {
        let mut s = arena();
        run(&mut s, 30);
        let weak = s.arm_power(0, -1.0);
        let z = s.mobs.live[0];
        s.sever_mob(z, "farmL", crate::math::V3::new(1.0, 0.0, 0.0));
        assert_eq!(s.body.loot.len(), 1, "the forearm should lie as loot");
        assert!(s.body.loot[0].name().contains("medium upright robot forearm"), "{}", s.body.loot[0].name());
        // stand by it
        let p = s.parts[s.body.loot[0].pieces[0].2].p;
        let root = s.crew[0].f.root;
        s.world.bodies[root].set_translation(rapier3d::prelude::Vector::new(p.x as f32, crate::fighter::STAND as f32, p.z as f32 + 0.5), true);
        run(&mut s, 30);
        let i = s.loot_near(0).expect("near the loot");
        assert!(s.open_graft(0, i));
        let opts = s.graft_options(0);
        assert_eq!(opts.len(), 2, "{opts:?}");
        assert!(opts.iter().all(|(_, r)| r.is_ok()), "{opts:?}");
        let gap = s.body_of(0).unwrap().slot("farmR").unwrap();
        s.start_graft(0, gap).unwrap();
        assert!(s.body.loot.is_empty());
        run(&mut s, 400);
        let b = s.body_of(0).unwrap();
        assert!(b.graft.is_none(), "the graft should be done");
        assert!(b.oversized(gap));
        let Fill::Part(p) = &b.nodes[gap].fill else { panic!() };
        assert!(p.grafted && p.strength > 1.4, "{p:?}");
        assert!(s.arm_power(0, -1.0) > weak * 1.6, "{} vs {}", s.arm_power(0, -1.0), weak);
        assert!(s.turn_k(0) < 0.7);
        let sz = s.sizes(0);
        assert!(sz.arm(1) > sz.arm(0) * 1.2, "the right arm should reach further");
        assert!(sz.heavy < 0.0, "heavy on the right");
        // a second robot forearm: the frame carries one oversized part
        let z = s.mobs.live[1];
        s.sever_mob(z, "farmR", crate::math::V3::new(1.0, 0.0, 0.0));
        let i = s.body.loot.len() - 1;
        assert!(s.open_graft(0, i));
        let left = s.body_of(0).unwrap().slot("farmL").unwrap();
        let opts = s.graft_options(0);
        let l = opts.iter().find(|(n, _)| *n == left).unwrap();
        assert!(l.1.as_ref().is_err_and(|e| e.contains("oversized")), "{l:?}");
        // replacing the oversized one itself is fine
        assert!(opts.iter().find(|(n, _)| *n == gap).unwrap().1.is_ok());
    }

    /// The test rack: large and huge parts are refused on a small frame, small parts fit anywhere, chains fill the
    /// limb below, and a hit can knock an oversized part off, leaving nano-matter.
    #[test]
    fn test_rack_and_knock_off() {
        let mut s = arena();
        run(&mut s, 30);
        s.drop_test_parts(0);
        let n = s.body.loot.len();
        assert!(n >= 20, "{n}");
        let pick = |s: &Sim, class: usize, kind: &str| {
            s.body
                .loot
                .iter()
                .position(|l| l.pieces[0].3.class == class && l.pieces[0].0 == kind && l.pieces[0].3.maker == crate::body::Maker::Robot)
                .unwrap()
        };
        let i = pick(&s, 2, "farm");
        s.open_graft(0, i);
        assert!(s.graft_options(0).iter().all(|(_, r)| r.as_ref().is_err_and(|e| e.contains("two classes"))));
        // a whole medium robot leg onto the left thigh: thigh, shin (the gap) and foot
        let i = pick(&s, 1, "thigh");
        s.open_graft(0, i);
        let th = s.body_of(0).unwrap().slot("thighL").unwrap();
        let into = s.graft_options(0).into_iter().find(|(n, _)| *n == th).unwrap().1.unwrap();
        assert_eq!(into.len(), 3);
        s.start_graft(0, th).unwrap();
        run(&mut s, 400);
        let sz = s.sizes(0);
        assert!(sz.leg(0) > sz.leg(1) * 1.3, "left leg longer: {sz:?}");
        assert!(s.crew[0].f.up);
        // hits until the oversized leg comes off
        let mut off = false;
        for _ in 0..60 {
            s.log.robot_hits += 1;
            s.step_body(0.01);
            if matches!(s.body_of(0).unwrap().nodes[th].fill, Fill::Liquid) {
                off = true;
                break;
            }
        }
        assert!(off, "the oversized leg never came off");
        let thigh = s.crew[0].f.parts.get("thighL").unwrap();
        assert_eq!(s.parts[thigh].grid.skin.as_deref(), Some(NANO));
        assert!(s.body.loot.iter().any(|l| l.pieces[0].3.grafted), "it lies as loot again, still grafted");
    }

    /// The racks take turns and lie until replaced; a long forearm reaches further than a plain one of its size
    /// and draws more power; a mixed chain with a two-class jump inside it is refused everywhere.
    #[test]
    fn racks_builds_and_mixed_chains() {
        let mut s = arena();
        run(&mut s, 30);
        s.drop_test_parts(0); // sizes
        s.drop_test_parts(0); // builds: the sizes rack is gone
        assert!(s.body.loot.iter().all(|l| l.rack && l.pieces[0].3.class <= 1));
        for name in ["long", "plated", "strut", "stub"] {
            assert!(s.body.loot.iter().any(|l| l.pieces[0].3.build.name == name), "no {name} parts");
        }
        let i = s
            .body
            .loot
            .iter()
            .position(|l| l.pieces.len() == 1 && l.pieces[0].0 == "farm" && l.pieces[0].3.class == 0 && l.pieces[0].3.build.name == "long")
            .unwrap();
        let before = s.body_of(0).unwrap().effects(&s.body.tune);
        assert!(s.open_graft(0, i));
        let gap = s.body_of(0).unwrap().slot("farmR").unwrap();
        s.start_graft(0, gap).unwrap();
        run(&mut s, 400);
        let sz = s.sizes(0);
        assert!(sz.arm(1) > sz.arm(0) * 1.1, "the long forearm should reach further: {sz:?}");
        let after = s.body_of(0).unwrap().effects(&s.body.tune);
        assert!(after.draw > before.draw - s.body.tune.liquid_draw + s.body.tune.part_draw, "{before:?} {after:?}");
        let farm = s.crew[0].f.parts.get("farmR").unwrap();
        assert!((s.parts[farm].grid.form[1] - 1.3).abs() < 1e-9, "drawn long");
        assert!(s.crew[0].f.up);
        // racks lie on
        s.step_body(500.0);
        assert!(!s.body.loot.is_empty());
        s.drop_test_parts(0); // wrecks
        assert!(s.body.loot.iter().any(|l| l.name().starts_with("worn")));
        let i = s
            .body
            .loot
            .iter()
            .position(|l| l.pieces.len() == 3 && l.pieces[1].3.class == 2 && l.pieces[0].3.class == 0)
            .unwrap();
        assert!(s.body.loot[i].name().contains("(mixed)"));
        assert!(s.open_graft(0, i));
        let opts = s.graft_options(0);
        assert!(!opts.is_empty());
        assert!(opts.iter().all(|(_, r)| r.as_ref().is_err_and(|e| e.contains("two classes"))), "{opts:?}");
    }
}
