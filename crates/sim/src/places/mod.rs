//! Places with ground at any height (src/deep.js, src/hall.js): their walkable solids, where a fighter starts, and,
//! for the hall, the scenery as plain data for the view.
pub mod bay;
pub mod deep;
pub mod hall;

/// One walkable solid box: centre, half sizes, rotation as a quaternion [x, y, z, w], and what it is.
///
/// Two kinds mean something to climbing (crate::climb): `"ladder"` is a ladder, a thin box against a wall or a
/// platform edge from the lower floor up to the upper lip (turned about y only; climbed from whichever side the
/// fighter is on); `"noclimb"` is never climbed. Any other solid with a flat top at least 0.6 m deep is a ledge,
/// pulled up onto when its lip is within reach (2.2 m above the feet). The ship's getting-up pieces are kinds too:
/// `"grip"` (climbed as a ladder), `"pulse"` (a pad), `"lift"` and `"carrier"` (open air, no collider); what each reads
/// from its box is in crate::climb::gear.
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
