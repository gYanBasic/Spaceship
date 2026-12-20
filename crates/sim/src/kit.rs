//! The cubes of every kind of body part, by maker (crate::body names the kinds). The biped's parts are the fighter's
//! and the robots' own models; the parts the other bot types add (a spider hub and its legs, a track base and its
//! treads) are built here, in the envoy's bone-and-ink colours or a robot's paint.
//!
//! Each grid sits with its coupling at the origin, as the fighter's parts do: a limb segment hangs down -y from the
//! joint it couples at, a tread lies along +z with its bottom at the origin. The added kinds carry a `kit:` skin, so
//! the game draws their own cubes (it has no finer drawn body for them).
use crate::body::Maker;
use crate::voxels::{FighterGrids, Grid, MAT as M, make, mirror};

/// The colours of one maker and type of bot: main plate, a darker band, the frame and joints, a light.
struct Paint {
    a: u8,
    b: u8,
    ink: u8,
    lamp: u8,
}

/// Each type of bot wears its own colours, so its gear reads as its own: the upright the envoy's bone and a robot's
/// rust, the tracked steel and caution yellow, the spider panel grey and brass.
fn paint(m: Maker, bot: &str) -> Paint {
    let (a, b) = match (m, bot) {
        (Maker::Envoy, "tracked") => (M::STEEL, M::STEEL_D),
        (Maker::Robot, "tracked") => (M::CAUTION, M::RUST_D),
        (Maker::Envoy, "spider") => (M::PANEL, M::STEEL_D),
        (Maker::Robot, "spider") => (M::BRASS, M::RUST_D),
        (Maker::Envoy, _) => (M::BONE, M::BONE_D),
        (Maker::Robot, _) => (M::RUST, M::RUST_D),
    };
    match m {
        Maker::Envoy => Paint { a, b, ink: M::INK, lamp: M::JOINT },
        Maker::Robot => Paint { a, b, ink: M::GRIME, lamp: M::WIRE },
    }
}

/// A part of this kind, side (+1 left, -1 right, 0 middle) and maker, made for this type of bot ("" or "upright" the
/// plain look). `biped` gives the maker's model of the fighter's thirteen parts (fighter_grids for the envoy,
/// robot_grids for a robot); another type's torso and arms are those, in its own colours.
pub fn grid(kind: &str, side: f64, maker: Maker, biped: &FighterGrids, bot: &str) -> Grid {
    let limb = ["uarm", "farm", "thigh", "shin", "foot"].contains(&kind);
    let lr = if side < 0.0 {
        "R"
    } else if side > 0.0 || limb {
        "L"
    } else {
        ""
    };
    let p = paint(maker, bot);
    // a middle part (torso, hips, head) is the same whichever side it is asked for
    if let Some(g) = biped.get(&format!("{kind}{lr}")).or_else(|| biped.get(kind)) {
        let mut g = g.clone();
        if !bot.is_empty() && bot != "upright" && kind != "head" {
            // repainted, and drawn from its own cubes (the game's finer bodies are the upright's)
            let from = [M::BONE, M::RUST, M::BONE_D, M::RUST_D];
            let to = [p.a, p.a, p.b, p.b];
            for m in g.mat.iter_mut() {
                if let Some(i) = from.iter().position(|f| f == m) {
                    *m = to[i];
                }
            }
            g.skin = Some(format!("kit:{bot}:{kind}"));
        }
        return g;
    }
    let mut g = match kind {
        "hub" => hub(&p),
        "sleg" => sleg(&p),
        "stip" => stip(&p),
        "tracks" => tracks(&p),
        "tread" => tread(&p),
        "plant" => plant(&p),
        "cell" => cell(&p),
        _ => panic!("kit: no part of kind {kind}"),
    };
    if side < 0.0 {
        g = mirror(&g);
    }
    g.skin = Some(format!("kit:{kind}"));
    g
}

/// A spider hub: a low disc hung under the coupling, six sockets round its rim.
fn hub(p: &Paint) -> Grid {
    make(
        9,
        4,
        9,
        4.5,
        3.0,
        4.5,
        |x, y, z| {
            let (dx, dz) = ((x - 4) as f64, (z - 4) as f64);
            let r = (dx * dx + dz * dz).sqrt();
            let rim = [2.6, 4.4, 4.4, 3.2][y as usize];
            if r > rim {
                return 0;
            }
            if y == 3 {
                return p.ink;
            }
            if y == 1 && r > 3.4 {
                // a socket every sixty degrees, plate between
                let a = dz.atan2(dx).to_degrees().rem_euclid(60.0);
                return if !(15.0..=45.0).contains(&a) { p.lamp } else { p.b };
            }
            if y == 0 { p.b } else { p.a }
        },
        false,
    )
}

