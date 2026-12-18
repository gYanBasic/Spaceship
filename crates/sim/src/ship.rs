//! The ship's systems inside the fight (src/ship.js; only when cfg.map is not 'arena'): the graph in systems.rs stepped
//! with the physics, weapon hits on machines and on locked doors, doors that open when what holds them shut stops
//! working, and the fabricator's robots walking out into the bay.
//!
//! PHASE-2 STUB, owned by the robots-and-ship agent. What is here: the constants, the state (Ship, Target, Dose) and
//! the methods sim.rs calls as no-ops: `make_ship` (no systems graph yet, so gravity follows cfg.gravity),
//! `step_ship`, `strike_machines`.
use std::collections::BTreeMap;

use crate::map::{Box3, BoxOf};
use crate::sim::Sim;

/// a beam's dose is summed over this long into one hit, so armour judges it as one blow
pub const BEAM_SUM: f64 = 0.25;
/// seconds between hauler runs from the scrap pile to the fabricator
pub const HAUL: f64 = 4.0;
/// scrap a hauler run carries
pub const LOAD: f64 = 5.0;
/// scrap a fallen robot gives back to the pile
pub const WRECK: f64 = 4.0;
/// a lock that came back past this much of its job shuts its door again (opens below 0.5)
pub const SHUT_ABOVE: f64 = 0.8;
/// how far outside a box a weapon still counts as touching it
pub const REACH: f64 = 0.12;

/// What a weapon can hit: a machine or a locked door, by its systems id.
#[derive(Clone, Debug)]
pub struct Target {
    pub id: String,
    pub bx: Box3,
    /// index in ShipMap::doors, for a door
    pub door: Option<usize>,
}

/// A beam's dose on one target, summed over BEAM_SUM.
#[derive(Clone, Debug, Default)]
pub struct Dose {
    pub amount: f64,
    pub t: f64,
}

/// What ship.js kept on the sim.
#[derive(Clone, Debug, Default)]
pub struct Ship {
    pub targets: Vec<Target>,
    /// a solid box -> the systems id it belongs to (JS a Map keyed by box objects)
    pub box_owner: Vec<(BoxOf, String)>,
    pub dose: BTreeMap<String, Dose>,
    pub haul_t: f64,
    /// robots fallen since the haulers last ran
    pub wrecks: u32,
    /// robots finished at the fabricator and not yet walked out
    pub built: u32,
    pub built_wait: f64,
}

impl Sim {
    /// The systems graph and what weapons can hit. STUB: no graph (Sim::systems stays None).
    pub fn make_ship(&mut self) {
        self.ship = Ship {
            haul_t: HAUL,
            ..Ship::default()
        };
    }
    /// The graph stepped with the physics, and what follows from it. STUB: no-op.
    pub fn step_ship(&mut self) {}
    /// The bound fighter's sword or mallet against machines and locked doors, one hit per strike. STUB: no-op.
    pub fn strike_machines(&mut self) {}
}
