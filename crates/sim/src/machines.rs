//! The ship's machines as cube shapes (src/machines.js). Each kind is a few plain solids painted into a grid, read from
//! the outside in: a reactor is a banded vessel with a lit slot, a pump a finned motor and a round housing, and so on.
//! The cubes are coarser than a robot's (CUBE, not V): machines are big and seen from far up. Local frame: the
//! footprint's middle on the floor, y up, +z is the front (the way the machine faces).
//! Drawing data only; the simulation itself never reads it.
use crate::voxels::{Grid, MAT as M, V};

/// edge of one machine cube in metres
pub const CUBE: f64 = 0.18;
/// the view draws grids in V units, so a machine mesh is scaled by this
pub const CUBE_SCALE: f64 = CUBE / V;

/// JS ToInt32: what `x | 0` makes of a number.
fn to_i32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    x.trunc().rem_euclid(4294967296.0) as u32 as i32
}
/// A fixed pseudo-random number in [0, 1) from up to three numbers: the same scatter every time.
fn hash(a: f64, b: f64, c: f64) -> f64 {
    let mut h = to_i32(a * 374761393.0 + b * 668265263.0 + c * 2147483647.0);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1274126177);
    ((h ^ ((h as u32) >> 16) as i32) as u32) as f64 / 4294967296.0
}
/// diagonal caution stripes, 0 or 1
fn stripe(x: f64, z: f64) -> f64 {
    ((((x + z) / 0.36).floor() % 2.0) + 2.0) % 2.0
}
fn hyp3(a: f64, b: f64, c: f64) -> f64 {
    (a * a + b * b + c * c).sqrt()
}

// x, y, z: a cube's middle in metres; returns a material or 0. Later rules paint over earlier ones.

fn reactor(x: f64, y: f64, z: f64, [w, _h, d]: [f64; 3]) -> u8 {
    let r = x.hypot(z);
    let edge = (x.abs() / (w / 2.0)).max(z.abs() / (d / 2.0));
    let mut m = 0;
    if edge < 0.96 && y < 0.4 {
        m = if edge > 0.86 {
            if stripe(x, z) != 0.0 { M::CAUTION } else { M::STEEL_D }
        } else {
            M::STEEL_D
        };
    }
    if edge < 0.84 && y < 0.6 {
        m = M::STEEL;
    }
    if r < 1.8 && (0.6..5.0).contains(&y) {
        m = M::STEEL;
    }
    if r < 1.92 && (0.6..5.0).contains(&y) && (y - 0.6) % 1.1 < 0.2 {
        m = M::STEEL_D;
    }
    if z > 0.0 && x.abs() < 0.45 && y > 1.4 && y < 4.3 && r > 1.45 && r < 1.8 {
        m = M::LAMP;
    }
    if r < 1.35 && (5.0..5.55).contains(&y) {
        m = M::STEEL_D;
    }
    if r < 0.6 && (5.55..6.0).contains(&y) {
        m = M::BRASS;
    }
    for s in [-1.0, 1.0] {
        if (x - s * 1.95).hypot(z + 1.95) < 0.24 && (0.6..4.6).contains(&y) {
            m = M::PIPE;
        }
        if (y - 4.4).hypot(z + 1.95) < 0.2 && s * x > 1.0 && s * x < 2.0 {
            m = M::PIPE;
        }
    }
    m
}

fn pump(x: f64, y: f64, z: f64, [w, _, _]: [f64; 3]) -> u8 {
    let mut m = 0;
    if x.abs() < w / 2.0 - 0.05 && z.abs() < 0.85 && y < 0.2 {
        m = M::STEEL_D;
    }
    let ry = (y - 0.78).hypot(z);
    if x > -1.3 && x < 0.2 && ry < 0.55 {
        m = M::PIPE;
    }
    if x > -1.3 && x < 0.2 && ry < 0.64 && (x + 1.3) % 0.27 < 0.09 {
        m = M::STEEL_D;
    }
    if (0.2..0.95).contains(&x) && (y - 0.85).hypot(z) < 0.75 {
        m = M::STEEL;
    }
    if (0.45..0.7).contains(&x) && (y - 0.85).hypot(z) < 0.8 {
        m = M::STEEL_D;
    }
    if (x - 0.6).hypot(z) < 0.22 && (0.85..1.8).contains(&y) {
        m = M::PIPE;
    }
    if (x - 0.6).hypot(z) < 0.32 && (1.55..1.68).contains(&y) {
        m = M::BRASS;
    }
    if (x - 0.6).hypot(y - 0.6) < 0.2 && (0.0..1.0).contains(&z) {
        m = M::PIPE;
    }
    if (x + 1.4).hypot(y - 0.78) < 0.3 && z.abs() < 0.3 {
        m = M::STEEL_D;
    }
    m
}

