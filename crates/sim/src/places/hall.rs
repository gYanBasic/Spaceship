//! The great hall: the launch bay of the embassy's entry vehicle (places/bay, seed 2, the approved grey-box layout D2).
//! The fighter starts on the control balcony high on the far end wall, takes the robots' catwalk down to their
//! settlement, the freight ramps down the terraces of the cliff city, the robots' bridge across the void, and goes in
//! through the opening they cut into the vehicle's habitat. Everything is derived from the bay's part graph: the
//! solids here, the scenery in the renderer (crates/game/src/hall).
//!
//! The types below (kinds and shapes of stretched pieces) are what the deep room's renderer draws with.

use super::bay::{self, Bay};
use super::{Solid, Start};
use crate::math::V3;

/// The great hall's bay, built once (seed 2).
pub fn bay() -> &'static Bay {
    bay::hall()
}

/// Every walkable solid: { c, h, q, kind }, as the deep room gives them, in the world (the balcony's floor at y = 0).
pub fn solids() -> Vec<Solid> {
    bay::route::solids(bay())
}

/// Where a fighter starts: on the control balcony, facing down the nave towards the vehicle.
pub fn start() -> Start {
    let b = bay();
    let p = b.world(bay::route::start_point(b));
    let to = b.world(b.frame().shield()) - p;
    Start { x: p.x, z: p.z, yaw: to.x.atan2(to.z) }
}

/// The way a fighter walks through the hall, in the world: balcony, catwalk, terraces, bridge, into the vehicle.
pub fn route() -> Vec<V3> {
    let b = bay();
    bay::route::route(b).into_iter().map(|p| b.world(p)).collect()
}

/// What a piece of scenery is, and so how it takes light.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// pale structure
    Struct,
    /// its darker parts
    Shade,
    /// near-black masses
    Dark,
    /// their lighter decks
    Hull,
    /// platform tops, khaki
    Deck,
    /// walkways
    Walk,
    /// polished metal
    Blade,
    Glass,
    /// lights
    Glow,
    /// AHIMSA's side lights
    Green,
}

impl Kind {
    pub const ALL: [Kind; 10] = [
        Kind::Struct,
        Kind::Shade,
        Kind::Dark,
        Kind::Hull,
        Kind::Deck,
        Kind::Walk,
        Kind::Blade,
        Kind::Glass,
        Kind::Glow,
        Kind::Green,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Kind::Struct => "struct",
            Kind::Shade => "shade",
            Kind::Dark => "dark",
            Kind::Hull => "hull",
            Kind::Deck => "deck",
            Kind::Walk => "walk",
            Kind::Blade => "blade",
            Kind::Glass => "glass",
            Kind::Glow => "glow",
            Kind::Green => "green",
        }
    }
    /// lights: drawn in their own colour, brighter than white
    pub fn lit(self) -> bool {
        matches!(self, Kind::Glow | Kind::Green)
    }
}

/// The stretched shapes, each one unit across.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Shape {
    Box,
    /// a round column, its axis up
    Cyl,
    /// a round point, up
    Cone,
    /// a hull seen from above: two curves meeting in a point at each end of local x, flat top and bottom
    Lens,
    /// a hull with one point, at +x, and a round stern
    Drop,
    /// a lens that narrows downwards
    Keel,
    /// a block narrowing to an edge at +x
    Prow,
    /// a thin upright blade: a lens in local x (length) and y (height), pointed at both ends, thin in z
    Fin,
    /// a thin plate whose top edges are bevelled (by a couple of centimetres, whatever its size), for floor plates
    Tile,
}

impl Shape {
    pub const ALL: [Shape; 9] = [
        Shape::Box,
        Shape::Cyl,
        Shape::Cone,
        Shape::Lens,
        Shape::Drop,
        Shape::Keel,
        Shape::Prow,
        Shape::Fin,
        Shape::Tile,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Shape::Box => "box",
            Shape::Cyl => "cyl",
            Shape::Cone => "cone",
            Shape::Lens => "lens",
            Shape::Drop => "drop",
            Shape::Keel => "keel",
            Shape::Prow => "prow",
            Shape::Fin => "fin",
            Shape::Tile => "tile",
        }
    }
}

/// One shape stretched and turned: centre, half sizes, rotation [x, y, z, w], kind, tone (a shade multiplier), shape.
#[derive(Clone, Debug)]
pub struct Piece {
    pub c: [f64; 3],
    pub h: [f64; 3],
    pub q: [f64; 4],
    pub kind: Kind,
    pub tone: f64,
    pub shape: Shape,
}

/// A cross-section turned round an upright axis: points [radius, height], placed at c, turned by q, scaled by s.
/// arc: [start, length] as three.js's LatheGeometry takes them (lathe angle = PI/2 - the polar angle used here), or
/// None for all the way round.
#[derive(Clone, Debug)]
pub struct Lathe {
    pub pts: Vec<[f64; 2]>,
    pub kind: Kind,
    pub c: [f64; 3],
    pub q: [f64; 4],
    pub s: [f64; 3],
    pub arc: Option<[f64; 2]>,
    /// a shade multiplier, as a piece's
    pub tone: f64,
}

