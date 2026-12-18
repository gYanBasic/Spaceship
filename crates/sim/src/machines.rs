//! Cube shapes of each machine and prop kind (src/machines.js), coarser cubes than a robot's.
//!
//! PHASE-2 STUB, owned by the robots-and-ship agent. Drawing data only; the simulation itself never reads it.
use crate::voxels::{Grid, V};

/// edge of one machine cube in metres
pub const CUBE: f64 = 0.18;
/// the view draws grids in V units, so a machine mesh is scaled by this
pub const CUBE_SCALE: f64 = CUBE / V;

/// The cubes of one machine or prop of this kind and size [w, h, d] (m). STUB: an empty grid.
pub fn machine_grid(_kind: &str, _size: [f64; 3]) -> Grid {
    Grid::new(0, 0, 0, 0.0, 0.0, 0.0)
}
