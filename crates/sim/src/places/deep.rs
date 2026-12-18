//! The deep room (src/deep.js): a proof of concept for ground at any height. A round hall whose middle is a pit 24 m
//! deep. A ramp spirals down around the pit, between the pit's edge and the hall's wall, stacked so each lap is one
//! storey lower; stepping stones go down the pit itself, each a jump below the last. The top floor is y = 0 (the floor
//! of everything else); the pit's floor is y = -depth. Pure data: the simulation turns each solid into a fixed collider
//! and the view draws the same solids, so a shared game's page could build it too.

use super::{Solid, Start};
use std::f64::consts::PI;

/// The deep room's measures.
#[derive(Clone, Copy, Debug)]
pub struct Deep {
    /// the hall's radius, to the inside of its wall
    pub outer: f64,
    /// the pit's radius
    pub pit: f64,
    /// top floor to the pit's floor
    pub depth: f64,
    /// the ramp goes round this many times, dropping depth / laps each lap
    pub laps: u32,
    /// flat pieces per lap
    pub pieces: u32,
    /// thickness of the ramp and the top floor
    pub slab: f64,
    /// thickness of the hall's wall
    pub wall: f64,
    /// how far the wall stands above the top floor
    pub rise: f64,
    /// the top floor starts where the first lap has dropped this far, so nobody hits their head
    pub head: f64,
    /// stepping stones down the pit
    pub stones: u32,
}

pub const DEEP: Deep = Deep {
    outer: 15.0,
    pit: 6.5,
    depth: 24.0,
    laps: 4,
    pieces: 96,
    slab: 0.35,
    wall: 1.0,
    rise: 3.0,
    head: 2.6,
    stones: 9,
};

/// Every solid of the deep room. kind: floor (top floor and the pit's floor) | ramp | wall | stone.
pub fn solids() -> Vec<Solid> {
    solids_of(&DEEP)
}

pub fn solids_of(d: &Deep) -> Vec<Solid> {
    let mut out = Vec::new();
    let mut add = |c: [f64; 3], h: [f64; 3], kind: &'static str, yaw: f64, tilt: f64| {
        out.push(Solid {
            c,
            h,
            q: turn(yaw, tilt),
            kind,
        })
    };
    let mid = (d.pit + d.outer) / 2.0;
    let wide = d.outer - d.pit;
    let drop = d.depth / d.laps as f64;
    let n = d.pieces;
    let step = (2.0 * PI) / n as f64;
    // long enough to close the gaps at the wall; pieces overlap near the pit
    let len = step * d.outer + 0.08;
    let slope = drop / (2.0 * PI * mid);
    // the pit's floor
    add(
        [0.0, -d.depth - 0.5, 0.0],
        [d.outer + d.wall, 0.5, d.outer + d.wall],
        "floor",
        0.0,
        0.0,
    );
    // the ramp: lap after lap, going round with the angle and down with it
    for k in 0..n * d.laps {
        let a = (k as f64 + 0.5) * step;
        let y = -(a / (2.0 * PI)) * drop - d.slab / 2.0;
        add(
            [a.cos() * mid, y, a.sin() * mid],
            [len / 2.0, d.slab / 2.0, wide / 2.0],
            "ramp",
            -a - PI / 2.0,
            -slope.atan(),
        );
    }
    // the top floor: the same ring at y = 0, except over the ramp's mouth, where the first lap is still too shallow to
    // walk under
    let open = (((d.head / drop) * 2.0 * PI) / step).ceil() as u32;
    for k in open..n {
        let a = (k as f64 + 0.5) * step;
        add(
            [a.cos() * mid, -d.slab / 2.0, a.sin() * mid],
            [len / 2.0, d.slab / 2.0, wide / 2.0],
            "floor",
            -a - PI / 2.0,
            0.0,
        );
    }
    // the wall: a ring of tall slabs from the pit's floor to above the top floor
    let wn = 64;
    let wl = ((2.0 * PI) / wn as f64) * (d.outer + d.wall) + 0.1;
    let wy = (-d.depth + d.rise) / 2.0;
    let wh = (d.depth + d.rise) / 2.0;
    let wr = d.outer + d.wall / 2.0;
    for k in 0..wn {
        let a = ((k as f64 + 0.5) * 2.0 * PI) / wn as f64;
        add(
            [a.cos() * wr, wy, a.sin() * wr],
            [wl / 2.0, wh, d.wall / 2.0],
            "wall",
            -a - PI / 2.0,
            0.0,
        );
    }
    // stepping stones down the pit: each one lower and a little further round, a short jump from the last
    for i in 0..d.stones {
        let a = 3.6 + i as f64 * 0.75;
        let r = d.pit - 2.2 - (i % 2) as f64 * 0.8;
        let y = -((i + 1) as f64 * d.depth) / (d.stones + 1) as f64;
        add([a.cos() * r, y - 0.3, a.sin() * r], [1.1, 0.3, 1.1], "stone", -a, 0.0);
    }
    out
}

/// Turn about y by yaw, then tilt the piece's length (its local x) by tilt: positive lifts the +x end. A quaternion
/// [x, y, z, w].
pub fn turn(yaw: f64, tilt: f64) -> [f64; 4] {
    let (s1, c1) = (yaw / 2.0).sin_cos();
    let (s2, c2) = (tilt / 2.0).sin_cos();
    [s1 * s2, s1 * c2, c1 * s2, c1 * c2]
}

/// Where a fighter starts: on the top floor, beside the ramp's mouth.
pub fn start() -> Start {
    start_of(&DEEP)
}

pub fn start_of(d: &Deep) -> Start {
    let a = 2.0 * PI - 0.35;
    let r = (d.pit + d.outer) / 2.0;
    Start {
        x: a.cos() * r,
        z: a.sin() * r,
        yaw: 0.0,
    }
}