fn breaker(x: f64, y: f64, z: f64, [w, h, _]: [f64; 3]) -> u8 {
    let mut m = 0;
    if x.abs() < w / 2.0 && y < h && z < 0.25 {
        m = M::STEEL;
    }
    if x.abs() < w / 2.0 - 0.15 && y > 0.3 && y < h - 0.2 && (0.2..0.3).contains(&z) {
        m = M::PANEL;
    }
    if y > h - 0.2 && x.abs() < w / 2.0 {
        m = M::STEEL_D;
    }
    for row in [0.75, 1.25, 1.75, 2.15] {
        let col = crate::systems::js_round((x + 0.9) / 0.36);
        if (0.0..=5.0).contains(&col) && (x + 0.9 - col * 0.36).abs() < 0.09 && (y - row).abs() < 0.12 && z >= 0.2 {
            m = if hash(col, row * 10.0, 0.0) < 0.25 {
                M::SCREEN
            } else {
                M::CAUTION
            };
        }
    }
    if x.abs() < 0.15 && y > 0.3 && y < 0.5 && z >= 0.2 {
        m = M::LAMP;
    }
    m
}

fn throttle(x: f64, y: f64, z: f64, [w, _, d]: [f64; 3]) -> u8 {
    let mut m = 0;
    let top = 0.85 + (d / 2.0 - z) * 0.3;
    if x.abs() < w / 2.0 && z.abs() < d / 2.0 && y < top {
        m = if y > top - 0.12 { M::PANEL } else { M::STEEL };
    }
    if x.abs() < w / 2.0 && z.abs() < d / 2.0 && y < 0.18 {
        m = M::STEEL_D;
    }
    for (lx, tall) in [(0.25, 1.35), (0.6, 1.15)] {
        if (x - lx).abs() < 0.07 && z.abs() < 0.07 && y < tall {
            m = M::STEEL_D;
        }
        if (x - lx).abs() < 0.12 && z.abs() < 0.12 && y >= tall - 0.12 && y < tall + 0.05 {
            m = M::BRASS;
        }
    }
    if x < -0.3 && x > -1.05 && z < -0.3 && z > -0.55 && y < 1.4 {
        m = if y > 1.0 && y < 1.32 { M::SCREEN } else { M::STEEL_D };
    }
    if x < -0.45 && x > -0.9 && z <= -0.45 && z > -0.55 && (y - 1.16).abs() < 0.05 {
        m = M::LAMP;
    }
    m
}

fn fabricator(x: f64, y: f64, z: f64, [w, h, d]: [f64; 3]) -> u8 {
    let mut m = 0;
    let (ax, az) = (x.abs(), z.abs());
    if ax > w / 2.0 - 0.25 && az > d / 2.0 - 0.25 {
        m = M::STEEL_D;
    }
    if y > h - 0.45 && ax < w / 2.0 && az < d / 2.0 {
        m = M::STEEL;
    }
    if y > h - 0.45 && y < h - 0.3 && ax < w / 2.0 && az < d / 2.0 && z > d / 2.0 - 0.2 {
        m = M::CAUTION;
    }
    if z < -d / 2.0 + 0.3 && ax < w / 2.0 {
        m = M::PANEL;
    }
    if y < 0.5 && ax < w / 2.0 - 0.1 && az < d / 2.0 - 0.1 {
        m = if z > d / 2.0 - 0.3 {
            if stripe(x, y) != 0.0 { M::CAUTION } else { M::STEEL_D }
        } else {
            M::STEEL_D
        };
    }
    if z.abs() < 0.15 && y > h - 0.75 && y <= h - 0.45 && ax < w / 2.0 {
        m = M::BRASS;
    }
    if (x - 0.4).abs() < 0.3 && az < 0.3 && y > h - 1.35 && y <= h - 0.75 {
        m = M::STEEL;
    }
    if (x - 0.4).abs() < 0.1 && az < 0.1 && y > h - 1.5 && y <= h - 1.35 {
        m = M::LAMP;
    }
    if (x - 0.3).abs() < 0.55 && (z + 0.1).abs() < 0.45 && y >= 0.5 && y < 0.5 + 0.18 + if x > 0.3 { 0.18 } else { 0.0 }
    {
        m = M::PANEL;
    }
    m
}

