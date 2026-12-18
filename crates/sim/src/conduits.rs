//! The conduits as plain data (src/conduits.js): every systems link laid once per map as a real path: cables in trays,
//! coolant pipes, the scrap belt.
//!
//! PHASE-2 STUB, owned by the robots-and-ship agent. Drawing data only; the simulation itself never reads it.
use crate::map::ShipMap;
use crate::math::V3;

/// One laid conduit, tied to its link.
#[derive(Clone, Debug, Default)]
pub struct Conduit {
    pub key: String,
    /// its middle line, which the overlay follows
    pub pts: Vec<V3>,
}

/// Every link laid as a conduit for this map. STUB: none.
pub fn conduits_for(_map: &ShipMap) -> Vec<Conduit> {
    Vec::new()
}
