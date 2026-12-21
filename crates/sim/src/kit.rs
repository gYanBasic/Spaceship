//! The cubes of every kind of body part, by maker (crate::body names the kinds). The biped's parts are the fighter's
//! and the robots' own models; the parts the other bot types add (a spider hub and its legs, a track base and its
//! treads, a flyer's vanes) are built here, in the envoy's bone-and-ink colours or a robot's
//! paint.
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
/// rust, the tracked steel and caution yellow, the spider panel grey and brass, the flyer a greenbottle's green (a
/// robot's a housefly's dark slate) with red-brown eyes.
fn paint(m: Maker, bot: &str) -> Paint {
    let (a, b) = match (m, bot) {
        (Maker::Envoy, "tracked") => (M::STEEL, M::STEEL_D),
        (Maker::Robot, "tracked") => (M::CAUTION, M::RUST_D),
        (Maker::Envoy, "spider") => (M::PANEL, M::STEEL_D),
        (Maker::Robot, "spider") => (M::BRASS, M::RUST_D),
        (Maker::Envoy, "flyer") => (M::PIPE, M::STEEL_D),
        (Maker::Robot, "flyer") => (M::STEEL_D, M::GRIME),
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
    // the flyer is its own shape all over, a fly's: its head too (a head fits any type, and keeps its look)
    if bot == "flyer"
        && let Some(mut g) = fly(kind, &p)
    {
        if side < 0.0 {
            g = mirror(&g);
        }
        g.skin = Some(format!("kit:flyer:{kind}"));
        return g;
    }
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
        "jet" => jet(&p),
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

/// How much thinner the flyer's arms and legs are drawn than their cubes, across them.
pub const FLY_THIN_ARM: f64 = 0.8;
pub const FLY_THIN_LEG: f64 = 0.85;

/// The grid stretch for a part of this kind and build on this type of bot: the build's (crate::body::Build::form),
/// with a flyer's arms and legs drawn thin.
pub fn form(build: &crate::body::Build, kind: &str, bot: &str) -> [f64; 3] {
    let mut f = build.form(kind);
    if bot == "flyer" {
        match kind {
            "uarm" | "farm" => {
                f[0] *= FLY_THIN_ARM;
                f[2] *= FLY_THIN_ARM;
            }
            "thigh" | "shin" => {
                f[0] *= FLY_THIN_LEG;
                f[2] *= FLY_THIN_LEG;
            }
            _ => {}
        }
    }
    f
}

/// A flyer's own parts: a slim, bug-like robot. A head covered in sensor lenses (two big ones in front, one each
/// side, small ones above and below, two whisker antennae); a slim thorax with a small jet pack on its back; thin
/// arms, jointed, ending in two claws; the jump jets, short pods with a nozzle that glows when they fire. Same
/// couplings and lengths as the upright's, so the same pose drives them; its hips and legs are the upright's, in its
/// colours and drawn a little slimmer (None: no shape of its own).
fn fly(kind: &str, p: &Paint) -> Option<Grid> {
    // a lens on a face: violet-blue glass with a lit middle, a dark rim
    let lens = |d2: f64, r: f64| {
        if d2 <= 0.3 {
            Some(M::EYE)
        } else if d2 <= r * r {
            Some(M::ION)
        } else if d2 <= (r + 0.7) * (r + 0.7) {
            Some(p.ink)
        } else {
            None
        }
    };
    Some(match kind {
        "head" => make(
            9,
            9,
            9,
            4.5,
            0.0,
            3.5,
            |x, y, z| {
                let c = (x - 4).abs();
                if y == 0 {
                    return if c <= 1 && (2..=4).contains(&z) { p.ink } else { 0 }; // the neck
                }
                // the antennae, up off the back of the crown, lit at the tips
                if (x == 2 || x == 6) && z == 2 && y >= 7 {
                    return if y == 8 { p.lamp } else { p.ink };
                }
                // a sensor probe under the chin
                if x == 4 && z == 7 && (1..=2).contains(&y) {
                    return p.ink;
                }
                if c > 3 || !(1..=6).contains(&y) || !(1..=6).contains(&z) {
                    return 0;
                }
                // round off the box's edges
                let edge = |a: bool, b: bool| a && b;
                if edge(c == 3, y == 6 || y == 1) || edge(c == 3, z == 1 || z == 6) || edge(y == 6, z == 1) {
                    return 0;
                }
                let (fx, fy, fz) = (x as f64, y as f64, z as f64);
                // the big pair in front, then one each side, two small low in front, three small on the crown
                if z == 6 {
                    for (lx, ly, r) in [(2.0, 4.0, 1.2), (6.0, 4.0, 1.2), (3.0, 1.6, 0.5), (5.0, 1.6, 0.5)] {
                        if let Some(m) = lens((fx - lx).powi(2) + (fy - ly).powi(2), r) {
                            if r > 1.0 || m != p.ink {
                                return m;
                            }
                        }
                    }
                }
                if c == 3
                    && let Some(m) = lens((fy - 4.0).powi(2) + (fz - 3.5).powi(2), 1.0)
                {
                    return m;
                }
                if y == 6 && [(3, 3), (5, 3), (4, 4)].contains(&(x, z)) {
                    return M::ION;
                }
                if y >= 4 { p.a } else { p.b }
            },
            false,
        ),
        "torso" => make(
            9,
            8,
            8,
            4.5,
            0.0,
            4.0,
            |x, y, z| {
                let c = (x - 4).abs();
                // the shoulder joints, out where the arms couple
                if c == 4 && (6..=7).contains(&y) && (3..=5).contains(&z) {
                    return p.ink;
                }
                // the jet pack on the back: a flat case, vents down its middle, mounts at its corners
                if z <= 2 && (2..=7).contains(&y) && c <= 2 {
                    if z == 2 {
                        return p.ink;
                    }
                    if c == 0 && y % 2 == 0 {
                        return p.ink;
                    }
                    return if c == 2 && (y == 7 || y == 3) { p.lamp } else { p.b };
                }
                let w = [1, 1, 2, 2, 3, 3, 3, 3][y as usize];
                let front = if (3..=6).contains(&y) { 6 } else { 5 };
                if c > w || z < 3 || z > front {
                    return 0;
                }
                if y < 2 {
                    return p.ink; // the waist
                }
                if z == front && c == 0 && y >= 3 {
                    return p.ink; // the seam down the chest
                }
                if y == 2 { p.b } else { p.a }
            },
            false,
        ),
        // the arms: a joint at the shoulder, a cross of struts round a core, a band below it
        "uarm" => make(
            3,
            7,
            3,
            1.5,
            5.5,
            1.5,
            |x, y, z| {
                let (c, d) = ((x - 1).abs(), (z - 1).abs());
                if y == 6 {
                    return if c + d <= 2 { p.ink } else { 0 };
                }
                if y == 0 {
                    return if c + d == 0 { p.ink } else { 0 };
                }
                if c + d > 1 {
                    return 0;
                }
                if y == 4 { p.b } else { p.a }
            },
            false,
        ),
        // the forearms: to two claws that close on the grip
        "farm" => make(
            3,
            8,
            3,
            1.5,
            7.5,
            1.5,
            |x, y, z| {
                let (c, d) = ((x - 1).abs(), (z - 1).abs());
                if y == 0 {
                    return if c == 1 && d == 0 { p.b } else { 0 };
                }
                if y == 7 || y == 1 {
                    return if c + d == 0 { p.ink } else { 0 };
                }
                // thick from the elbow to the wrist, a single strut at the wrist itself
                if c + d > if y >= 3 { 1 } else { 0 } {
                    return 0;
                }
                if y == 5 { p.b } else { p.a }
            },
            false,
        ),
        "jet" => jet(p),
        _ => return None,
    })
}

/// A jump jet: a short pod hung from its mount, a band round it, and a flared nozzle at its foot (the bottom two
/// layers, `JET_HOT`, glow when it fires).
fn jet(p: &Paint) -> Grid {
    make(
        3,
        5,
        3,
        1.5,
        5.0,
        1.5,
        |x, y, z| {
            let (c, d) = ((x - 1).abs(), (z - 1).abs());
            match y {
                4 => if c + d <= 1 { p.ink } else { 0 },
                3 => if c + d <= 1 { p.a } else { 0 },
                2 => if c + d <= 2 && !(c == 1 && d == 1) { p.b } else if c + d <= 2 { p.a } else { 0 },
                1 => if c == 0 && d == 0 { p.ink } else { p.b },
                _ => if c == 0 && d == 0 { 0 } else { p.ink },
            }
        },
        false,
    )
}

/// A cutter's right forearm (crate::cutter): a cutting laser with the hand inside it. A rust cuff at the elbow, a
/// dark steel housing ringed with cooling fins and a lit charge strip down its front, and the lens at the end, a
/// little past where the hand would be. It couples like a forearm and hangs down -y from the elbow.
pub fn cutter_arm() -> Grid {
    let mut g = make(
        7,
        9,
        7,
        3.5,
        8.5,
        3.5,
        |x, y, z| {
            let (dx, dz) = ((x - 3).abs(), (z - 3).abs());
            let body = dx <= 2 && dz <= 2 && dx + dz <= 3;
            match y {
                7 | 8 => if dx <= 1 && dz <= 1 { M::RUST } else { 0 },
                6 => if body { M::RUST_D } else { 0 },
                3 | 5 => if dx <= 3 && dz <= 3 && dx + dz <= 4 { M::GRIME } else { 0 },
                2 | 4 => if dx == 0 && dz == 2 { M::LAMP } else if body { M::STEEL_D } else { 0 },
                1 => if dx + dz == 0 { M::LAMP } else if dx + dz <= 2 { M::GRIME } else { 0 },
                _ => if dx + dz == 0 { M::LAMP } else if dx + dz == 1 { M::GRIME } else { 0 },
            }
        },
        false,
    );
    g.skin = Some("kit:cutter:farm".into());
    g
}
/// How far down the cutter's forearm its lens is, from the elbow (m, at scale 1).
pub const CUTTER_LENS: f64 = 8.5 * crate::voxels::V;

/// A jump jet's nozzle: its cubes this low glow hot while it fires.
pub const JET_HOT: usize = 1;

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
        // the flyer is its own shape: a head covered in lenses, not the upright's
        let fh = grid("head", 0.0, Maker::Envoy, &mine, "flyer");
        assert!(fh.mat.contains(&M::ION) && fh.skin.as_deref() == Some("kit:flyer:head"));
        for kind in ["torso", "pelvis", "uarm", "farm", "thigh", "shin", "foot", "jet"] {
            let g = grid(kind, 1.0, Maker::Robot, &robot, "flyer");
            assert!(g.count > 4 && g.skin.as_deref() == Some(&*format!("kit:flyer:{kind}")), "flyer {kind}");
        }
        // another type's arm is the same model in its own colours
        let (up, sp) = (grid("uarm", 1.0, Maker::Robot, &robot, "upright"), grid("uarm", 1.0, Maker::Robot, &robot, "spider"));
        assert_eq!(up.count, sp.count);
        assert_ne!(up.mat, sp.mat);
    }
}