fn charger(x: f64, y: f64, z: f64, _size: [f64; 3]) -> u8 {
    let mut m = 0;
    let (ax, az) = (x.abs(), z.abs());
    if ax < 0.68 && az < 0.68 && y < 0.25 {
        m = M::STEEL_D;
    }
    if ax < 0.45 && az < 0.45 && y < 2.0 {
        m = M::STEEL;
    }
    if z > 0.3 && ax < 0.12 && y > 0.45 && y < 1.8 {
        m = M::LAMP;
    }
    if ax < 0.55 && az < 0.55 && y >= 2.0 {
        m = M::STEEL_D;
    }
    if (x - 0.3).abs() < 0.09 && (y - 1.25).abs() < 0.09 && z > 0.4 {
        m = M::PIPE;
    }
    if (x - 0.3).abs() < 0.14 && (y - 1.25).abs() < 0.14 && z > 0.58 {
        m = M::BRASS;
    }
    m
}

fn station(x: f64, y: f64, z: f64, [w, _, d]: [f64; 3]) -> u8 {
    let mut m = 0;
    let (ax, az) = (x.abs(), z.abs());
    if ax < w / 2.0 && az < d / 2.0 && y > 0.72 && y < 0.88 {
        m = M::STEEL;
    }
    if ax > w / 2.0 - 0.2 && az > d / 2.0 - 0.2 && y <= 0.72 {
        m = M::STEEL_D;
    }
    if ax < w / 2.0 - 0.2 && z < -d / 2.0 + 0.2 && y <= 0.72 && y > 0.2 {
        m = M::PANEL;
    }
    if ax < 0.85 && z > -0.45 && z < -0.25 && (0.88..1.2).contains(&y) {
        m = M::SCREEN;
    }
    if ax < 0.7
        && (-0.25..-0.15).contains(&z)
        && (0.88..1.2).contains(&y)
        && ((y - 1.0).abs() < 0.04 || (y - 1.1).abs() < 0.04)
    {
        m = M::LAMP;
    }
    if ax < 0.6 && z > 0.05 && z < 0.4 && (0.88..0.95).contains(&y) {
        m = M::PANEL;
    }
    m
}

fn gravity(x: f64, y: f64, z: f64, [w, h, _]: [f64; 3]) -> u8 {
    let mut m = 0;
    let (ax, az) = (x.abs(), z.abs());
    let cy = h - 2.05;
    let r = x.hypot(y - cy);
    if ax < w / 2.0 - 0.3 && az < 0.75 && y < 0.45 {
        m = if ax > w / 2.0 - 0.55 {
            if stripe(x, z) != 0.0 { M::CAUTION } else { M::STEEL_D }
        } else {
            M::STEEL_D
        };
    }
    if ax > 1.3 && ax < 1.75 && az < 0.5 && y < cy - 1.2 {
        m = M::STEEL;
    }
    if r > 1.55 && r < 1.98 && az < 0.34 {
        m = if ((y - cy).atan2(x) / 0.35).floor() % 2.0 != 0.0 {
            M::BRASS
        } else {
            M::PIPE
        };
    }
    if az < 0.12 && r < 1.6 && ((y - cy).abs() < 0.08 || ax < 0.08) {
        m = M::STEEL_D;
    }
    if hyp3(x, y - cy, z) < 0.55 {
        m = M::STEEL_D;
    }
    if x.hypot(y - cy) < 0.26 && z > 0.3 && z < 0.6 {
        m = M::LAMP;
    }
    m
}

