//! A shared game (src/net.js): encode_state (host: state to bytes, only what each player lacks, kept in a Seen),
//! read_intent, and Mirror (page: a stand-in for the simulation that the view draws).
//!
//! PHASE-2 STUB, owned by the net agent. Nothing in sim.rs calls into it; it reads `Sim` from outside.

/// What one player has already been sent. STUB: empty.
#[derive(Clone, Debug, Default)]
pub struct Seen {}
