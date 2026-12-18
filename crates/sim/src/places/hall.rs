//! The great hall (src/hall.js): a look test, not a level. A vast round hall after reference #49 (a giant, airy machine
//! space with detail at every distance), at the size of a whole faction's area: a dark tower on a stepped district in
//! the middle, structures growing out of the outer wall with thin bridges to the tower, giant rings on spokes, drones,
//! light falling through an opening in the roof, all fading into haze. The fighter walks a pier out of the wall, a
//! terrace at its end, a bridge and a ring round the tower; everything else is scenery (drawn, never collided).
//! Pure data, seeded, so the page draws the same hall every time and another engine could read it.

use super::deep::turn;
use super::{Solid, Start};
use std::f64::consts::PI;

/// How far under a walkway's top its base is drawn: the plates on it fill the rest, flush with the top.
pub const FLUSH: f64 = 0.035;

/// The hall's measures.
#[derive(Clone, Copy, Debug)]
pub struct Hall {
    /// the hall's radius, to the inside of its wall
    pub r: f64,
    /// where a fall ends, deep in the haze
    pub floor: f64,
    pub roof: f64,
    /// the central tower's radius
    pub tower: f64,
    /// the walkway round the tower, inner and outer radius
    pub ring: [f64; 2],
    /// the game camera's turn (src/view.js): the terrace sits on that side, so the camera looks across the hall
    pub view: f64,
    /// the terrace's distance from the middle
    pub terrace: f64,
}

pub const HALL: Hall = Hall {
    r: 240.0,
    floor: -170.0,
    roof: 150.0,
    tower: 16.0,
    ring: [20.0, 27.0],
    view: 0.62,
    terrace: 150.0,
};

/// From the middle towards the terrace and the camera.
pub fn dir() -> [f64; 2] {
    [HALL.view.sin(), HALL.view.cos()]
}

/// That direction as an angle.
pub fn at() -> f64 {
    let d = dir();
    d[1].atan2(d[0])
}

/// Every walkable solid: { c, h, q, kind }, as the deep room gives them.
pub fn solids() -> Vec<Solid> {
    solids_of(&HALL)
}

pub fn solids_of(h: &Hall) -> Vec<Solid> {
    let mut out = Vec::new();
    let mut add = |c: [f64; 3], hs: [f64; 3], kind: &'static str, yaw: f64, tilt: f64| {
        out.push(Solid {
            c,
            h: hs,
            q: turn(yaw, tilt),
            kind,
        })
    };
    let [dx, dz] = dir();
    let at = at();
    let t = h.terrace;
    add([dx * t, -0.5, dz * t], [9.0, 0.5, 9.0], "terrace", -at, 0.0);
    // the pier the terrace stands at the end of, out to the hall's wall behind it
    let pm = (t + 9.0 + h.r - 4.0) / 2.0;
    add(
        [dx * pm, -0.5, dz * pm],
        [(h.r - 4.0 - t - 9.0) / 2.0, 0.5, 7.0],
        "pier",
        -at,
        0.0,
    );
    // the bridge from the terrace to the ring round the tower
    let r0 = h.ring[1] - 1.0;
    let r1 = t - 8.0;
    let mid = (r0 + r1) / 2.0;
    add(
        [dx * mid, -0.4, dz * mid],
        [(r1 - r0) / 2.0, 0.4, 1.8],
        "bridge",
        -at,
        0.0,
    );
    // a balcony beside the bridge, a drop below it, with two steps back up
    let b = t - 26.0;
    let bx = dx * b + -dz * 7.5;
    let bz = dz * b + dx * 7.5;
    add([bx, -2.9, bz], [4.0, 0.4, 4.0], "balcony", -at, 0.0);
    add(
        [dx * (b - 3.0) + -dz * 3.4, -1.95, dz * (b - 3.0) + dx * 3.4],
        [0.9, 0.35, 0.9],
        "step",
        -at,
        0.0,
    );
    add(
        [dx * (b - 3.0) + -dz * 2.1, -0.95, dz * (b - 3.0) + dx * 2.1],
        [0.9, 0.35, 0.9],
        "step",
        -at,
        0.0,
    );
    // the ring walkway
    let n = 48;
    let rm = (h.ring[0] + h.ring[1]) / 2.0;
    let w = h.ring[1] - h.ring[0];
    for k in 0..n {
        let a = ((k as f64 + 0.5) * 2.0 * PI) / n as f64;
        let len = ((2.0 * PI) / n as f64) * h.ring[1] + 0.1;
        add(
            [a.cos() * rm, -0.4, a.sin() * rm],
            [len / 2.0, 0.4, w / 2.0],
            "walk",
            -a - PI / 2.0,
            0.0,
        );
    }
    // the tower itself stops you walking into it; the floor far below catches a fall
    for k in 0..24 {
        let a = ((k as f64 + 0.5) * 2.0 * PI) / 24.0;
        add(
            [a.cos() * h.tower, 0.0, a.sin() * h.tower],
            [(PI * h.tower) / 24.0 + 0.1, 40.0, 0.8],
            "towerwall",
            -a - PI / 2.0,
            0.0,
        );
    }
    add([0.0, h.floor - 1.0, 0.0], [h.r, 1.0, h.r], "bottom", 0.0, 0.0);
    out
}

pub fn start() -> Start {
    start_of(&HALL)
}

pub fn start_of(h: &Hall) -> Start {
    let d = dir();
    Start {
        x: d[0] * (h.terrace - 3.0),
        z: d[1] * (h.terrace - 3.0),
        yaw: 0.0,
    }
}

/// Where the game camera sits when the fighter stands at (x, z): scenery stays out of its line of sight.
pub fn cam_at(x: f64, z: f64) -> [f64; 3] {
    let d = dir();
    [x + d[0] * 20.0, 18.0, z + d[1] * 20.0]
}

/// mulberry32, as src/hall.js `rng`: the same seed gives the same numbers in [0, 1).
#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed)
    }
    /// the next number in [0, 1), as rng() in the JS
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
    /// a number between a and b
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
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

/// A shaft of light from the roof: a long box, and how strongly it shows.
#[derive(Clone, Debug)]
pub struct Shaft {
    pub c: [f64; 3],
    pub h: [f64; 3],
    pub q: [f64; 4],
    pub alpha: f64,
}

/// A drone drifting on a slow circle: radius, height, starting angle, angular speed (radians per second, the sign is
/// the way round), phase of its bobbing, size.
#[derive(Clone, Debug)]
pub struct Drone {
    pub rad: f64,
    pub y: f64,
    pub a: f64,
    pub speed: f64,
    pub bob: f64,
    pub size: f64,
}

/// The scenery as plain data. eye: where the hall's reflections are seen from.
#[derive(Clone, Debug)]
pub struct HallScene {
    pub boxes: Vec<Piece>,
    pub lathes: Vec<Lathe>,
    pub shafts: Vec<Shaft>,
    pub drones: Vec<Drone>,
    pub eye: [f64; 3],
}

fn polar(rad: f64, a: f64, y: f64) -> [f64; 3] {
    [a.cos() * rad, y, a.sin() * rad]
}

/// the lathe arc covering polar angles a - w/2 to a + w/2
fn arc(a: f64, w: f64) -> [f64; 2] {
    [PI / 2.0 - a - w / 2.0, w]
}

/// The angle between two directions, 0 to PI.
fn near(a: f64, b: f64) -> f64 {
    (a - b).sin().atan2((a - b).cos()).abs()
}

/// A closed cross-section: a rectangle whose corners are slightly bevelled, so its edges catch the light while its
/// faces stay flat.
fn rect(r0: f64, r1: f64, y0: f64, y1: f64, c: f64) -> Vec<[f64; 2]> {
    let p = [[r0, y0], [r1, y0], [r1, y1], [r0, y1]];
    let mut out = Vec::with_capacity(17);
    let c = c.min((r1 - r0) / 5.0).min((y1 - y0) / 5.0);
    for i in 0..4 {
        let pi = p[i];
        let a = p[(i + 3) % 4];
        let b = p[(i + 1) % 4];
        let ln = (pi[0] - a[0]).hypot(pi[1] - a[1]);
        let lo = (b[0] - pi[0]).hypot(b[1] - pi[1]);
        let di = [(pi[0] - a[0]) / ln, (pi[1] - a[1]) / ln];
        let dout = [(b[0] - pi[0]) / lo, (b[1] - pi[1]) / lo];
        for k in [-2.0, -1.0] {
            out.push([pi[0] + di[0] * k * c, pi[1] + di[1] * k * c]);
        }
        for k in [1.0, 2.0] {
            out.push([pi[0] + dout[0] * k * c, pi[1] + dout[1] * k * c]);
        }
    }
    out.push(out[0]);
    out
}

/// Points along a quadratic curve.
fn curve(p0: [f64; 2], k: [f64; 2], p1: [f64; 2], n: usize) -> Vec<[f64; 2]> {
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            [
                u * u * p0[0] + 2.0 * u * t * k[0] + t * t * p1[0],
                u * u * p0[1] + 2.0 * u * t * k[1] + t * t * p1[1],
            ]
        })
        .collect()
}

/// A profile moved by d towards the inside of the hall (towards the axis on the wall, downwards under the roof).
fn inset(pts: &[[f64; 2]], d: f64) -> Vec<[f64; 2]> {
    (0..pts.len())
        .map(|i| {
            let a = pts[i.saturating_sub(1)];
            let b = pts[(i + 1).min(pts.len() - 1)];
            let tr = b[0] - a[0];
            let ty = b[1] - a[1];
            let l = tr.hypot(ty);
            let l = if l == 0.0 { 1.0 } else { l };
            [pts[i][0] - (ty / l) * d, pts[i][1] + (tr / l) * d]
        })
        .collect()
}

/// A profile with every inner corner listed twice, so a turned form keeps its edges sharp.
fn sharp(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out = Vec::with_capacity(pts.len() * 2);
    for (i, p) in pts.iter().enumerate() {
        out.push(*p);
        if i > 0 && i + 1 < pts.len() {
            out.push(*p);
        }
    }
    out
}

/// Math.round as JS has it: halves go up.
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// What a hull gives back: the top of its deck, the height of its underside, and its frame (centre and turn).
struct HullOut {
    top: f64,
    /// the underside of its floors, above the keel
    under: f64,
    bot: f64,
}

