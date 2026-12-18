//! The step length, collision groups and the Part, one rigid piece made of cubes (src/core.js).
//!
//! In JS parts were objects that referred to each other (`p.next`, `p.limb`, `p.z`) and lived in `sim.parts`, a Set.
//! Here every part ever made in a game lives in one slab, `Parts`, and is named by its `PartId` (its index there).
//! "In sim.parts" is a separate, insertion-ordered set inside the same store, so a part that leaves the fight keeps its
//! id and its data: anything still holding the id (a robot's corpse, a fighter's mark) can read it, exactly as a JS
//! reference to a removed part could. `Sim::reset` empties the slab.
use std::ops::{Index, IndexMut};

use rapier3d::prelude::{
    ColliderHandle, Group, ImpulseJointHandle, InteractionGroups, InteractionTestMode, RigidBodyHandle,
};

use crate::math::{Q4, V3};
use crate::voxels::{Bounds, Grid};

pub const DT: f64 = 1.0 / 120.0;

/// Collision groups (bits). Rapier pairs two colliders when each one's membership meets the other's filter.
#[allow(non_snake_case)]
pub mod GROUP {
    pub const GROUND: u32 = 1;
    pub const FIGHTER: u32 = 2;
    pub const LIMB: u32 = 4;
    pub const MONSTER: u32 = 8;
    pub const DEBRIS: u32 = 16;
    pub const RAG: u32 = 32;
    pub const MOB: u32 = 64;
}

/// `groups(me, hits)` of the JS: what a collider is, and what it may touch. (JS packed them as `me << 16 | hits`.)
pub fn groups(me: u32, hits: u32) -> InteractionGroups {
    InteractionGroups::new(
        Group::from_bits_retain(me),
        Group::from_bits_retain(hits),
        InteractionTestMode::And,
    )
}

/// A part's place in the store (`Parts`). Stable for the whole game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct PartId(pub u32);

/// A robot's place in `mobs::Mobs::all`. Stable for the whole game, also after the robot is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct MobId(pub u32);

/// A monster limb: its index in `monster::Monster::limbs` (the current monster's; a new monster brings new limbs).
pub type LimbId = usize;

/// Whose a part is: the fighter, the monster, a robot (zombies.js) or loose debris.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    F,
    M,
    Z,
    D,
}

/// One rigid piece made of cubes. The JS added most fields along the way; here every field is declared, with the
/// JS "not set" as None, false or 0.
#[derive(Clone, Debug)]
pub struct Part {
    pub id: u32,
    pub grid: Grid,
    pub owner: Owner,
    pub role: String,
    pub on: bool,
    pub p: V3,
    pub q: Q4,
    /// where it was at the start of this step (save)
    pub pp: V3,
    pub pq: Q4,
    pub rb: Option<RigidBodyHandle>,
    pub col: Option<ColliderHandle>,
    /// bumped whenever the cubes change, so a shared game resends them and the view redraws
    pub version: u32,
    /// cubes at birth
    pub start: usize,
    pub b: Bounds,
    pub rad: f64,
    // ---- set when it gets a body (Sim::body_for, Sim::fit_collider)
    pub me: u32,
    pub hits: u32,
    pub mass: f64,
    pub inertia: f64,
    /// how hard it is to turn, per axis
    pub about: [f64; 3],
    /// density fixed at birth (robots), instead of Sim::density
    pub dens: Option<f64>,
    // ---- monster limbs (monster.js), and debris that came off one
    pub limb: Option<LimbId>,
    pub limbish: bool,
    pub attached: bool,
    pub next: Option<PartId>,
    pub prev: Option<PartId>,
    pub joint: Option<ImpulseJointHandle>,
    /// natural turn relative to the segment before
    pub rest: Q4,
    pub len: f64,
    /// cubes per z layer at birth
    pub full: Vec<usize>,
    // ---- robots (zombies.js)
    pub z: Option<MobId>,
    pub gone: bool,
    // ---- fighters: whose part (crew index)
    pub fi: Option<usize>,
    /// cut wires keep firing for a moment
    pub twitch: f64,
    /// speed before the physics step (attached limbs)
    pub was: Option<V3>,
}

