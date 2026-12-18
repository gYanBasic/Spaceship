//! Places with ground at any height (src/deep.js, src/hall.js): their walkable solids, where a fighter starts, and,
//! for the hall, the scenery as plain data for the view.
pub mod bay;
pub mod deep;
pub mod hall;

/// One walkable solid box: centre, half sizes, rotation as a quaternion [x, y, z, w], and what it is.
#[derive(Clone, Debug)]
pub struct Solid {
    pub c: [f64; 3],
    pub h: [f64; 3],
    pub q: [f64; 4],
    pub kind: &'static str,
}

/// Where a fighter starts in a place.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
}

pub use deep::turn;

#[cfg(test)]
mod tests;
