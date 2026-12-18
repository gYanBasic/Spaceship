//! The ship's systems as one graph (src/systems.js): machines (nodes) joined by lines (links) that carry power,
//! coolant, scrap or gravity. Pure logic: no drawing, no physics, no randomness. Data in data/systems.json.
//!
//! PHASE-2 STUB, owned by the robots-and-ship agent. sim.rs uses only `node(id)` (`strength`, `level`) and
//! `set(id, key, value)`; keep those when porting.

/// What sim.rs reads of one node.
#[derive(Clone, Debug, Default)]
pub struct Node {
    pub id: String,
    /// how much of its job it does, 0 to 1 (the engine throttle: the gravity in force, as a multiple of normal)
    pub strength: f64,
    /// what it is set to (the engine throttle: the gravity asked for)
    pub level: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Systems {
    pub time: f64,
}

impl Systems {
    pub fn new() -> Systems {
        Systems::default()
    }
    /// One node's state. STUB: None.
    pub fn node(&self, _id: &str) -> Option<Node> {
        None
    }
    /// Sets a node's setting (`level`, `on`...). STUB: no-op.
    pub fn set(&mut self, _id: &str, _key: &str, _value: f64) {}
}