struct HullSpec {
    x: f64,
    y: f64,
    z: f64,
    yaw: f64,
    w: f64,
    d: f64,
    shape: Shape,
    dark: bool,
    decks: u32,
    top: bool,
    keel: bool,
    /// spires on its deck
    blds: bool,
}

/// Builds the scene: the generator and the lists, with the helpers of hallScene as methods.
struct Build {
    r: Rng,
    boxes: Vec<Piece>,
    lathes: Vec<Lathe>,
}

impl Build {
    fn rnd(&mut self) -> f64 {
        self.r.next()
    }
    #[allow(non_snake_case)]
    fn R(&mut self, a: f64, b: f64) -> f64 {
        self.r.range(a, b)
    }
    #[allow(clippy::too_many_arguments)]
    fn put(&mut self, shape: Shape, c: [f64; 3], h: [f64; 3], kind: Kind, yaw: f64, tilt: f64, tone: f64) {
        self.boxes.push(Piece {
            c,
            h,
            q: turn(yaw, tilt),
            kind,
            tone,
            shape,
        });
    }
    /// a thin round rod from one point to another
    fn rod(&mut self, p0: [f64; 3], p1: [f64; 3], rad: f64, kind: Kind, tone: f64) {
        let d = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let [x, y, z] = [d[0] / len, d[1] / len, d[2] / len];
        let q = [z, 0.0, -x, 1.0 + y];
        let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        self.boxes.push(Piece {
            c: [p0[0] + d[0] / 2.0, p0[1] + d[1] / 2.0, p0[2] + d[2] / 2.0],
            h: [rad, len / 2.0, rad],
            q: if n < 1e-6 {
                [1.0, 0.0, 0.0, 0.0]
            } else {
                [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
            },
            kind,
            tone,
            shape: Shape::Cyl,
        });
    }
    /// a fine line inlaid in a floor, from one point to another at the height of the first
    fn hair(&mut self, p0: [f64; 3], p1: [f64; 3], w: f64, kind: Kind, tone: f64) {
        let dx = p1[0] - p0[0];
        let dz = p1[2] - p0[2];
        self.put(
            Shape::Box,
            [(p0[0] + p1[0]) / 2.0, p0[1] + 0.006, (p0[2] + p1[2]) / 2.0],
            [dx.hypot(dz) / 2.0, 0.006, w / 2.0],
            kind,
            (-dz).atan2(dx),
            0.0,
            tone,
        );
    }
    fn lathe(&mut self, pts: Vec<[f64; 2]>, kind: Kind, c: [f64; 3], arc: Option<[f64; 2]>) {
        self.lathe_t(pts, kind, c, arc, 1.0);
    }
    fn lathe_t(&mut self, pts: Vec<[f64; 2]>, kind: Kind, c: [f64; 3], arc: Option<[f64; 2]>, tone: f64) {
        self.lathes.push(Lathe {
            pts,
            kind,
            c,
            q: [0.0, 0.0, 0.0, 1.0],
            s: [1.0, 1.0, 1.0],
            arc,
            tone,
        });
    }
    /// a thin ring inlaid in a floor at height y
    fn inlay(&mut self, rad: f64, w: f64, y: f64, kind: Kind, c: [f64; 3]) {
        self.lathe(
            rect(rad - w / 2.0, rad + w / 2.0, y, y + 0.012, 0.002),
            kind,
            [c[0], 0.0, c[2]],
            None,
        );
    }

    /// a thin ring from height y0 to y1 (an inlay that reaches down to a floor's base)
    #[allow(clippy::too_many_arguments)]
    fn band(&mut self, rad: f64, w: f64, y0: f64, y1: f64, kind: Kind, c: [f64; 3]) {
        self.lathe(
            rect(rad - w / 2.0, rad + w / 2.0, y0, y1, 0.002),
            kind,
            [c[0], 0.0, c[2]],
            None,
        );
    }

    /// Metal floor plates over a rectangle of a deck (u along it, v across it, in the frame `at` gives), flush with its
    /// top: rows of mixed widths, each cut into plates of mixed lengths, fine dark seams between, bevelled edges; now
    /// and then a thin line of light in the seam after a row.
    #[allow(clippy::too_many_arguments)]
    fn tiles(
        &mut self,
        at: &dyn Fn(f64, f64, f64) -> [f64; 3],
        yaw: f64,
        top: f64,
        u0: f64,
        u1: f64,
        v0: f64,
        v1: f64,
        scale: f64,
        hole: f64,
    ) {
        const WIDE: [f64; 4] = [0.8, 1.2, 1.6, 2.4];
        const LONG: [f64; 5] = [0.8, 1.2, 1.6, 2.4, 3.2];
        let mut v = v0;
        while v < v1 - 0.2 {
            let mut w = WIDE[(self.rnd() * 4.0) as usize % 4] * scale;
            if v + w > v1 - 0.4 * scale {
                w = v1 - v;
            }
            let mut u = u0;
            while u < u1 - 0.2 {
                let mut l = LONG[(self.rnd() * 5.0) as usize % 5] * scale;
                if u + l > u1 - 0.4 * scale {
                    l = u1 - u;
                }
                let t = self.R(0.92, 1.08);
                let (cu, cv) = (u + l / 2.0, v + w / 2.0);
                // inside a round emblem's hole: no plate (one that crosses its edge lies under it)
                if (cu.abs() + l / 2.0).hypot(cv.abs() + w / 2.0) < hole {
                    u += l;
                    continue;
                }
                self.put(
                    Shape::Tile,
                    at(cu, cv, top - FLUSH / 2.0),
                    [l / 2.0 - 0.012, FLUSH / 2.0, w / 2.0 - 0.012],
                    Kind::Deck,
                    yaw,
                    0.0,
                    t,
                );
                let extra = self.rnd();
                if extra < 0.3 {
                    // small polished bolts at both ends of the plate
                    for su in [-1.0, 1.0] {
                        for sv in [-1.0, 1.0] {
                            self.put(
                                Shape::Box,
                                at(cu + su * (l / 2.0 - 0.09), cv + sv * (w / 2.0 - 0.09), top + 0.002),
                                [0.025, 0.003, 0.025],
                                Kind::Blade,
                                yaw,
                                0.0,
                                1.0,
                            );
                        }
                    }
                } else if extra < 0.36 && l > 1.0 && w > 0.7 {
                    // a vent: a dark grille let into the plate, fine polished slats across it
                    let (hu, hv) = (l / 2.0 - 0.2, (w / 2.0 - 0.2).min(0.35));
                    self.put(
                        Shape::Box,
                        at(cu, cv, top - 0.003),
                        [hu, 0.004, hv],
                        Kind::Dark,
                        yaw,
                        0.0,
                        1.0,
                    );
                    let n = (2.0 * hu / 0.12).floor() as i64;
                    for k in 0..n {
                        let su = -hu + (k as f64 + 0.5) * (2.0 * hu / n as f64);
                        self.put(
                            Shape::Box,
                            at(cu + su, cv, top + 0.0015),
                            [0.012, 0.002, hv - 0.02],
                            Kind::Shade,
                            yaw,
                            0.0,
                            1.0,
                        );
                    }
                }
                u += l;
            }
            v += w;
            if v < v1 - 0.1 && self.rnd() < 0.22 {
                let t = self.R(0.3, 0.6);
                self.put(
                    Shape::Box,
                    at((u0 + u1) / 2.0, v, top - 0.006),
                    [(u1 - u0) / 2.0, 0.006, 0.005],
                    Kind::Glow,
                    yaw,
                    0.0,
                    t,
                );
            }
        }
    }

    /// A hull: a thin deck with a sharp polished lip, floors under it (each a dark recess with a line of light, then a
    /// slab with its own polished edge), polished fins, a keel, and slender layered spires on top. Local +x is its bow.
    /// Gives back the height of its underside.
    fn hull(&mut self, o: HullSpec) -> HullOut {
        let HullSpec {
            x,
            y,
            z,
            yaw,
            w,
            d,
            shape,
            dark,
            decks,
            top,
            keel,
            blds,
        } = o;
        let th = self.R(0.9, 1.8);
        let (c, s) = (yaw.cos(), yaw.sin());
        let at = |u: f64, v: f64, h: f64| [x + u * c + v * s, h, z - u * s + v * c];
        let mk = if dark { Kind::Dark } else { Kind::Struct };
        let sk = if dark { Kind::Hull } else { Kind::Shade };
        let t = self.R(0.85, 1.05);
        self.put(shape, [x, y, z], [w / 2.0, th / 2.0, d / 2.0], mk, yaw, 0.0, t);
        self.put(
            shape,
            [x, y - th / 2.0 + 0.03, z],
            [w / 2.0 + 0.3, 0.03, d / 2.0 + 0.3],
            Kind::Blade,
            yaw,
            0.0,
            1.0,
        );
        // a thin polished plate standing out round its rim, catching the haze
        self.put(
            shape,
            [x, y + th * 0.15, z],
            [w / 2.0 + 1.1, 0.02, d / 2.0 + 1.1],
            Kind::Blade,
            yaw,
            0.0,
            1.0,
        );
        if top {
            let t = self.R(0.85, 1.05);
            self.put(
                shape,
                [x, y + th / 2.0 + 0.06, z],
                [w / 2.0 - 0.6, 0.06, d / 2.0 - 0.6],
                Kind::Deck,
                yaw,
                0.0,
                t,
            );
        }
        let k = if self.rnd() < 0.0 { Kind::Green } else { Kind::Glow };
        self.put(
            shape,
            [x, y + th / 2.0 - 0.3, z],
            [w / 2.0 + 0.05, 0.04, d / 2.0 + 0.05],
            k,
            yaw,
            0.0,
            0.6,
        );
        let mut bot = y - th / 2.0;
        for k in 1..=decks {
            let gap = self.R(0.9, 1.6);
            let dt = self.R(1.0, 2.2);
            let shrink = 1.0 - k as f64 * self.R(0.02, 0.05);
            let hw = (w / 2.0) * shrink;
            let hd = (d / 2.0) * shrink;
            let t = self.R(0.8, 1.1);
            self.put(
                shape,
                at(0.0, 0.0, bot - gap / 2.0),
                [hw - 1.2, gap / 2.0, hd - 0.8],
                Kind::Dark,
                yaw,
                0.0,
                t,
            );
            let t = self.R(0.6, 1.0);
            self.put(
                shape,
                at(0.0, 0.0, bot - gap / 2.0),
                [hw - 1.15, 0.05, hd - 0.75],
                Kind::Glow,
                yaw,
                0.0,
                t,
            );
            bot -= gap;
            let t = self.R(0.85, 1.05);
            let kd = if k % 2 == 1 { sk } else { mk };
            self.put(shape, at(0.0, 0.0, bot - dt / 2.0), [hw, dt / 2.0, hd], kd, yaw, 0.0, t);
            self.put(
                shape,
                at(0.0, 0.0, bot - 0.025),
                [hw + 0.2, 0.025, hd + 0.2],
                Kind::Blade,
                yaw,
                0.0,
                1.0,
            );
            bot -= dt;
        }
        // the loop's limit is drawn again before every turn
        let mut b = 0;
        loop {
            let lim = if self.rnd() < 0.6 {
                self.R(1.0, 3.99).floor()
            } else {
                0.0
            };
            if (b as f64) >= lim {
                break;
            }
            let side = if self.rnd() < 0.5 { -1.0 } else { 1.0 };
            let reach = self.R(3.0, 9.0);
            let span = self.R(8.0, w * 0.7);
            let u = self.R(-w / 6.0, w / 4.0);
            let h = self.R(bot + 0.5, y + th / 2.0 - 0.3);
            self.put(
                Shape::Lens,
                at(u, side * (d / 2.0 + reach / 2.0 - 2.0), h),
                [span / 2.0, 0.05, reach / 2.0 + 2.0],
                Kind::Blade,
                yaw,
                0.0,
                1.0,
            );
            b += 1;
        }
        let under = bot;
        if keel {
            let kd = self.R(1.5, 5.0);
            let t = self.R(0.8, 1.1);
            self.put(
                Shape::Keel,
                at(0.0, 0.0, bot - kd / 2.0),
                [w * 0.46, kd / 2.0, d * 0.42],
                Kind::Dark,
                yaw,
                0.0,
                t,
            );
            bot -= kd;
        }
        if top && blds {
            let n = self.R(0.0, 4.0).floor() as i64;
            for _ in 0..n {
                let u = self.R(-w / 5.0, w / 4.0);
                let v = self.R(-d / 6.0, d / 6.0);
                let size = self.R(3.0, (10.0f64).min(w / 3.0));
                let hgt = self.R(3.0, 12.0);
                let turn = yaw + if self.rnd() < 0.5 { 0.0 } else { PI / 2.0 };
                self.spire(at(u, v, y + th / 2.0 + 0.12), size, hgt, turn);
            }
        }
        HullOut {
            top: y + th / 2.0 + 0.12,
            under,
            bot,
        }
    }

    /// A slender layered tower standing at p: a dark block narrowing to an edge, rising in setbacks, with thin decks
    /// cantilevered off one side at a few heights (each pointed, with a tapered underside and a line of light under
    /// its edge), and a polished blade on top.
    fn spire(&mut self, p: [f64; 3], size: f64, hgt: f64, yaw: f64) {
        let (c, s) = (yaw.cos(), yaw.sin());
        let at = |u: f64, v: f64, h: f64| [p[0] + u * c + v * s, h, p[2] - u * s + v * c];
        let hl = size * self.R(0.22, 0.35);
        let hw = hl * self.R(0.5, 0.8);
        let t = self.R(0.85, 1.1);
        let tiers = self.R(1.0, 3.99).floor() as i64;
        let mut y = p[1];
        let mut top = p[1];
        for i in 0..tiers {
            let k = 1.0 - 0.22 * i as f64;
            let th = hgt / tiers as f64 * self.R(0.8, 1.2);
            let u = -hl * (1.0 - k) * 0.6;
            self.put(
                Shape::Prow,
                at(u, 0.0, y + th / 2.0),
                [hl * k, th / 2.0, hw * k],
                Kind::Dark,
                yaw,
                0.0,
                t,
            );
            self.put(
                Shape::Prow,
                at(u, 0.0, y + th - 0.025),
                [hl * k + 0.06, 0.025, hw * k + 0.06],
                Kind::Blade,
                yaw,
                0.0,
                1.0,
            );
            let tl = self.R(0.3, 0.7);
            self.put(
                Shape::Prow,
                at(u, 0.0, y + th * 0.5),
                [hl * k + 0.02, 0.03, hw * k + 0.02],
                Kind::Glow,
                yaw,
                0.0,
                tl,
            );
            y += th;
            top = y;
        }
        // thin sharp plates cantilevered off the block, their back ends in it, each on a dark wedge bracket
        let m = self.R(1.0, 3.99).floor() as i64;
        for _ in 0..m {
            let hh = p[1] + (top - p[1]) * self.R(0.3, 0.85);
            let dl = size * self.R(0.3, 0.5);
            let dw = hw * self.R(0.6, 0.9);
            let dy = self.R(0.06, 0.1);
            let k = if self.rnd() < 0.5 { Kind::Shade } else { Kind::Hull };
            let t = self.R(0.85, 1.1);
            let tl = self.R(0.4, 0.8);
            let side = if self.rnd() < 0.5 { 1.0 } else { -1.0 };
            let turn = if side > 0.0 { yaw } else { yaw + PI };
            let u0 = side * hl * 0.2;
            let cc = at(u0 + side * dl, 0.0, hh);
            self.put(Shape::Prow, cc, [dl, dy, dw], k, turn, 0.0, t);
            self.put(
                Shape::Prow,
                [cc[0], hh + dy + 0.012, cc[2]],
                [dl - 0.15, 0.012, dw - 0.12],
                Kind::Deck,
                turn,
                0.0,
                t,
            );
            self.put(
                Shape::Prow,
                [cc[0], hh - dy - 0.02, cc[2]],
                [dl + 0.02, 0.02, dw + 0.02],
                Kind::Glow,
                turn,
                0.0,
                tl,
            );
            let bl = dl * 0.45;
            self.put(
                Shape::Prow,
                at(u0 + side * (hl * 0.6 + bl * 0.5), 0.0, hh - dy - 0.5),
                [bl, 0.5, dw * 0.35],
                Kind::Dark,
                turn,
                0.0,
                1.0,
            );
        }
        self.put(
            Shape::Fin,
            at(0.0, 0.0, top + hgt * 0.12),
            [hl * 0.9, hgt * 0.14, 0.04],
            Kind::Blade,
            yaw,
            0.0,
            1.0,
        );
    }

    /// A thin bridge from one point to another at one height: a slim deck with a polished line down its middle and a
    /// light along each edge, round rails, a slim keel.
    fn span(&mut self, p0: [f64; 3], p1: [f64; 3], y: f64) {
        let dx = p1[0] - p0[0];
        let dz = p1[2] - p0[2];
        let len = dx.hypot(dz);
        let yaw = (-dz).atan2(dx);
        let c = [(p0[0] + p1[0]) / 2.0, y - 0.18, (p0[2] + p1[2]) / 2.0];
        let ux = dx / len;
        let uz = dz / len;
        self.put(Shape::Box, c, [len / 2.0, 0.18, 1.1], Kind::Walk, yaw, 0.0, 1.0);
        self.put(
            Shape::Keel,
            [c[0], y - 0.36 - 0.6, c[2]],
            [len / 2.0, 0.6, 0.9],
            Kind::Dark,
            yaw,
            0.0,
            1.0,
        );
        self.hair([p0[0], y, p0[2]], [p1[0], y, p1[2]], 0.04, Kind::Blade, 1.0);
        for side in [-1.0, 1.0] {
            let ox = -uz * side;
            let oz = ux * side;
            let q0 = [p0[0] + ox * 1.12, y - 0.1, p0[2] + oz * 1.12];
            let q1 = [p1[0] + ox * 1.12, y - 0.1, p1[2] + oz * 1.12];
            self.put(
                Shape::Box,
                [(q0[0] + q1[0]) / 2.0, y - 0.1, (q0[2] + q1[2]) / 2.0],
                [len / 2.0, 0.03, 0.02],
                Kind::Glow,
                yaw,
                0.0,
                0.7,
            );
            let t0 = [p0[0] + ox * 1.0, y + 1.1, p0[2] + oz * 1.0];
            let t1 = [p1[0] + ox * 1.0, y + 1.1, p1[2] + oz * 1.0];
            self.rod(t0, t1, 0.04, Kind::Blade, 1.0);
            for k in 0..=((len / 6.0).floor() as i64) {
                let f = (k as f64 * 6.0) / len;
                let pp = [t0[0] + (t1[0] - t0[0]) * f, y, t0[2] + (t1[2] - t0[2]) * f];
                self.rod(pp, [pp[0], y + 1.1, pp[2]], 0.035, Kind::Dark, 1.0);
            }
        }
    }
}

/// The scenery: smooth, sweeping forms with sharp points, as in #49, and all of it holding together: structures grow
/// out of the outer wall on braces, thin bridges run from them to the tower, the tower stands on a stepped district,
/// rings hang on spokes. Nothing floats but the drones. Two kinds of piece:
///  - boxes: one shape stretched and turned, drawn many at a time (see [`Piece`] and [`Shape`]);
///  - lathes: a cross-section turned round an upright axis, for everything round: the wall and roof, the tower, rings,
///    rails (see [`Lathe`]).
pub fn scene(seed: u32) -> HallScene {
    scene_of(seed, &HALL)
}

pub fn scene_of(seed: u32, h: &Hall) -> HallScene {
    let mut b = Build {
        r: Rng::new(seed),
        boxes: Vec::new(),
        lathes: Vec::new(),
    };
    let dirv = dir();
    let at_ = at();
    let o3 = [0.0, 0.0, 0.0];

    // the hall's wall and roof: one smooth sweep, curving in at the foot into the haze, rising straight, then curving
    // over into the roof up to the opening above the tower
    let open = 60.0;
    let mut wall = curve(
        [h.r - 70.0, h.floor - 10.0],
        [h.r, h.floor - 10.0],
        [h.r, h.floor + 70.0],
        16,
    );
    wall.extend(curve(
        [h.r, 90.0],
        [h.r, h.roof + 14.0],
        [h.r - 80.0, h.roof + 14.0],
        18,
    ));
    wall.push([open + 4.0, h.roof + 14.0]);
    wall.push([open, h.roof + 10.0]);
    b.lathe(wall.clone(), Kind::Struct, o3, None);
    // a ship's wall, not a street of buildings: deep ribs following the sweep every 17 m, every fourth a heavy one with
    // a polished edge; between them, up the straight part, deck levels as thin slabs a metre thick with dark recessed
    // gaps between, every 6 m; lights only as sparse accents in the gaps, of varied lengths and strengths
    let ribs = 88;
    for k in 0..ribs {
        let a = (k as f64 * 2.0 * PI) / ribs as f64;
        let heavy = k % 4 == 0;
        let (deep, wide) = if heavy { (6.0, 2.6) } else { (3.4, 1.1) };
        let mid = inset(&wall, deep / 2.0 - 0.3);
        let edge = inset(&wall, deep - 0.25);
        for i in 3..mid.len() - 3 {
            let (p0, p1) = (mid[i], mid[i + 1]);
            let (dr, dy) = (p1[0] - p0[0], p1[1] - p0[1]);
            let len = dr.hypot(dy);
            if len < 1e-6 {
                continue;
            }
            let c = polar((p0[0] + p1[0]) / 2.0, a, (p0[1] + p1[1]) / 2.0);
            let kind = if heavy { Kind::Dark } else { Kind::Hull };
            b.put(
                Shape::Box,
                c,
                [len / 2.0 + 0.15, deep / 2.0, wide / 2.0],
                kind,
                -a,
                dy.atan2(dr),
                1.0,
            );
            if heavy {
                b.rod(
                    polar(edge[i][0], a, edge[i][1]),
                    polar(edge[i + 1][0], a, edge[i + 1][1]),
                    0.12,
                    Kind::Blade,
                    1.0,
                );
            }
        }
    }
    // the levels: one turned form for the dark recess behind them, one for all the slabs (each corner twice, so its
    // edges stay sharp; it steps back into the wall between slabs, out of sight behind the recess)
    let (lv0, lv1) = (-98.0, 88.0);
    let back = h.r - 0.9;
    b.lathe(rect(back, h.r + 0.5, lv0 - 6.0, lv1 + 2.0, 0.2), Kind::Dark, o3, None);
    let mut slabs: Vec<[f64; 2]> = Vec::new();
    let mut y = lv1;
    let mut levels = Vec::new();
    while y > lv0 {
        let front = h.r - 2.2;
        for p in [
            [back + 0.4, y],
            [front, y],
            [front, y],
            [front, y - 1.0],
            [front, y - 1.0],
            [back + 0.4, y - 1.0],
        ] {
            slabs.push(p);
        }
        levels.push(y);
        y -= 6.0;
    }
    b.lathe(slabs, Kind::Shade, o3, None);
    for &y in &levels {
        b.lathe(
            rect(h.r - 2.26, h.r - 2.0, y - 0.07, y + 0.01, 0.005),
            Kind::Blade,
            o3,
            None,
        );
    }
    // sparse lights in the gaps: short strips here and there, a few long, of different strengths
    for _ in 0..150 {
        let a = b.R(0.0, 2.0 * PI);
        let y = levels[(b.rnd() * levels.len() as f64) as usize % levels.len()] - b.R(2.0, 4.5);
        let len = if b.rnd() < 0.8 { b.R(0.6, 3.0) } else { b.R(6.0, 16.0) };
        let t = b.R(0.35, 1.0);
        b.put(
            Shape::Box,
            polar(back - 0.02, a, y),
            [len, 0.08, 0.05],
            Kind::Glow,
            -a - PI / 2.0,
            0.0,
            t,
        );
    }

    // the tower: one dark turned form, two collars that taper long and sharp underneath, polished ribs, belts of light,
    // fine joints round it and slits of light; it rises on through the roof's opening
    let tw = h.tower + 0.6;
    let collar = |y: f64, ro: f64| {
        vec![
            [tw, y - 18.0],
            [tw + 1.2, y - 12.0],
            [ro - 4.0, y - 3.0],
            [ro - 0.6, y - 1.3],
            [ro, y - 0.6],
            [ro, y + 0.8],
            [ro - 1.0, y + 1.6],
            [tw + 3.0, y + 2.6],
            [tw, y + 4.5],
        ]
    };
    let mut tower = curve([34.0, h.floor - 10.0], [tw, h.floor - 10.0], [tw, -120.0], 10);
    tower.extend(collar(-60.0, 34.0));
    tower.extend(collar(72.0, 30.0));
    tower.extend(curve([tw, 140.0], [tw, 175.0], [tw - 5.0, 190.0], 6));
    tower.push([tw - 5.0, 260.0]);
    b.lathe(tower, Kind::Dark, o3, None);
    for k in 0..16 {
        let a = ((k as f64 + 0.5) * 2.0 * PI) / 16.0;
        for [y0, y1] in [[-115.0, -80.0], [-55.0, -2.0], [3.0, 52.0], [78.0, 140.0]] {
            b.rod(polar(tw + 0.45, a, y0), polar(tw + 0.45, a, y1), 0.32, Kind::Blade, 1.0);
        }
    }
    // thin polished blades on edge standing out from the tower above the upper collar and below the lower one, long
    // and pointed at both ends, between the ribs
    for k in 0..8 {
        let a = (k as f64 * 2.0 * PI) / 8.0;
        for [y, hh, out] in [[108.0, 30.0, 3.6], [-100.0, 20.0, 4.2]] {
            b.put(
                Shape::Fin,
                polar(tw, a, y),
                [hh, out, 0.06],
                Kind::Blade,
                -a,
                PI / 2.0,
                1.0,
            );
        }
    }
    for y in [-100.0, -30.0, 9.0, 40.0, 110.0] {
        b.lathe(
            rect(tw - 0.1, tw + 0.22, y - 0.25, y + 0.25, 0.03),
            Kind::Glow,
            o3,
            None,
        );
    }
    for [y, ro] in [[-60.0, 34.0], [72.0, 30.0]] {
        // a thin polished plate round each collar, and a second, wider, under it
        b.lathe(
            rect(ro - 0.5, ro + 2.6, y - 0.03, y + 0.03, 0.005),
            Kind::Blade,
            o3,
            None,
        );
        b.lathe(
            rect(ro - 3.0, ro + 1.4, y - 2.43, y - 2.37, 0.005),
            Kind::Blade,
            o3,
            None,
        );
        b.lathe(
            rect(ro - 0.05, ro + 0.05, y - 0.15, y + 0.15, 0.01),
            Kind::Glow,
            o3,
            None,
        );
    }
    // floors up the tower every 7 m: a thin dark ledge with a polished lip and a row of small lit windows under it
    let on_collar = |y: f64| (y + 66.0).abs() < 13.0 || (y - 66.0).abs() < 13.0;
    let mut y = -112.0;
    while y < 138.0 {
        if !on_collar(y) {
            b.lathe(rect(tw - 0.1, tw + 0.7, y - 0.16, y, 0.02), Kind::Shade, o3, None);
            b.lathe(
                rect(tw + 0.66, tw + 0.74, y - 0.19, y - 0.13, 0.005),
                Kind::Blade,
                o3,
                None,
            );
            let n = 56;
            let a0 = b.R(0.0, 1.0);
            for k in 0..n {
                let lit = b.rnd();
                let t = b.R(0.25, 0.9);
                if lit < 0.4 {
                    continue;
                }
                let a = a0 + k as f64 * 2.0 * PI / n as f64;
                b.put(
                    Shape::Box,
                    polar(tw + 0.03, a, y - 0.75),
                    [0.04, 0.32, 0.38],
                    Kind::Glow,
                    -a,
                    0.0,
                    t,
                );
            }
        }
        y += 7.0;
    }
    // the tower's foot: a stepped district below the bridge, falling in great steps towards the wall, each step a ring
    // of deck with lines of light along its edges and its cliff lined with ledges. On the decks: slender layered spires,
    // a few heavy blocks narrowing to an edge, decks cantilevered out on tapered piers, polished blades on edge.
    // Slender pylons rise from it to the bridge.
    let steps = [
        [tw, 38.0, -26.0],
        [38.0, 66.0, -34.0],
        [66.0, 98.0, -46.0],
        [98.0, 134.0, -80.0],
        [134.0, 176.0, -116.0],
    ];
    let mut foot = vec![[tw, -160.0], [110.0, -150.0], [178.0, -124.0]];
    for i in (0..steps.len()).rev() {
        let [r0, r1, y] = steps[i];
        foot.push([r1, y - 1.5]);
        foot.push([r1 - 0.4, y]);
        foot.push([r0 + 0.4, y]);
    }
    foot.push([tw, -24.0]);
    b.lathe(foot, Kind::Dark, o3, None);
    for (i, &[r0, r1, y]) in steps.iter().enumerate() {
        b.lathe(rect(r0 + 0.6, r1 - 0.6, y, y + 0.12, 0.03), Kind::Deck, o3, None);
        b.lathe(
            rect(r1 - 0.05, r1 + 0.02, y - 0.9, y - 0.75, 0.01),
            Kind::Glow,
            o3,
            None,
        );
        b.lathe(
            rect(r1 - 0.7, r1 + 0.08, y + 0.1, y + 0.16, 0.01),
            Kind::Blade,
            o3,
            None,
        );
        b.lathe(
            rect(r1 - 1.9, r1 - 0.75, y + 0.12, y + 0.135, 0.005),
            Kind::Shade,
            o3,
            None,
        );
        b.lathe_t(
            rect(r0 + 0.9, r0 + 0.96, y + 0.12, y + 0.14, 0.005),
            Kind::Glow,
            o3,
            None,
            0.5,
        );
        for (rr, w) in [(r1 - 2.2, 0.02), (r1 - 2.6, 0.05), (r0 + 1.6, 0.03)] {
            b.inlay(rr, w, y + 0.12, Kind::Blade, o3);
        }
        let mut rr = r0 + 3.2;
        while rr < r1 - 2.6 {
            b.inlay(rr, 0.04, y + 0.12, Kind::Dark, o3);
            rr += 3.2;
        }
        // the cliff below the step before, lined with ledges
        if i > 0 {
            let top = steps[i - 1][2];
            let mut yy = y + 4.0;
            let mut n = 0;
            while yy < top - 2.0 {
                b.lathe(rect(r0, r0 + 1.4, yy - 0.18, yy, 0.03), Kind::Shade, o3, None);
                if n % 2 == 0 {
                    b.lathe_t(
                        rect(r0 + 0.05, r0 + 0.12, yy - 0.5, yy - 0.44, 0.005),
                        Kind::Glow,
                        o3,
                        None,
                        0.45,
                    );
                }
                yy += 4.2;
                n += 1;
            }
        }
        // radial seams across the deck, a line of light in every fourth, as on the start terrace
        let rm = (r0 + r1) / 2.0;
        let ns = (2.0 * PI * rm / 8.0).round() as i64;
        for k in 0..ns {
            let a = (k as f64 * 2.0 * PI) / ns as f64;
            let lit = k % 4 == 0;
            b.put(
                Shape::Box,
                polar(rm, a, y + 0.125),
                [(r1 - r0) / 2.0 - 1.2, 0.006, if lit { 0.03 } else { 0.05 }],
                if lit { Kind::Glow } else { Kind::Dark },
                -a,
                0.0,
                if lit { 0.5 } else { 1.0 },
            );
        }
        // on the deck, in slots round it, low buildings following its curve: dark, a khaki top, a polished lip, a
        // line of light along the face, some with a second tier set back on top; fewer and bigger the further out
        let nb = 6 + 2 * i as i64;
        for k in 0..nb {
            let a = ((k as f64 + b.R(0.2, 0.8)) * 2.0 * PI) / nb as f64;
            let len = b.R(14.0, 26.0 + 6.0 * i as f64);
            let span = len / rm;
            let deep = b.R(4.0, (r1 - r0 - 5.0).min(8.0 + 2.0 * i as f64));
            let ra = b.R(r0 + 2.0, r1 - 2.0 - deep);
            let hgt = b.R(1.2, 2.5 + 0.8 * i as f64);
            let tiers = if b.rnd() < 0.45 { 2 } else { 1 };
            let lit = b.R(0.4, 0.9);
            if near(a, at_) < span / 2.0 + 0.12 {
                continue;
            }
            let base = y + 0.12;
            let (mut r_a, mut r_b, mut y_a, mut sp) = (ra, ra + deep, base, span);
            for tier in 0..tiers {
                let th = if tier == 0 { hgt } else { hgt * 0.7 };
                let ar = Some(arc(a, sp));
                b.lathe(rect(r_a, r_b, y_a - 0.1, y_a + th, 0.08), Kind::Dark, o3, ar);
                b.lathe(
                    rect(r_a + 0.25, r_b - 0.25, y_a + th, y_a + th + 0.05, 0.01),
                    Kind::Deck,
                    o3,
                    ar,
                );
                b.lathe(
                    rect(r_a - 0.05, r_b + 0.05, y_a + th - 0.06, y_a + th, 0.01),
                    Kind::Blade,
                    o3,
                    ar,
                );
                b.lathe_t(
                    rect(r_a - 0.04, r_a + 0.02, y_a + th * 0.45, y_a + th * 0.45 + 0.08, 0.005),
                    Kind::Glow,
                    o3,
                    Some(arc(a, sp * 0.8)),
                    lit,
                );
                r_a += deep * 0.25;
                r_b -= deep * 0.2;
                sp *= 0.6;
                y_a += th + 0.05;
            }
        }
    }
    for rad in [56.0, 88.0] {
        for side in [-1.0, 1.0] {
            let a = at_ + (side * 2.6) / rad;
            let y = steps[if rad < 66.0 { 1 } else { 2 }][2];
            b.rod(polar(rad, a, y), polar(rad, a, -1.2), 0.45, Kind::Dark, 1.0);
            b.rod(
                polar(rad + 0.6, a, y),
                polar(rad + 0.6, a, -1.2),
                0.08,
                Kind::Blade,
                1.0,
            );
        }
    }

    // giant rings round the tower, each with a line of light round the inside: the inner one on thin spokes from the
    // tower, the outer one on struts rising from the district's rim
    for (rad, y, held) in [(55.0, 9.0, 0), (110.0, -18.0, 1)] {
        let c = [0.0, y, 0.0];
        b.lathe(rect(rad, rad + 1.6, -0.22, 0.22, 0.08), Kind::Shade, c, None);
        b.lathe(rect(rad + 0.2, rad + 1.2, -0.9, -0.22, 0.1), Kind::Dark, c, None);
        b.lathe(rect(rad - 0.04, rad, -0.05, 0.05, 0.01), Kind::Glow, c, None);
        b.lathe(rect(rad + 1.55, rad + 1.65, 0.2, 0.24, 0.005), Kind::Blade, c, None);
        // a thin polished flange out from its outer edge, catching the haze
        b.lathe(rect(rad + 1.6, rad + 3.2, -0.03, 0.03, 0.005), Kind::Blade, c, None);
        let n = if held == 2 { 12 } else { 6 };
        let a0 = b.R(0.0, 1.0);
        for k in 0..n {
            let a = a0 + (k as f64 * 2.0 * PI) / n as f64;
            if held == 1 {
                // a column straight down to the step below, a polished capital where it meets the ring
                let foot = steps[3][2] + 0.12;
                let cr = rad + 0.7;
                b.rod(polar(cr, a, foot), polar(cr, a, y - 0.9), 0.75, Kind::Dark, 1.0);
                b.put(
                    Shape::Cone,
                    polar(cr, a, y - 2.4),
                    [1.3, 1.5, 1.3],
                    Kind::Dark,
                    -a,
                    PI,
                    1.0,
                );
                b.put(
                    Shape::Cyl,
                    polar(cr, a, y - 0.95),
                    [1.4, 0.05, 1.4],
                    Kind::Blade,
                    -a,
                    0.0,
                    1.0,
                );
                b.put(
                    Shape::Cyl,
                    polar(cr, a, foot + 0.4),
                    [1.2, 0.4, 1.2],
                    Kind::Shade,
                    -a,
                    0.0,
                    1.0,
                );
                b.put(
                    Shape::Cyl,
                    polar(cr, a, foot + 0.82),
                    [1.25, 0.03, 1.25],
                    Kind::Blade,
                    -a,
                    0.0,
                    1.0,
                );
                for side in [-1.0, 1.0] {
                    let e = a + side * 0.78 / cr;
                    b.rod(polar(cr, e, foot + 0.8), polar(cr, e, y - 3.5), 0.05, Kind::Blade, 1.0);
                }
                continue;
            }
            let (from, to) = if held == 2 { (rad + 1.6, h.r - 1.0) } else { (tw, rad) };
            b.put(
                Shape::Box,
                polar((from + to) / 2.0, a, y),
                [(to - from) / 2.0, 0.22, 0.4],
                Kind::Dark,
                -a,
                0.0,
                1.0,
            );
            b.hair(polar(from, a, y + 0.22), polar(to, a, y + 0.22), 0.06, Kind::Glow, 0.5);
        }
    }

    // structures growing out of the outer wall, as in #49: in some bays a great buttress, part of the wall, swelling
    // out of it below on a long tapered foot, rising nearly the full height, the wall's levels carried across its face
    // as dark grooves with a light here and there; out of it, at different heights, two to four great curved decks,
    // broad and long, their blunt roots buried in it, their points towards the tower, khaki on top, dark and keeled
    // underneath, held by tapered blades from the buttress, small structure on them. From most of them a thin bridge
    // runs from the point to the tower, which has a landing there.
    let n = 14;
    for k in 0..n {
        let a = ((k as f64 + 0.5) * 2.0 * PI) / n as f64 + b.R(-0.08, 0.08);
        if near(a, at_) < 0.3 {
            continue;
        }
        let y0 = b.R(-125.0, -105.0);
        let y1 = b.R(60.0, 100.0);
        let depth = b.R(10.0, 16.0);
        let wide = b.R(22.0, 34.0);
        let ar = Some(arc(a, wide / h.r));
        let face = h.r - depth;
        let crown = y1 + b.R(6.0, 14.0);
        b.lathe(
            sharp(&[
                [h.r + 0.5, y0 - depth * 2.5],
                [face + depth * 0.5, y0 - depth * 0.8],
                [face, y0],
                [face, y1],
                [face + depth * 0.45, y1 + 2.0],
                [face + depth * 0.45, crown],
                [h.r + 0.5, crown],
            ]),
            Kind::Dark,
            o3,
            ar,
        );
        // the wall's levels across its face, as dark grooves with a fine polished edge; a light here and there
        let mut y = 88.0;
        while y > y0 + 2.0 {
            if y < y1 - 1.0 {
                b.lathe(
                    rect(face - 0.06, face + 0.2, y - 1.0, y - 0.4, 0.005),
                    Kind::Walk,
                    o3,
                    ar,
                );
                b.lathe(
                    rect(face - 0.09, face + 0.2, y - 0.4, y - 0.34, 0.005),
                    Kind::Blade,
                    o3,
                    ar,
                );
                if b.rnd() < 0.18 {
                    let t = b.R(0.4, 1.0);
                    let w = b.R(0.1, 0.45);
                    let off = b.R(-0.3, 0.3) * wide / h.r;
                    b.lathe_t(
                        rect(face - 0.09, face + 0.1, y - 0.85, y - 0.7, 0.005),
                        Kind::Glow,
                        o3,
                        Some(arc(a + off, wide * w / h.r)),
                        t,
                    );
                }
            }
            y -= 6.0;
        }
        // polished edges at its sides
        for side in [-1.0, 1.0] {
            let e = a + side * (wide / 2.0) / h.r;
            b.rod(
                polar(face - 0.1, e, y0),
                polar(face - 0.1, e, y1),
                0.2,
                Kind::Blade,
                1.0,
            );
        }
        // the decks
        let m = b.R(2.0, 4.99).floor() as i64;
        let mut levels: Vec<f64> = Vec::new();
        let mut tries = 0;
        while (levels.len() as i64) < m && tries < 30 {
            tries += 1;
            let ly = b.R(y0 + 20.0, y1 - 12.0);
            if levels.iter().all(|l| (l - ly).abs() > 28.0) {
                levels.push(ly);
            }
        }
        levels.sort_by(|p, q| p.partial_cmp(q).unwrap());
        let mut bridged = 0;
        for &ly in &levels {
            let w = b.R(50.0, 110.0);
            let d = (wide * b.R(1.0, 1.5)).max(26.0);
            let root = depth * 0.9;
            let rr = face + root;
            let turn = b.R(-0.15, 0.15);
            let yaw = PI - a + turn;
            let decks = b.R(1.0, 2.99).floor() as u32;
            let (ux, uz) = (yaw.cos(), -yaw.sin());
            let (vx, vz) = (yaw.sin(), yaw.cos());
            let (rx, rz) = (a.cos() * rr, a.sin() * rr);
            let hl = b.hull(HullSpec {
                x: rx + ux * w / 2.0,
                y: ly,
                z: rz + uz * w / 2.0,
                yaw,
                w,
                d,
                shape: Shape::Drop,
                dark: true,
                decks,
                top: true,
                keel: true,
                blds: true,
            });
            // two tapered blades under it, deepest where it leaves the buttress, their tops hidden in its floors
            let l = (w * 0.35).min(34.0);
            let deep = (l * 0.3).min(10.0);
            for side in [-1.0, 1.0] {
                let v = side * d * 0.22;
                let s = root + 1.0;
                let p = [rx + ux * s + vx * v, hl.top - 0.3 - deep, rz + uz * s + vz * v];
                b.put(Shape::Fin, p, [l, deep, 0.5], Kind::Dark, yaw, 0.0, 1.0);
                b.put(
                    Shape::Fin,
                    [p[0], p[1] - 0.05, p[2]],
                    [l + 0.1, deep + 0.05, 0.16],
                    Kind::Blade,
                    yaw,
                    0.0,
                    1.0,
                );
            }
            // a thin bridge from its point to the tower
            let tp = [rx + ux * (w - 1.0), rz + uz * (w - 1.0)];
            let tr = tp[0].hypot(tp[1]);
            if bridged < 2 && ly > -95.0 && ly < 95.0 && b.rnd() < 0.6 && tr > 50.0 {
                bridged += 1;
                let ta = tp[1].atan2(tp[0]);
                b.span([tp[0], 0.0, tp[1]], polar(tw + 4.0, ta, 0.0), hl.top);
                b.lathe(rect(tw, tw + 5.0, hl.top - 0.6, hl.top, 0.1), Kind::Shade, o3, None);
                b.lathe(
                    rect(tw + 4.95, tw + 5.02, hl.top - 0.35, hl.top - 0.25, 0.01),
                    Kind::Glow,
                    o3,
                    None,
                );
            }
        }
    }

    // the pier the terrace stands at the end of: out of the wall behind the camera, a slim hull under the walkable deck,
    // and under it a stack of hulls down into the depths on a spine up the wall, so the pier stands on structure
    let pier = b.hull(HullSpec {
        x: dirv[0] * (h.r - 47.0),
        y: -1.9,
        z: dirv[1] * (h.r - 47.0),
        yaw: -at_ + PI,
        w: 100.0,
        d: 13.0,
        shape: Shape::Drop,
        dark: true,
        decks: 3,
        top: false,
        keel: true,
        blds: false,
    });
    for side in [-1.0, 1.0] {
        let off = (side * 6.0) / h.r;
        b.rod(
            polar(h.r - 1.0, at_ + off, pier.bot - 30.0),
            polar(h.r - 60.0, at_ + off * 0.8, pier.bot + 0.5),
            0.8,
            Kind::Dark,
            1.0,
        );
    }
    {
        let mut y = b.R(-150.0, -135.0);
        let mut lo = y;
        let mut hi = y;
        while y < -38.0 {
            let w = b.R(50.0, 90.0);
            let d = b.R(20.0, 34.0);
            let cr = h.r - w / 2.0 + 4.0;
            let decks = b.R(2.0, 5.99).floor() as u32;
            let dark = b.rnd() < 0.6;
            let hl = b.hull(HullSpec {
                x: dirv[0] * cr,
                y,
                z: dirv[1] * cr,
                yaw: -at_ + PI,
                w,
                d,
                shape: Shape::Drop,
                dark,
                decks,
                top: true,
                keel: true,
                blds: y < -55.0,
            });
            let kd = b.R(8.0, 16.0);
            let reach = b.R(6.0, 12.0);
            b.put(
                Shape::Keel,
                polar(h.r - 2.0, at_, hl.under - kd / 2.0 + 0.5),
                [d * 0.55, kd / 2.0, reach],
                Kind::Dark,
                -at_ - PI / 2.0,
                0.0,
                1.0,
            );
            hi = y;
            lo = lo.min(hl.bot);
            y += b.R(18.0, 30.0);
        }
        b.put(
            Shape::Drop,
            polar(h.r - 1.0, at_, (lo + pier.top) / 2.0),
            [10.0, (pier.top - lo) / 2.0, 6.0],
            Kind::Dark,
            PI - at_,
            0.0,
            1.0,
        );
        let _ = hi;
    }

    // a great dark deck grown out of the tower above the ring, its point out towards the hall: its root is a massive
    // block wrapped round the tower, and a great keel under it tapers from the tower out along its underside; a big
    // dark mass at mid-distance, as #49 has on its right
    {
        let a = at_ + 0.55;
        let w = 62.0;
        let ly = 30.0;
        let root = tw + 9.0;
        b.lathe(
            rect(tw - 0.5, root, ly - 14.0, ly + 7.0, 0.5),
            Kind::Dark,
            o3,
            Some(arc(a, 1.5)),
        );
        let mut y = ly - 12.0;
        while y < ly + 6.0 {
            b.lathe_t(
                rect(root - 0.05, root + 0.08, y - 0.5, y, 0.005),
                Kind::Glow,
                o3,
                Some(arc(a, 1.2)),
                0.6,
            );
            y += 4.5;
        }
        let cr = root - 6.0 + w / 2.0;
        let hl = b.hull(HullSpec {
            x: a.cos() * cr,
            y: ly,
            z: a.sin() * cr,
            yaw: -a,
            w,
            d: 30.0,
            shape: Shape::Drop,
            dark: true,
            decks: 2,
            top: true,
            keel: false,
            blds: true,
        });
        // held by three thin dark blades under it, deep at the tower and tapering sharp out along its underside,
        // their roots in the block, polished along their lower edges
        let kl = w * 0.4;
        let kc = tw + kl * 0.75;
        for v in [-7.0, 0.0, 7.0] {
            let deep = if v == 0.0 { 9.0 } else { 6.0 };
            // its top hidden inside the deck's floors
            let cy = hl.top - 0.3 - deep;
            let p = [a.cos() * kc - a.sin() * v, cy, a.sin() * kc + a.cos() * v];
            b.put(Shape::Fin, p, [kl, deep, 0.35], Kind::Dark, -a, 0.0, 1.0);
            b.put(
                Shape::Fin,
                [p[0], p[1] - 0.04, p[2]],
                [kl + 0.1, deep + 0.04, 0.12],
                Kind::Blade,
                -a,
                0.0,
                1.0,
            );
        }
    }

    // the balcony beside the bridge stands on a dark pylon down to the district's lower step, and is held by two dark
    // brackets from the bridge's keel
    {
        let bb = h.terrace - 26.0;
        let p = [dirv[0] * bb - dirv[1] * 7.5, dirv[1] * bb + dirv[0] * 7.5];
        b.rod([p[0], -80.0, p[1]], [p[0], -5.5, p[1]], 1.4, Kind::Dark, 1.0);
        // a capital flaring out under the slab, polished
        b.put(
            Shape::Cone,
            [p[0], -5.4, p[1]],
            [3.4, 1.0, 3.4],
            Kind::Blade,
            0.0,
            PI,
            1.0,
        );
        b.put(
            Shape::Cyl,
            [p[0], -4.55, p[1]],
            [3.5, 0.08, 3.5],
            Kind::Dark,
            0.0,
            0.0,
            1.0,
        );
        for k in 0..4 {
            let t = k as f64 * PI / 2.0 + 0.4;
            b.rod(
                [p[0] + t.cos() * 1.45, -80.0, p[1] + t.sin() * 1.45],
                [p[0] + t.cos() * 1.45, -6.2, p[1] + t.sin() * 1.45],
                0.06,
                Kind::Blade,
                1.0,
            );
        }
        for y in [-20.0, -40.0, -60.0] {
            b.lathe_t(
                rect(1.36, 1.5, y - 0.05, y + 0.05, 0.005),
                Kind::Glow,
                [p[0], 0.0, p[1]],
                None,
                0.6,
            );
        }
    }
    // the balcony beside the bridge is held by two dark brackets from the bridge's keel, under its deck
    {
        let bb = h.terrace - 26.0;
        let side = [-dirv[1], dirv[0]];
        for s in [-1.0, 1.0] {
            let u = bb + s * 2.4;
            let v = 4.2;
            b.put(
                Shape::Box,
                [dirv[0] * u + side[0] * v, -4.0, dirv[1] * u + side[1] * v],
                [0.5, 0.7, 3.2],
                Kind::Dark,
                -at_,
                0.0,
                1.0,
            );
            b.put(
                Shape::Box,
                [dirv[0] * u + side[0] * v, -3.32, dirv[1] * u + side[1] * v],
                [0.52, 0.02, 3.22],
                Kind::Blade,
                -at_,
                0.0,
                1.0,
            );
        }
    }

    // the curved pane of glass standing on the ring round the tower, away from the bridge, with polished mullions
    {
        let rad = h.ring[1] - 0.35;
        let sp = 2.4;
        let a0 = at_ + PI - sp / 2.0;
        b.lathe(vec![[rad, 0.0], [rad, 14.0]], Kind::Glass, o3, Some(arc(at_ + PI, sp)));
        b.lathe(
            rect(rad - 0.25, rad + 0.25, 14.0, 14.4, 0.05),
            Kind::Dark,
            o3,
            Some(arc(at_ + PI, sp)),
        );
        let m = ((sp * rad) / 3.0).ceil() as i64;
        for k in 0..=m {
            let a = a0 + (k as f64 * sp) / m as f64;
            b.rod(polar(rad, a, 0.0), polar(rad, a, 14.0), 0.06, Kind::Blade, 1.0);
        }
    }

    // the walkways: a dark base a few centimetres under the solids' tops (the view draws it from solids()), and on it
    // thin khaki plates laid in strips with staggered joints, flush with the tops, so every floor is made of many
    // small sharp-edged plates with fine dark joints; on them fine polished lines, channels with a thread of light,
    // edge bands with small lights, lines of light along their edges and thin round railings (none of it collides).
    // The ring round the tower is one turned piece, plated the same way round it.
    let [r0, r1] = h.ring;
    let mid = (r0 + r1) / 2.0;
    b.lathe(rect(r0, r1, -0.8, -FLUSH, 0.06), Kind::Walk, o3, None);
    b.lathe(rect(r0 - 0.4, r1 + 0.4, -2.2, -0.8, 0.2), Kind::Dark, o3, None);
    b.band(r0 + 0.5, 0.9, -FLUSH, 0.004, Kind::Shade, o3);
    b.band(r1 - 0.5, 0.9, -FLUSH, 0.004, Kind::Shade, o3);
    b.band(mid, 0.4, -FLUSH, 0.002, Kind::Dark, o3);
    b.band(mid, 0.03, -FLUSH, 0.006, Kind::Glow, o3);
    for (lo, hi) in [(r0 + 1.0, mid - 0.25), (mid + 0.25, r1 - 1.0)] {
        // two rows of plates round each lane, of mixed lengths
        let rows = if b.rnd() < 0.5 { [0.4, 0.6] } else { [0.6, 0.4] };
        let mut r = lo;
        for f in rows {
            let sw = (hi - lo) * f;
            let rr = r + sw / 2.0;
            let mut a = b.R(0.0, 1.0);
            let end = a + 2.0 * PI;
            while a < end - 0.01 {
                let l = [1.2, 1.6, 2.4, 3.2][(b.rnd() * 4.0) as usize % 4] / rr;
                let l = l.min(end - a);
                let t = b.R(0.92, 1.07);
                let m = a + l / 2.0;
                b.put(
                    Shape::Tile,
                    polar(rr, m, -FLUSH / 2.0),
                    [rr * l / 2.0 - 0.012, FLUSH / 2.0, sw / 2.0 - 0.012],
                    Kind::Deck,
                    -m - PI / 2.0,
                    0.0,
                    t,
                );
                a += l;
            }
            r += sw;
        }
        b.band(lo + 0.02, 0.015, 0.0, 0.004, Kind::Blade, o3);
    }
    for k in 0..64 {
        let a = (k as f64 * 2.0 * PI) / 64.0;
        if near(a, at_) < 0.06 || k % 2 == 0 {
            continue;
        }
        for rr in [r0 + 0.5, r1 - 0.5] {
            b.put(
                Shape::Box,
                polar(rr, a, 0.006),
                [0.1, 0.006, 0.04],
                Kind::Glow,
                -a,
                0.0,
                0.8,
            );
        }
    }
    let gap = 2.6 / r1;
    let rails = |b: &mut Build, rr: f64, opening: bool| {
        let o = if opening {
            Some(arc(at_ + PI, 2.0 * PI - 2.0 * gap))
        } else {
            None
        };
        b.lathe(rect(rr - 0.05, rr + 0.05, 1.05, 1.15, 0.02), Kind::Blade, o3, o);
        b.lathe(rect(rr - 0.03, rr + 0.03, 0.5, 0.56, 0.01), Kind::Dark, o3, o);
        b.lathe(vec![[rr, 0.05], [rr, 1.0]], Kind::Glass, o3, o);
        let m = js_round((2.0 * PI * rr) / 3.0) as i64;
        for k in 0..m {
            let a = at_ + gap + ((k as f64 + 0.5) * (2.0 * PI - if opening { 2.0 * gap } else { 0.0 })) / m as f64;
            b.rod(polar(rr, a, 0.0), polar(rr, a, 1.1), 0.045, Kind::Dark, 1.0);
        }
    };
    rails(&mut b, r0 + 0.3, false);
    rails(&mut b, r1 - 0.3, true);

    for sol in solids_of(h) {
        if sol.kind == "step" {
            // a step: one khaki plate on top, flush, a polished lip round it, a line of light along each side
            let [hx, hy, hz] = sol.h;
            let top = sol.c[1] + hy;
            let yaw = 2.0 * sol.q[1].atan2(sol.q[3]);
            let (c, sn) = (yaw.cos(), yaw.sin());
            let sc = sol.c;
            let at = move |u: f64, v: f64, hh: f64| [sc[0] + u * c + v * sn, hh, sc[2] - u * sn + v * c];
            b.put(
                Shape::Tile,
                at(0.0, 0.0, top - FLUSH / 2.0),
                [hx - 0.08, FLUSH / 2.0, hz - 0.08],
                Kind::Deck,
                yaw,
                0.0,
                1.0,
            );
            b.put(
                Shape::Box,
                at(0.0, 0.0, top - FLUSH / 2.0 - 0.002),
                [hx, FLUSH / 2.0 - 0.001, hz],
                Kind::Blade,
                yaw,
                0.0,
                1.0,
            );
            for side in [-1.0, 1.0] {
                b.put(
                    Shape::Box,
                    at(side * (hx + 0.012), 0.0, top - 0.15),
                    [0.006, 0.012, hz - 0.1],
                    Kind::Glow,
                    yaw,
                    0.0,
                    0.7,
                );
                b.put(
                    Shape::Box,
                    at(0.0, side * (hz + 0.012), top - 0.15),
                    [hx - 0.1, 0.012, 0.006],
                    Kind::Glow,
                    yaw,
                    0.0,
                    0.7,
                );
            }
            continue;
        }
        if !["terrace", "bridge", "balcony", "pier"].contains(&sol.kind) {
            continue;
        }
        let [hx, _, hz] = sol.h;
        let top = sol.c[1] + sol.h[1];
        let yaw = 2.0 * sol.q[1].atan2(sol.q[3]);
        let (c, sn) = (yaw.cos(), yaw.sin());
        let sc = sol.c;
        let at = move |u: f64, v: f64, hh: f64| [sc[0] + u * c + v * sn, hh, sc[2] - u * sn + v * c];
        // a flat inlay from the base up to just above the plates (lift raises it a little more)
        let flat = |b: &mut Build, u: f64, v: f64, hu: f64, hv: f64, kind: Kind, tone: f64, lift: f64| {
            let y0 = top - FLUSH;
            let y1 = top + 0.006 + lift;
            b.put(
                Shape::Box,
                at(u, v, (y0 + y1) / 2.0),
                [hu, (y1 - y0) / 2.0, hv],
                kind,
                yaw,
                0.0,
                tone,
            )
        };
        if sol.kind != "terrace" {
            // lanes along the deck's length, a channel with a thread of light down the middle, edge bands with small
            // lights, and the plates between
            let (lanes, sw): (&[f64], f64) = match sol.kind {
                "pier" => (&[-4.5, -2.0, 2.0, 4.5], 1.0),
                "bridge" => (&[-0.9, 0.9], 0.5),
                _ => (&[-1.6, 1.6], 0.8),
            };
            flat(&mut b, 0.0, 0.0, hx - 0.3, 0.22, Kind::Dark, 1.0, -0.004);
            flat(&mut b, 0.0, 0.0, hx - 0.3, 0.02, Kind::Glow, 0.5, 0.0);
            for &v in lanes {
                flat(&mut b, 0.0, v, hx - 0.3, 0.01, Kind::Blade, 1.0, 0.0);
            }
            for side in [-1.0, 1.0] {
                flat(&mut b, 0.0, side * (hz - 0.22), hx - 0.05, 0.2, Kind::Shade, 1.0, 0.0);
                let mut u = -hx + 1.0;
                while u < hx - 0.5 {
                    flat(&mut b, u, side * (hz - 0.22), 0.12, 0.04, Kind::Glow, 0.8, 0.003);
                    u += 2.0;
                }
                let (v0, v1) = if side < 0.0 {
                    (-hz + 0.44, -0.24)
                } else {
                    (0.24, hz - 0.44)
                };
                b.tiles(&at, yaw, top, -hx + 0.3, hx - 0.3, v0, v1, sw, 0.0);
            }
        } else {
            // the terrace: a border band, plates inside it, a fine square, and a round emblem: rings of polished
            // metal and light with fine spokes between them
            for side in [-1.0, 1.0] {
                flat(&mut b, 0.0, side * (hz - 0.6), hx, 0.6, Kind::Shade, 1.0, 0.0);
                flat(&mut b, side * (hx - 0.6), 0.0, 0.6, hz - 1.2, Kind::Shade, 1.0, 0.0);
                flat(&mut b, 0.0, side * (hz - 1.5), hx - 1.5, 0.01, Kind::Blade, 1.0, 0.0);
                flat(&mut b, side * (hx - 1.5), 0.0, 0.01, hz - 1.5, Kind::Blade, 1.0, 0.0);
                for s2 in [-1.0, 1.0] {
                    flat(
                        &mut b,
                        side * (hx - 0.6),
                        s2 * (hz - 0.6),
                        0.18,
                        0.18,
                        Kind::Glow,
                        0.8,
                        0.003,
                    );
                }
                let mut u = -hx + 2.0;
                let mut k = 0;
                while u < hx - 1.5 {
                    if k % 2 == 0 {
                        flat(&mut b, u, side * (hz - 0.6), 0.1, 0.03, Kind::Glow, 0.6, 0.003);
                    } else {
                        // a vent grille in the band, fine slats across it
                        flat(&mut b, u, side * (hz - 0.6), 0.4, 0.28, Kind::Dark, 1.0, 0.001);
                        for j in 0..6 {
                            let su = -0.35 + j as f64 * 0.14;
                            flat(&mut b, u + su, side * (hz - 0.6), 0.015, 0.25, Kind::Blade, 1.0, 0.003);
                        }
                    }
                    u += 1.5;
                    k += 1;
                }
            }
            b.tiles(&at, yaw, top, -hx + 1.2, hx - 1.2, -hz + 1.2, hz - 1.2, 0.7, 4.5);
            let ctr = at(0.0, 0.0, 0.0);
            // a compact round emblem where the fighter starts, on its own round plate so its rings never cross the
            // plates' seams: rings of polished metal, a dark ring with a thread of light, fine spokes, small lights
            b.lathe(rect(0.0, 4.6, top - FLUSH, top + 0.003, 0.002), Kind::Deck, ctr, None);
            for (rr, w, k) in [
                (1.0, 0.03, Kind::Blade),
                (1.9, 0.05, Kind::Blade),
                (2.6, 0.03, Kind::Blade),
                (3.5, 0.45, Kind::Dark),
                (4.3, 0.04, Kind::Blade),
                (4.55, 0.12, Kind::Shade),
            ] {
                b.band(rr, w, top - FLUSH, top + 0.008, k, ctr);
            }
            b.band(3.5, 0.012, top - FLUSH, top + 0.01, Kind::Glow, ctr);
            for k in 0..32 {
                let t = (k as f64 * PI) / 16.0;
                if k % 2 == 0 {
                    b.hair(
                        at(t.cos() * 1.95, t.sin() * 1.95, top),
                        at(t.cos() * 2.6, t.sin() * 2.6, top),
                        0.012,
                        Kind::Blade,
                        1.0,
                    );
                }
                if k % 4 == 0 {
                    b.hair(
                        at(t.cos() * 1.0, t.sin() * 1.0, top),
                        at(t.cos() * 1.9, t.sin() * 1.9, top),
                        0.012,
                        Kind::Blade,
                        1.0,
                    );
                }
                if k % 4 == 2 {
                    b.put(
                        Shape::Box,
                        at(t.cos() * 4.3, t.sin() * 4.3, top + 0.012),
                        [0.05, 0.006, 0.05],
                        Kind::Glow,
                        yaw - t,
                        0.0,
                        0.7,
                    );
                }
            }
        }
        // along each side a fascia of panels with fine gaps, a line of light along it, a polished lip on top; a keel
        // underneath
        let deep = 2.0 * sol.h[1];
        for side in [-1.0, 1.0] {
            let n = (2.0 * hx / 1.2).round().max(1.0) as i64;
            let pl = 2.0 * hx / n as f64;
            for k in 0..n {
                let u = -hx + (k as f64 + 0.5) * pl;
                let t = b.R(0.9, 1.1);
                b.put(
                    Shape::Box,
                    at(u, side * (hz + 0.015), top - deep / 2.0 - 0.02),
                    [pl / 2.0 - 0.012, deep / 2.0 - 0.06, 0.015],
                    Kind::Shade,
                    yaw,
                    0.0,
                    t,
                );
                if k % 3 == 1 {
                    b.put(
                        Shape::Box,
                        at(u, side * (hz + 0.032), top - deep + 0.18),
                        [0.04, 0.025, 0.006],
                        Kind::Glow,
                        yaw,
                        0.0,
                        0.7,
                    );
                }
            }
            b.put(
                Shape::Box,
                at(0.0, side * (hz + 0.045), top - 0.2),
                [hx, 0.015, 0.012],
                Kind::Glow,
                yaw,
                0.0,
                0.8,
            );
            b.put(
                Shape::Box,
                at(0.0, side * (hz + 0.03), top - 0.02),
                [hx + 0.02, 0.02, 0.03],
                Kind::Blade,
                yaw,
                0.0,
                1.0,
            );
            if sol.kind == "balcony" || sol.kind == "terrace" {
                b.put(
                    Shape::Box,
                    at(side * (hx + 0.02), 0.0, top - 0.2),
                    [0.03, 0.04, hz],
                    Kind::Glow,
                    yaw,
                    0.0,
                    0.8,
                );
            }
        }
        if sol.kind == "balcony" {
            // a flat dark slab under it, a polished lip round its foot
            let sb = top - 2.0 * sol.h[1];
            b.put(
                Shape::Box,
                at(0.0, 0.0, sb - 0.6),
                [hx + 0.3, 0.6, hz + 0.3],
                Kind::Dark,
                yaw,
                0.0,
                1.0,
            );
            b.put(
                Shape::Box,
                at(0.0, 0.0, sb - 1.17),
                [hx + 0.36, 0.03, hz + 0.36],
                Kind::Blade,
                yaw,
                0.0,
                1.0,
            );
        } else if sol.kind != "pier" {
            let kd = match sol.kind {
                "terrace" => 6.0,
                "bridge" => 3.0,
                _ => 4.0,
            };
            b.put(
                Shape::Keel,
                at(0.0, 0.0, top - 2.0 * sol.h[1] - kd / 2.0),
                [hx + 2.0, kd / 2.0, hz + 0.6],
                Kind::Dark,
                yaw,
                0.0,
                1.0,
            );
        }
        // railings: along both sides of the bridge (with an opening where you step down to the balcony), the pier's
        // sides and its end at the wall, the terrace's two sides
        let rail = |b: &mut Build, u0: f64, u1: f64, v: f64, across: bool| {
            let p = |u: f64, hh: f64| if across { at(v, u, hh) } else { at(u, v, hh) };
            let len = u1 - u0;
            let mid = p((u0 + u1) / 2.0, 0.0);
            let flat = |b: &mut Build, y: f64, hy: f64, hv: f64, kind: Kind, tone: f64| {
                let hs = if across {
                    [hv, hy, len / 2.0]
                } else {
                    [len / 2.0, hy, hv]
                };
                b.put(Shape::Box, [mid[0], y, mid[2]], hs, kind, yaw, 0.0, tone);
            };
            // a flat polished cap over the round rail, a second fine rail, a kick plate with a thread of light
            b.rod(p(u0, top + 1.1), p(u1, top + 1.1), 0.05, Kind::Blade, 1.0);
            flat(b, top + 1.16, 0.01, 0.07, Kind::Shade, 1.0);
            b.rod(p(u0, top + 0.55), p(u1, top + 0.55), 0.03, Kind::Dark, 1.0);
            b.rod(p(u0, top + 0.82), p(u1, top + 0.82), 0.015, Kind::Blade, 1.0);
            flat(b, top + 0.09, 0.09, 0.012, Kind::Shade, 1.0);
            flat(b, top + 0.19, 0.006, 0.016, Kind::Glow, 0.5);
            let m = js_round(len / 3.0).max(1.0) as i64;
            for k in 0..=m {
                let u = u0 + (k as f64 * len) / m as f64;
                b.rod(p(u, top), p(u, top + 1.1), 0.045, Kind::Dark, 1.0);
                b.put(
                    Shape::Box,
                    p(u, top + 0.012),
                    [0.08, 0.012, 0.08],
                    Kind::Blade,
                    yaw,
                    0.0,
                    1.0,
                );
                b.put(
                    Shape::Box,
                    p(u, top + 1.175),
                    [0.05, 0.008, 0.05],
                    Kind::Glow,
                    yaw,
                    0.0,
                    0.6,
                );
            }
            let hs = if across {
                [0.02, 0.48, len / 2.0]
            } else {
                [len / 2.0, 0.48, 0.02]
            };
            b.put(
                Shape::Box,
                p((u0 + u1) / 2.0, top + 0.52),
                hs,
                Kind::Glass,
                yaw,
                0.0,
                1.0,
            );
        };
        if sol.kind == "bridge" {
            // the balcony lies on the bridge's +z side (solids()), 26 m in from the terrace
            let bb = h.terrace - 26.0 - (h.ring[1] - 1.0 + h.terrace - 8.0) / 2.0;
            rail(&mut b, -hx + 0.5, hx - 0.5, -(hz - 0.1), false);
            rail(&mut b, -hx + 0.5, bb - 6.0, hz - 0.1, false);
            rail(&mut b, bb + 2.0, hx - 0.5, hz - 0.1, false);
        }
        if sol.kind == "terrace" {
            rail(&mut b, -hx + 0.2, hx - 0.2, hz - 0.1, false);
            rail(&mut b, -hx + 0.2, hx - 0.2, -(hz - 0.1), false);
        }
        if sol.kind == "pier" {
            rail(&mut b, -hx + 0.2, hx - 0.2, hz - 0.1, false);
            rail(&mut b, -hx + 0.2, hx - 0.2, -(hz - 0.1), false);
            rail(&mut b, -hz + 0.2, hz - 0.2, hx - 0.1, true);
        }
    }

    // light falling through the roof's opening: a few shafts, of different widths, slants and strengths
    let mut shafts = Vec::new();
    for k in 0..5 {
        // three cross the view from the start terrace to the tower, one either side and one well off to the left; two
        // fall elsewhere
        let a = match k {
            0 => at_ + b.R(0.25, 0.4),
            1 => at_ - b.R(0.3, 0.45),
            2 => at_ + b.R(0.7, 0.9),
            _ => b.R(0.0, 2.0 * PI),
        };
        let rad = b.R(45.0, 85.0);
        let len = b.R(230.0, 300.0);
        let tilt_a = b.R(0.06, 0.18);
        let wide = b.R(1.2, 3.0);
        let hx = wide * b.R(0.7, 1.0);
        let hz = wide * b.R(0.5, 1.0);
        let yaw = b.R(0.0, PI);
        let alpha = b.R(0.08, 0.12);
        shafts.push(Shaft {
            c: [a.cos() * rad, h.roof - len / 2.0 + 6.0, a.sin() * rad],
            h: [hx, len / 2.0, hz],
            q: turn(yaw, tilt_a),
            alpha,
        });
    }

    // drones drifting on slow circles
    let mut drones = Vec::new();
    for _ in 0..30 {
        let rad = b.R(30.0, h.r - 20.0);
        let y = b.R(-100.0, 60.0);
        let a = b.R(0.0, 2.0 * PI);
        let speed = b.R(0.01, 0.04) * if b.rnd() < 0.5 { -1.0 } else { 1.0 };
        let bob = b.R(0.0, 6.0);
        let size = b.R(0.7, 1.6);
        drones.push(Drone {
            rad,
            y,
            a,
            speed,
            bob,
            size,
        });
    }
    // where the hall's reflections are seen from: open air above the bridge, halfway to the tower
    let eye = [dirv[0] * 80.0, 12.0, dirv[1] * 80.0];
    HallScene {
        boxes: b.boxes,
        lathes: b.lathes,
        shafts,
        drones,
        eye,
    }
}
