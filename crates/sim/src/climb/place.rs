//! The climbing test place (`--map climb`): one floor, and along its north side a row of things to climb, each facing
//! south (+z), where the fighter starts. West to east:
//! - ledges with lips at 1.0, 1.6, 2.2 and 2.8 m (2.8 only with a jump) and one at 3.6 m that nothing reaches;
//! - a noclimb block, 1.6 m, which looks climbable and is not;
//! - a machine housing (1.7 m, with a vent box on its top and a low pipe bundle along its side);
//! - a 6 m tower with a ladder up its south face; walking off its east side is the 6 m drop;
//! - east of the drop, single steps of 0.2, 0.3, 0.4 and 0.45 m, to measure what walking alone gets up.
//!
//! Along the south side, a 4 m deck against the wall and the ship's getting-up pieces in front of it (gear.rs), each
//! ending on the deck: a lift tube, a carrier (paternoster) shaft, and a pulse pad out in the floor aimed at it.
//!
//! Pure data, like every place: the sim makes each solid a fixed collider and the view draws the same boxes.
use crate::places::{Solid, Start};

const FLAT: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

/// Each ledge: the middle of its south face along x, and its lip.
pub const LEDGES: [(f64, f64); 5] = [(-27.0, 1.0), (-22.0, 1.6), (-17.0, 2.2), (-12.0, 2.8), (-7.0, 3.6)];
/// The noclimb block: x and height.
pub const NOCLIMB: (f64, f64) = (-2.0, 1.6);
/// The machine housing: x, height.
pub const HOUSING: (f64, f64) = (4.0, 1.7);
/// The tower: x of its middle, its height; its south face is at z = 0, its east face at x + 2.
pub const TOWER: (f64, f64) = (12.0, 6.0);
/// The ladder's back from the tower's face: room behind the rungs for the toes (the foot runs 0.12 past the ball).
pub const LADDER_OFF: f64 = 0.14;
/// The steps: x of each, its height.
pub const STEPS: [(f64, f64); 4] = [(20.0, 0.2), (23.5, 0.3), (27.0, 0.4), (30.5, 0.45)];
/// The deck: its top, and its north face (z); it runs from x = 6 to 22 back to the south wall.
pub const DECK: (f64, f64) = (4.0, 10.0);
/// The lift tube's middle (x, z): 1.6 m square, from the floor to the deck's top, against the deck.
pub const LIFT: (f64, f64) = (9.2, 9.2);
/// The carrier shaft's middle (x, z): 3 m wide (x), 1.8 m deep, up to the deck's top; cars rise in its west half.
pub const CARRIER: (f64, f64) = (14.5, 9.1);
/// The pulse pad's middle (x, z): set in the floor, facing south, at the deck.
pub const PULSE: (f64, f64) = (20.0, 4.5);

/// A box from its corners.
fn cube(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64, kind: &'static str) -> Solid {
    Solid {
        c: [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0],
        h: [(x1 - x0) / 2.0, (y1 - y0) / 2.0, (z1 - z0) / 2.0],
        q: FLAT,
        kind,
    }
}

/// Every solid of the climbing place. kind: floor | ledge | noclimb | housing | pipe | vent | tower | ladder | step |
/// deck | lift | carrier | pulse.
pub fn solids() -> Vec<Solid> {
    let mut out = vec![cube(-34.0, 34.0, -1.0, 0.0, -14.0, 14.0, "floor")];
    // a wall all round, which is not for climbing out over
    for (x0, x1, z0, z1) in [
        (-35.0, 35.0, -15.0, -14.0),
        (-35.0, 35.0, 14.0, 15.0),
        (-35.0, -34.0, -14.0, 14.0),
        (34.0, 35.0, -14.0, 14.0),
    ] {
        out.push(cube(x0, x1, -1.0, 4.5, z0, z1, "noclimb"));
    }
    for (x, h) in LEDGES {
        out.push(cube(x - 1.6, x + 1.6, 0.0, h, -3.0, 0.0, "ledge"));
    }
    let (x, h) = NOCLIMB;
    out.push(cube(x - 1.6, x + 1.6, 0.0, h, -3.0, 0.0, "noclimb"));
    let (x, h) = HOUSING;
    out.push(cube(x - 1.3, x + 1.3, 0.0, h, -1.8, 0.0, "housing"));
    out.push(cube(x + 0.3, x + 1.2, h, h + 0.4, -1.7, -1.0, "vent"));
    out.push(cube(x + 1.3, x + 1.8, 0.0, 0.45, -1.8, -0.2, "pipe"));
    let (x, h) = TOWER;
    out.push(cube(x - 2.0, x + 2.0, 0.0, h, -4.0, 0.0, "tower"));
    // stood off the face on brackets, as a fixed ladder is, so the toes go in behind the rungs
    out.push(cube(x - 0.3, x + 0.3, 0.0, h, LADDER_OFF, LADDER_OFF + 0.08, "ladder"));
    for (x, h) in STEPS {
        out.push(cube(x - 1.2, x + 1.2, 0.0, h, -2.0, 0.0, "step"));
    }
    let (top, face) = DECK;
    out.push(cube(6.0, 22.0, 0.0, top, face, 14.0, "deck"));
    let (x, z) = LIFT;
    out.push(cube(x - 0.8, x + 0.8, 0.0, top, z - 0.8, face, "lift"));
    let (x, z) = CARRIER;
    out.push(cube(x - 1.5, x + 1.5, -0.15, top, z - 0.9, face, "carrier"));
    let (x, z) = PULSE;
    out.push(cube(x - 0.8, x + 0.8, -0.2, 0.02, z - 0.8, z + 0.8, "pulse"));
    out
}

/// The fighter starts south of the row, in the middle, facing it.
pub fn start() -> Start {
    Start {
        x: 0.0,
        z: 6.0,
        yaw: std::f64::consts::PI,
    }
}