fn scrap(x: f64, y: f64, z: f64, [w, h, d]: [f64; 3]) -> u8 {
    let bx = (x / 0.36).floor();
    let bz = (z / 0.36).floor();
    let e = (x / (w / 2.0)).powi(2) + (z / (d / 2.0)).powi(2);
    if e >= 1.0 {
        return 0;
    }
    let top = h * (1.0 - e).powf(0.7) * (0.55 + 0.45 * hash(bx, bz, 0.0));
    if y > top {
        return 0;
    }
    let by = (y / 0.36).floor();
    let k = hash(bx, by, bz);
    [M::RUST, M::RUST_D, M::GRIME, M::STEEL_D, M::PANEL, M::RUST][(k * 6.0).floor() as usize]
}

fn valve(x: f64, y: f64, z: f64, [w, _, _]: [f64; 3]) -> u8 {
    let mut m = 0;
    let pz = -0.2;
    if (y - 0.7).hypot(z - pz) < 0.28 && x.abs() < w / 2.0 {
        m = M::PIPE;
    }
    if (y - 0.7).hypot(z - pz) < 0.38 && (x.abs() - 0.95).abs() < 0.08 {
        m = M::STEEL_D;
    }
    if x.abs() < 0.4 && y > 0.3 && y < 1.1 && z > -0.58 && z < 0.18 {
        m = M::STEEL;
    }
    if x.abs() < 0.06 && (z - pz).abs() < 0.06 && (1.1..1.55).contains(&y) {
        m = M::STEEL_D;
    }
    let rw = x.hypot(z - pz);
    if (1.5..1.64).contains(&y)
        && ((rw > 0.38 && rw < 0.5) || (rw <= 0.38 && (x.abs() < 0.05 || (z - pz).abs() < 0.05)))
    {
        m = M::CAUTION;
    }
    if x.abs() < 1.1 && (z - pz).abs() < 0.35 && y < 0.15 {
        m = M::STEEL_D;
    }
    m
}

/// a shield emitter: a squat base, a column wound with brass coils, a lit cap that throws the field
fn shield(x: f64, y: f64, z: f64, [w, h, _]: [f64; 3]) -> u8 {
    let mut m = 0;
    let (ax, az) = (x.abs(), z.abs());
    let r = x.hypot(z);
    if ax < w / 2.0 - 0.05 && az < w / 2.0 - 0.05 && y < 0.3 {
        m = if stripe(x, z) != 0.0 && (ax > w / 2.0 - 0.25 || az > w / 2.0 - 0.25) {
            M::CAUTION
        } else {
            M::STEEL_D
        };
    }
    if r < 0.32 && y >= 0.3 && y < h - 0.5 {
        m = M::STEEL;
    }
    if r < 0.44 && y >= 0.5 && y < h - 0.6 && (y - 0.5) % 0.36 < 0.18 {
        m = M::BRASS;
    }
    if r < 0.52 && y >= h - 0.5 && y < h - 0.32 {
        m = M::STEEL_D;
    }
    if r < 0.34 && y >= h - 0.32 {
        m = M::LAMP;
    }
    m
}

/// a door lock: a box on the wall by the door, a screen, and the heavy bolt it throws through the frame
fn lock(x: f64, y: f64, z: f64, [w, h, d]: [f64; 3]) -> u8 {
    let mut m = 0;
    let ax = x.abs();
    if ax < w / 2.0 && y > 0.3 && y < h && z < d / 2.0 - 0.2 {
        m = M::PANEL;
    }
    if ax < w / 2.0 && y > 0.3 && y < h && z < d / 2.0 - 0.2 && (y < 0.45 || y > h - 0.15) {
        m = M::STEEL_D;
    }
    if ax < w / 2.0 - 0.15 && y > h - 0.65 && y < h - 0.3 && z >= d / 2.0 - 0.2 {
        m = M::SCREEN;
    }
    if ax < w / 2.0 - 0.1 && y > 0.55 && y < 0.8 && z >= d / 2.0 - 0.2 {
        m = if stripe(x, y) != 0.0 { M::CAUTION } else { M::STEEL_D };
    }
    if x.hypot(y - 1.0) < 0.12 && z >= d / 2.0 - 0.2 {
        m = M::LAMP;
    }
    if y <= 0.3 && ax < w / 2.0 - 0.1 && z.abs() < d / 2.0 - 0.3 {
        m = M::PIPE;
    }
    m
}

