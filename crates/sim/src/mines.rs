//! Sticky mines (src/mines.js): lob, flight and sticking, detonate, and the shockwave: one push rule for the giant,
//! robots, loose pieces, other mines and the fighter.
//!
//! PHASE-2 STUB, owned by the fighter agent. What is here: MINE, the state (Mines, Mine, Wave) and `step_mines` as a
//! no-op.
use crate::core::PartId;
use crate::math::V3;
use crate::sim::Sim;

/// fuse: seconds from sticking to going off. r: how far the shockwave carries (m). wave: how fast its front runs out
/// (m/s). most: mines in the field at once; one more sets off the oldest. kick: change of speed (m/s) for a
/// fighter-sized body right at the blast; it falls away to nothing at r. giant: the giant's push right at the blast
/// (N s), before facing.
#[allow(non_snake_case)]
pub mod MINE {
    pub const FUSE: f64 = 1.4;
    pub const R: f64 = 3.4;
    pub const WAVE: f64 = 26.0;
    pub const MOST: usize = 6;
    pub const KICK: f64 = 9.0;
    pub const GIANT: f64 = 4200.0;
}

#[derive(Clone, Debug)]
pub struct Mine {
    pub id: u32,
    pub by: usize,
    pub p: V3,
    pub pp: V3,
    pub v: V3,
    pub t: f64,
    pub fuse: f64,
    /// the part it stuck to, and where on it (local)
    pub part: Option<PartId>,
    pub l: Option<V3>,
    /// the face it stuck to
    pub n: Option<V3>,
    pub ground: bool,
    pub gone: bool,
}

#[derive(Clone, Debug)]
pub struct Wave {
    pub at: V3,
    pub by: usize,
    pub t: f64,
    pub r: f64,
    /// what the front has already pushed (JS a Set of objects); the fighter agent picks the key type
    pub done: Vec<u64>,
    pub on: Option<PartId>,
    pub n: V3,
    pub over: bool,
}

/// What mines.js kept on the sim.
#[derive(Clone, Debug, Default)]
pub struct Mines {
    pub list: Vec<Mine>,
    pub waves: Vec<Wave>,
    /// mines thrown so far, for their ids (JS mineN)
    pub mine_n: u32,
}

impl Sim {
    /// Mines in flight, stuck, and their shockwaves. STUB: no-op.
    pub fn step_mines(&mut self) {}
}