impl Part {
    pub fn new(id: u32, grid: Grid, owner: Owner, role: &str) -> Part {
        let start = grid.count;
        let mut p = Part {
            id,
            b: Bounds {
                half: [0.0; 3],
                mid: [0.0; 3],
            },
            grid,
            owner,
            role: role.to_string(),
            on: true,
            p: V3::ZERO,
            q: Q4::IDENTITY,
            pp: V3::ZERO,
            pq: Q4::IDENTITY,
            rb: None,
            col: None,
            version: 0,
            start,
            rad: 0.0,
            me: 0,
            hits: 0,
            mass: 0.0,
            inertia: 0.0,
            about: [0.0; 3],
            dens: None,
            limb: None,
            limbish: false,
            attached: false,
            next: None,
            prev: None,
            joint: None,
            rest: Q4::IDENTITY,
            len: 0.0,
            full: Vec::new(),
            z: None,
            gone: false,
            fi: None,
            twitch: 0.0,
            was: None,
        };
        p.refresh();
        p
    }
    pub fn refresh(&mut self) {
        let b = self.grid.bounds();
        self.b = b;
        let h = |a: [f64; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        self.rad = h(b.half) + h(b.mid);
        self.version += 1;
    }
    pub fn place(&mut self, p: V3, q: Q4) {
        self.p = p;
        self.q = q;
    }
    pub fn save(&mut self) {
        self.pp = self.p;
        self.pq = self.q;
    }
    /// A local point in the world (JS `part.world(v)`, which changed v in place; this returns it).
    pub fn world(&self, v: V3) -> V3 {
        v.apply_quaternion(self.q) + self.p
    }
    /// The middle of its cubes in the world.
    pub fn mid(&self) -> V3 {
        self.world(V3::from_array(self.b.mid))
    }
}

/// Every part of the game, and which of them are in the fight (`sim.parts` of the JS: a Set kept in insertion order).
#[derive(Clone, Debug, Default)]
pub struct Parts {
    all: Vec<Part>,
    order: Vec<PartId>,
    live: Vec<bool>,
}

impl Parts {
    /// A new part in the store, not yet in the fight (JS `new Part(grid, owner, role)`). Ids count from 1, as in JS.
    pub fn make(&mut self, grid: Grid, owner: Owner, role: &str) -> PartId {
        let id = PartId(self.all.len() as u32);
        self.all.push(Part::new(id.0 + 1, grid, owner, role));
        self.live.push(false);
        id
    }
    /// JS `sim.parts.add(p)`: no change if it is in already.
    pub fn add(&mut self, id: PartId) {
        if !self.live[id.0 as usize] {
            self.live[id.0 as usize] = true;
            self.order.push(id);
        }
    }
    /// JS `sim.parts.delete(p)`.
    pub fn delete(&mut self, id: PartId) -> bool {
        if !self.live[id.0 as usize] {
            return false;
        }
        self.live[id.0 as usize] = false;
        self.order.retain(|&x| x != id);
        true
    }
    /// JS `sim.parts.has(p)`.
    pub fn has(&self, id: PartId) -> bool {
        self.live.get(id.0 as usize).copied().unwrap_or(false)
    }
    /// JS `sim.parts.size`.
    pub fn len(&self) -> usize {
        self.order.len()
    }
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    /// The parts in the fight, in the order they joined: a copy, so the store may change while you walk it
    /// (JS `[...sim.parts]`). A part deleted meanwhile is still listed: check `has` where that matters.
    pub fn ids(&self) -> Vec<PartId> {
        self.order.clone()
    }
    /// The parts in the fight, in order, borrowed.
    pub fn iter(&self) -> impl Iterator<Item = (PartId, &Part)> + '_ {
        self.order.iter().map(|&id| (id, &self.all[id.0 as usize]))
    }
    /// Every part ever made in this game, in the fight or not.
    pub fn every(&self) -> &[Part] {
        &self.all
    }
    pub fn get(&self, id: PartId) -> &Part {
        &self.all[id.0 as usize]
    }
    pub fn get_mut(&mut self, id: PartId) -> &mut Part {
        &mut self.all[id.0 as usize]
    }
    /// Two different parts at once, both changeable.
    pub fn pair_mut(&mut self, a: PartId, b: PartId) -> (&mut Part, &mut Part) {
        let (a, b) = (a.0 as usize, b.0 as usize);
        assert_ne!(a, b);
        if a < b {
            let (l, r) = self.all.split_at_mut(b);
            (&mut l[a], &mut r[0])
        } else {
            let (l, r) = self.all.split_at_mut(a);
            (&mut r[0], &mut l[b])
        }
    }
}

impl Index<PartId> for Parts {
    type Output = Part;
    fn index(&self, id: PartId) -> &Part {
        self.get(id)
    }
}
impl IndexMut<PartId> for Parts {
    fn index_mut(&mut self, id: PartId) -> &mut Part {
        self.get_mut(id)
    }
}

/// Parts by name, in the order they were made (JS objects like `F.parts` / `z.parts`, whose key order mattered).
#[derive(Clone, Debug, Default)]
pub struct Named(pub Vec<(String, PartId)>);

impl Named {
    pub fn get(&self, name: &str) -> Option<PartId> {
        self.0.iter().find(|(n, _)| n == name).map(|&(_, id)| id)
    }
    pub fn insert(&mut self, name: &str, id: PartId) {
        if let Some(e) = self.0.iter_mut().find(|(n, _)| n == name) {
            e.1 = id;
        } else {
            self.0.push((name.to_string(), id));
        }
    }
    pub fn remove(&mut self, name: &str) -> Option<PartId> {
        let i = self.0.iter().position(|(n, _)| n == name)?;
        Some(self.0.remove(i).1)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&str, PartId)> + '_ {
        self.0.iter().map(|(n, id)| (n.as_str(), *id))
    }
    pub fn ids(&self) -> Vec<PartId> {
        self.0.iter().map(|&(_, id)| id).collect()
    }
}