// props: plain clutter, not machines

/// a stack of crates: a grid of boxes, some missing on the upper layers, each with a dark rim
fn crates(x: f64, y: f64, z: f64, [w, _h, d]: [f64; 3]) -> u8 {
    let s = 0.8;
    let bx = ((x + w / 2.0) / s).floor();
    let by = (y / s).floor();
    let bz = ((z + d / 2.0) / s).floor();
    let lx = (x + w / 2.0) % s;
    let ly = y % s;
    let lz = (z + d / 2.0) % s;
    if by > 0.0 && hash(bx, by, bz) < 0.25 + by * 0.18 {
        return 0;
    }
    if by > 0.0 && hash(bx, by - 1.0, bz) < 0.25 + (by - 1.0) * 0.18 && by > 1.0 {
        return 0;
    }
    let rim = lx < 0.1 || lx > s - 0.1 || ly > s - 0.1 || ly < 0.06 || lz < 0.1 || lz > s - 0.1;
    let tone = hash(bx, by, bz + 7.0);
    if rim {
        M::GRIME
    } else if tone < 0.4 {
        M::RUST_D
    } else if tone < 0.75 {
        M::PANEL
    } else {
        M::WIRE
    }
}

/// spare parts on a rack: shelves with boxes and a cable drum
fn spares(x: f64, y: f64, z: f64, [w, _h, d]: [f64; 3]) -> u8 {
    let mut m = 0;
    let (ax, az) = (x.abs(), z.abs());
    if ax > w / 2.0 - 0.12 && az > d / 2.0 - 0.12 {
        m = M::STEEL_D;
    }
    for sy in [0.1, 0.65, 1.2] {
        if y > sy && y < sy + 0.08 && ax < w / 2.0 && az < d / 2.0 {
            m = M::STEEL;
        }
    }
    if y > 0.18 && y < 0.55 && ax < w / 2.0 - 0.15 && z.hypot(y - 0.37) < 0.3 {
        m = if (x / 0.2).floor() % 2.0 != 0.0 {
            M::PIPE
        } else {
            M::GRIME
        };
    }
    if y > 0.73 && y < 1.0 && ax < w / 2.0 - 0.2 && az < d / 2.0 - 0.25 {
        m = if hash((x / 0.3).floor(), 3.0, (z / 0.3).floor()) < 0.5 {
            M::CAUTION
        } else {
            M::PANEL
        };
    }
    m
}

type Shape = fn(f64, f64, f64, [f64; 3]) -> u8;

fn shape_of(kind: &str) -> Shape {
    match kind {
        "reactor" => reactor,
        "pump" => pump,
        "breaker" => breaker,
        "throttle" => throttle,
        "fabricator" => fabricator,
        "charger" => charger,
        "station" => station,
        "gravity" => gravity,
        "scrap" => scrap,
        "valve" => valve,
        "shield" => shield,
        "lock" => lock,
        "crates" => crates,
        "spares" => spares,
        _ => station,
    }
}

