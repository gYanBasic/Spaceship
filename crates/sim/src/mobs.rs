//! The small robots (src/zombies.js): spawning, thinking, grabs and swipes, the knockdown rule, ragdoll and getting up,
//! wounds, severed limbs, crawling, deaths, how each weapon reaches them, pose.
//!
//! PHASE-2 STUB, owned by the robots-and-ship agent. What is here: the constants, the state (Mobs, Mob, Corpse) and the
//! methods sim.rs calls, as no-ops: `make_mobs` (no robots yet), `step_mobs`, `mobs_after`, `blade_mobs`.
use rapier3d::prelude::*;

use crate::core::{MobId, Named, PartId};
use crate::gait::Gait;
use crate::math::V3;
use crate::sim::Sim;

pub const ROBOT_KG: f64 = 80.0;
pub const ROBOT_LIFE: f64 = 9.0;
/// a change of speed (m/s) in one step that takes a robot's feet away
pub const KNOCK: f64 = 2.4;
/// room a robot keeps around its middle when finding its way (HANDOFF: MOB_R)
pub const MOB_R: f64 = 0.45;

/// One small robot (JS `z`). Fields from spawnMob; the robots agent adds the rest.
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
    pub rise: f64,
    pub rag: bool,
    pub crawl: bool,
    pub eye: f64,
    pub nod: f64,
    pub tw: f64,
    pub roll: f64,
    pub pace: f64,
    pub limp: f64,
    pub stall: f64,
    pub rest: f64,
    pub hit_by: i32,
    pub grab: f64,
    pub seed: f64,
    pub jerk: f64,
    pub was: V3,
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
}

/// What is left of a robot for a while: its loose parts.
#[derive(Clone, Debug)]
pub struct Corpse {
    pub t: f64,
    pub parts: Vec<PartId>,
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
    /// robots made so far (JS module-level `made`; per game here, so two games in one process match)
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

impl Sim {
    /// The robots at the start of a game. STUB: none.
    pub fn make_mobs(&mut self) {
        self.mobs = Mobs {
            wait: 1.5,
            made: self.mobs.made,
            ..Mobs::default()
        };
    }
    /// Robots think and move, before the physics. STUB: no-op.
    pub fn step_mobs(&mut self) {}
    /// The knockdown rule and poses, after the physics. STUB: no-op.
    pub fn mobs_after(&mut self) {}
    /// How the bound fighter's blade reaches the robots: swept from a0 to a1 this step. STUB: no-op.
    pub fn blade_mobs(&mut self, _a0: [V3; 2], _a1: [V3; 2], _live: bool) {}
}
