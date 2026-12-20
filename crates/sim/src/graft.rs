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

/// The test racks, in the order N drops them.
pub const RACKS: [&str; 3] = ["sizes", "builds", "wrecks"];

/// One loose chain on a test rack: each segment's slot, class, maker and build, top first.
struct Spec {
    segs: Vec<(&'static str, usize, Maker, Build)>,
    worn: bool,
}

fn side_i(side: f64) -> usize {
    if side > 0.0 { 0 } else { 1 }
}

/// The envoy's own model of a slot (what nano-matter takes the shape of).
fn own_grid(slot: &str) -> Grid {
    fighter_grids()
        .parts()
        .into_iter()
        .find(|(k, _)| *k == slot)
        .map(|(_, g)| g.clone())
        .expect("a fighter slot")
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
        let two = |l: &str, r: &str| [b.slot_len(l), b.slot_len(r)];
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
        };
        let uneven = (s.leg(0) - s.leg(1)).abs() > 0.02;
        Sizes {
            limp: if lop || uneven { t.limp } else { 0.0 },
            heavy: if uneven && s.heavy == 0.0 {
                if s.leg(0) > s.leg(1) { 0.5 } else { -0.5 }
            } else {
                s.heavy
            },
            ..s
        }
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
    /// How fast the body can turn: slower with each oversized part.
    pub fn turn_k(&self, w: usize) -> f64 {
        let Some(b) = self.body.get(w) else { return 1.0 };
        b.turn(&self.body.tune)
    }
    /// How fast it walks and runs: a nano-matter leg drags.
    pub fn legs_k(&self, w: usize) -> f64 {
        let Some(b) = self.body.get(w) else { return 1.0 };
        let liquid = b
            .nodes
            .iter()
            .any(|n| n.job == Job::Leg && matches!(n.fill, Fill::Liquid));
        if liquid { self.body.tune.liquid_leg_speed } else { 1.0 }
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
        let b = Body::biped(&self.body.tune);
        self.body.of[w] = Some(b);
        self.apply_body(w);
    }
    /// The fighter's parts, gait and capsule made to match the tree.
    fn apply_body(&mut self, w: usize) {
        let Some(b) = self.body.get(w).cloned() else { return };
        for (i, n) in b.nodes.iter().enumerate() {
            let Some(id) = self.crew[w].f.parts.get(n.slot) else { continue };
            let k = b.scale(i);
            match &n.fill {
                Fill::Liquid => self.set_grid(id, Self::nano(n.slot, k)),
                Fill::Part(p) => {
                    let mut g = self.parts[id].grid.clone();
                    g.k = k;
                    g.form = p.build.form(n.kind);
                    self.set_grid(id, g);
                }
            }
        }
        let s = b.size();
        self.crew[w].f.gait.k = s;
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
    /// A slot's shape in nano-matter.
    fn nano(slot: &str, k: f64) -> Grid {
        let mut g = own_grid(slot);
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
    /// A robot's limb came off whole (from sever_mob): if anyone grafts, it lies as loot instead of a corpse.
    pub fn loot_from_robot(&mut self, names: &[String], ids: &[PartId]) {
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
                (k, side, id, Piece::robot(&t, crate::body::MADE))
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
        let even = |slots: &[&'static str], class: usize, m: Maker, bd: Build| -> Spec {
            Spec {
                segs: slots.iter().map(|&s| (s, class, m, bd)).collect(),
                worn: false,
            }
        };
        let mut specs: Vec<Spec> = Vec::new();
        match which {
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
                    Spec { segs: vec![seg("uarmL", 1, r, b("long")), seg("farmL", 1, r, b("plated"))], worn: false },
                    Spec { segs: vec![seg("uarmL", 0, r, b("strut")), seg("farmL", 1, r, plain)], worn: false },
                    Spec { segs: vec![seg("uarmL", 0, r, plain), seg("farmL", 2, r, plain)], worn: false },
                    Spec { segs: vec![seg("thighL", 0, r, b("stub")), seg("shinL", 1, r, b("long")), seg("footL", 0, r, b("plated"))], worn: false },
                    Spec { segs: vec![seg("thighL", 1, r, plain), seg("shinL", 0, r, b("strut")), seg("footL", 1, e, plain)], worn: false },
                    Spec { segs: vec![seg("thighL", 0, r, plain), seg("shinL", 2, r, plain), seg("footL", 1, r, plain)], worn: false },
                    Spec { segs: vec![seg("shinR", 1, e, b("long")), seg("footR", 0, r, b("stub"))], worn: false },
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
        let pos = self.crew[w].f.pos;
        let robot = robot_grids(self.random());
        let mine = fighter_grids();
        let n = specs.len();
        for (k, sp) in specs.into_iter().enumerate() {
            let a = k as f64 * 0.47;
            let rr = 2.4 + 0.11 * k as f64;
            let at = pos + V3::new(a.cos() * rr, 0.5, a.sin() * rr);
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
                let mut g = src
                    .parts()
                    .into_iter()
                    .find(|(k, _)| *k == slot)
                    .map(|(_, g)| g.clone())
                    .expect("slot");
                let (kind, side) = kind_of(slot);
                g.k = scale_of(class);
                g.form = bd.form(kind);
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
                            .local_anchor2(Vector::ZERO),
                    );
                }
                prev = Some((id, p));
                // the next segment hangs from this one's far end
                p = p + V3::new(0.0, bottom, 0.0).apply_quaternion(lie);
                let mut piece = match maker {
                    Maker::Robot => Piece::robot(&t, class),
                    Maker::Envoy => Piece::own(&t, class),
                }
                .built(bd);
                piece.strength *= quirk;
                piece.hp_max *= 2.0 - quirk;
                piece.hp = piece.hp_max * if sp.worn { t.worn } else { 1.0 };
                pieces.push((kind, side, id, piece));
            }
            self.add_loot(pieces, true);
        }
        self.say(w, format!("Test rack \"{which}\": {n} parts around you (N for the next rack)"));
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
        // what is there now comes off first
        for &node in into.iter().rev() {
            if matches!(self.body.get(w).unwrap().nodes[node].fill, Fill::Part(_)) {
                self.pop_node(w, node, false);
            }
        }
        let loot = self.body.loot[li].clone();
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
            g.k = scale_of(piece.class);
            g.form = piece.build.form(loot.pieces[j].0);
            if let Some(id) = self.crew[w].f.parts.get(slot) {
                self.set_grid(id, g);
            }
            self.body.get_mut(w).unwrap().nodes[node].fill = Fill::Part(piece.clone());
            filled.push((node, piece));
        }
        self.drop_loot(li);
        self.emit("melt", ev!["pts" => vec![at_p, at_p, at_p], "v" => V3::new(0.0, 2.0, 0.0), "dir" => crate::math::UP, "s" => 6.0]);
        let name = loot.name();
        let b = self.body.get_mut(w).unwrap();
        b.choosing = None;
        b.graft = Some(Grafting {
            into: filled,
            t: 0.0,
            dur: t.graft_time,
        });
        self.say(w, format!("Grafting the {name}"));
        Ok(())
    }
    /// 0..1 through a graft under way, and the nodes being filled.
    pub fn graft_progress(&self, w: usize) -> Option<(f64, Vec<usize>)> {
        let g = self.body.get(w)?.graft.as_ref()?;
        Some(((g.t / g.dur).min(1.0), g.into.iter().map(|(n, _)| *n).collect()))
    }
    /// A part comes off the body whole, with any real parts beyond it, and lies as loot; nano-matter fills the gap.
    pub fn pop_node(&mut self, w: usize, i: usize, thrown: bool) {
        let Some(b) = self.body.get(w).cloned() else { return };
        let mut chain = vec![i];
        let mut at = i;
        loop {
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
            let Some(id) = self.crew[w].f.parts.get(n.slot) else { continue };
            let (g, p, q) = {
                let part = &self.parts[id];
                (part.grid.clone(), part.p, part.q)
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
                        .local_anchor2(Vector::ZERO),
                );
            }
            prev = Some(lid);
            pieces.push((n.kind, n.side, lid, piece.clone()));
            let k = b.size();
            self.set_grid(id, Self::nano(n.slot, k));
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
        let b = self.body.get_mut(w).unwrap();
        // the power store
        let draw = b.draw(&t);
        let blows = stamp.wrapping_sub(b.seen_stamp).min(4);
        b.seen_stamp = stamp;
        b.power = (b.power + (t.power_regen - draw) * dt - blows as f64 * t.swing_cost).clamp(0.0, 1.0);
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
                .filter(|&i| b.nodes[i].job != Job::Core && matches!(b.nodes[i].fill, Fill::Part(_)))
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
                self.pop_node(w, hit, true);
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
        assert!(s.body.loot[0].name().contains("medium robot forearm"), "{}", s.body.loot[0].name());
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