/// The cube shape of one machine: kind and size [width, height, depth] in metres, as in data/rooms.json.
pub fn machine_grid(kind: &str, size: [f64; 3]) -> Grid {
    let shape = shape_of(kind);
    let [w, h, d] = size;
    let round = crate::systems::js_round;
    let nx = round(w / CUBE).max(1.0) as usize;
    let ny = round(h / CUBE).max(1.0) as usize;
    let nz = round(d / CUBE).max(1.0) as usize;
    let mut g = Grid::new(nx, ny, nz, nx as f64 / 2.0, 0.0, nz as f64 / 2.0);
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                let m = shape(
                    (i as f64 + 0.5 - nx as f64 / 2.0) * CUBE,
                    (j as f64 + 0.5) * CUBE,
                    (k as f64 + 0.5 - nz as f64 / 2.0) * CUBE,
                    size,
                );
                if m != 0 {
                    g.set(i, j, k, m);
                }
            }
        }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every machine and prop in data/rooms.json, and every kind at one odd size, as src/machines.js builds them under
    /// node: kind, size, grid size, cube count and an FNV-1a hash of the materials.
    const JS: &str = "\
shield 1.4,2.4,1.4 8x13x8 n=288 h=6cd22fdd
lock 0.8,1.6,1 4x9x6 n=164 h=664961d9
shield 1.2,2.4,1.2 7x13x7 n=261 h=29aef34c
reactor 5,6,5 28x33x28 n=10844 h=d10bb971
pump 3,1.8,2 17x10x11 n=702 h=c5725fe7
breaker 2.4,2.6,0.8 13x14x4 n=680 h=c9d661ae
throttle 2.4,1.4,1.4 13x8x8 n=621 h=d41e8f61
fabricator 4,3,3 22x17x17 n=2816 h=4f42b593
charger 1.4,2.2,1.4 8x12x8 n=476 h=186ba18
station 3,1.2,1.4 17x7x8 n=233 h=22767443
gravity 4,4.5,1.6 22x25x9 n=1200 h=3d2c9265
scrap 5,2,4 28x11x22 n=2467 h=1386a5c7
valve 2.4,2,1.2 13x11x7 n=223 h=c8dd3002
crates 3,2.4,2.4 17x13x13 n=1623 h=3746c2e9
crates 3,1.8,2 17x10x11 n=1339 h=d41cb453
crates 4,1.6,1.8 22x9x10 n=1695 h=b0c217c1
crates 2.5,2.8,2.4 14x16x13 n=1450 h=3168338e
spares 1.2,1.3,1.4 7x7x8 n=108 h=1bea07f5
reactor 2.3,2.9,1.7 13x16x9 n=1832 h=7a5ae9c4
pump 2.3,2.9,1.7 13x16x9 n=612 h=fbf99869
breaker 2.3,2.9,1.7 13x16x9 n=1398 h=7c8745bd
throttle 2.3,2.9,1.7 13x16x9 n=726 h=5e598652
fabricator 2.3,2.9,1.7 13x16x9 n=807 h=c2a08dac
charger 2.3,2.9,1.7 13x16x9 n=563 h=25ec501
station 2.3,2.9,1.7 13x16x9 n=191 h=fe9f760f
gravity 2.3,2.9,1.7 13x16x9 n=472 h=5ff6d51d
scrap 2.3,2.9,1.7 13x16x9 n=687 h=47b0c0bc
valve 2.3,2.9,1.7 13x16x9 n=223 h=e6044986
shield 2.3,2.9,1.7 13x16x9 n=436 h=bf53204d
lock 2.3,2.9,1.7 13x16x9 n=1633 h=aaebb09a
crates 2.3,2.9,1.7 13x16x9 n=1004 h=f4b4374a
spares 2.3,2.9,1.7 13x16x9 n=220 h=ccfb64f5
unknown 2.3,2.9,1.7 13x16x9 n=191 h=fe9f760f
";

    fn fnv(a: &[u8]) -> u32 {
        let mut h: u32 = 0x811c9dc5;
        for &b in a {
            h ^= b as u32;
            h = h.wrapping_mul(0x01000193);
        }
        h
    }

    #[test]
    fn grids_match_the_js() {
        let mut bad = Vec::new();
        for line in JS.lines().filter(|l| !l.trim().is_empty()) {
            let w: Vec<&str> = line.split(' ').collect();
            let size: Vec<f64> = w[1].split(',').map(|v| v.parse().unwrap()).collect();
            let g = machine_grid(w[0], [size[0], size[1], size[2]]);
            let got = format!(
                "{} {} {}x{}x{} n={} h={:x}",
                w[0],
                w[1],
                g.nx,
                g.ny,
                g.nz,
                g.count,
                fnv(&g.mat)
            );
            if got != line {
                bad.push(format!("js:   {line}\nrust: {got}"));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