/// A spider's upper leg: a ball joint, a long strut with a band, the knee at the far end.
fn sleg(p: &Paint) -> Grid {
    make(
        3,
        9,
        3,
        1.5,
        8.5,
        1.5,
        |x, y, z| {
            let (c, d) = ((x - 1).abs(), (z - 1).abs());
            if y == 8 || y == 0 {
                return if c + d <= 1 { p.ink } else { 0 };
            }
            if y >= 5 {
                return if c + d < 2 { if y == 6 { p.b } else { p.a } } else { 0 };
            }
            if c + d <= 1 { if y == 2 { p.b } else { p.a } } else { 0 }
        },
        false,
    )
}

/// A spider's lower leg: thick at the knee, tapering to a hard point.
fn stip(p: &Paint) -> Grid {
    make(
        3,
        12,
        3,
        1.5,
        11.5,
        1.5,
        |x, y, z| {
            let (c, d) = ((x - 1).abs(), (z - 1).abs());
            if y == 11 {
                return if c + d <= 1 { p.ink } else { 0 };
            }
            if y >= 8 {
                return if c + d < 2 { p.a } else { 0 };
            }
            if y >= 3 {
                return if c + d <= 1 { if y == 5 { p.b } else { p.a } } else { 0 };
            }
            if c == 0 && d == 0 { p.ink } else { 0 }
        },
        false,
    )
}

/// The track base: a column down from the hips to an axle across both treads.
fn tracks(p: &Paint) -> Grid {
    make(
        7,
        9,
        5,
        3.5,
        8.5,
        2.5,
        |x, y, z| {
            let (c, d) = ((x - 3).abs(), (z - 2).abs());
            if y == 8 {
                return if c <= 2 && d <= 1 { p.ink } else { 0 };
            }
            if y <= 1 {
                // the axle, full width
                return if d <= 1 { if c == 3 { p.lamp } else { p.ink } } else { 0 };
            }
            if c <= 1 && d <= 1 {
                if y == 4 || y == 6 { p.b } else { p.a }
            } else {
                0
            }
        },
        false,
    )
}

/// A tread: a belt round three road wheels, lugs on the ground side.
fn tread(p: &Paint) -> Grid {
    make(
        3,
        4,
        12,
        1.5,
        0.0,
        6.0,
        |x, y, z| {
            let belt = y == 0 || y == 3 || z == 0 || z == 11;
            if belt {
                if (y == 0 || y == 3) && (z == 0 || z == 11) {
                    return 0; // rounded ends
                }
                return if y == 0 && z % 2 == 0 { p.b } else { p.ink };
            }
            // the wheels' hubs on both faces, plate between
            if (x == 0 || x == 2) && (z == 3 || z == 6 || z == 9) && y == 2 - (z % 2) {
                return p.lamp;
            }
            if x == 1 { p.ink } else { p.a }
        },
        false,
    )
}

/// A power plant: a squat drum with a glowing band, cooling fins top and bottom.
fn plant(p: &Paint) -> Grid {
    make(
        4,
        4,
        4,
        2.0,
        2.0,
        2.0,
        |x, y, z| {
            let (dx, dz) = ((x as f64 - 1.5).abs(), (z as f64 - 1.5).abs());
            if dx + dz > 2.5 {
                return 0;
            }
            match y {
                0 | 3 => p.ink,
                1 => M::LAMP,
                _ => p.a,
            }
        },
        false,
    )
}

/// A battery: an upright brick with a charge stripe down one corner and a contact on top.
fn cell(p: &Paint) -> Grid {
    make(
        2,
        4,
        2,
        1.0,
        2.0,
        1.0,
        |x, y, z| {
            if y == 3 && x == 0 && z == 0 {
                p.ink
            } else if x == 0 && z == 1 {
                p.lamp
            } else {
                p.a
            }
        },
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::KINDS;
    use crate::voxels::{fighter_grids, robot_grids};

    /// Every kind has cubes for both makers and both sides, and the added kinds are tagged for the game.
    #[test]
    fn every_kind_has_a_model() {
        let (mine, robot) = (fighter_grids(), robot_grids(0.3));
        for kind in KINDS {
            for side in [1.0, -1.0, 0.0] {
                for (m, b) in [(Maker::Envoy, &mine), (Maker::Robot, &robot)] {
                    let g = grid(kind, side, m, b, "spider");
                    assert!(g.count > 4, "{kind} {side} {m:?} has {} cubes", g.count);
                }
            }
        }
        assert_eq!(grid("hub", 0.0, Maker::Robot, &robot, "spider").skin.as_deref(), Some("kit:hub"));
        // another type's arm is the same model in its own colours
        let (up, sp) = (grid("uarm", 1.0, Maker::Robot, &robot, "upright"), grid("uarm", 1.0, Maker::Robot, &robot, "spider"));
        assert_eq!(up.count, sp.count);
        assert_ne!(up.mat, sp.mat);
    }
}
