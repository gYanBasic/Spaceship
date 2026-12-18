//! The great hall (src/hall.js): a look test, not a level. A vast round hall after reference #49 (a giant, airy machine
//! space with detail at every distance), at the size of a whole faction's area: a dark tower on a stepped district in
//! the middle, structures growing out of the outer wall with thin bridges to the tower, giant rings on spokes, drones,
//! light falling through an opening in the roof, all fading into haze. The fighter walks a pier out of the wall, a
//! terrace at its end, a bridge and a ring round the tower; everything else is scenery (drawn, never collided).
//! Pure data, seeded, so the page draws the same hall every time and another engine could read it.

use super::deep::turn;
use super::{Solid, Start};
use std::f64::consts::PI;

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
}

impl Shape {
    pub const ALL: [Shape; 7] = [
        Shape::Box,
        Shape::Cyl,
        Shape::Cone,
        Shape::Lens,
        Shape::Drop,
        Shape::Keel,
        Shape::Prow,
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

/// Math.round as JS has it: halves go up.
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// What a hull gives back: the top of its deck, the height of its underside, and its frame (centre and turn).
struct HullOut {
    top: f64,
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
        self.lathes.push(Lathe {
            pts,
            kind,
            c,
            q: [0.0, 0.0, 0.0, 1.0],
            s: [1.0, 1.0, 1.0],
            arc,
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

    /// A hull: a deck, several decks under it with dark recesses and lines of light between, polished fins, a keel,
    /// and sleek buildings on top. Local +x is its bow. Gives back the height of its underside.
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
        } = o;
        let th = self.R(1.2, 2.6);
        let (c, s) = (yaw.cos(), yaw.sin());
        let at = |u: f64, v: f64, h: f64| [x + u * c + v * s, h, z - u * s + v * c];
        let mk = if dark { Kind::Dark } else { Kind::Struct };
        let sk = if dark { Kind::Hull } else { Kind::Shade };
        let t = self.R(0.85, 1.05);
        self.put(shape, [x, y, z], [w / 2.0, th / 2.0, d / 2.0], mk, yaw, 0.0, t);
        if top {
            let t = self.R(0.85, 1.05);
            self.put(
                shape,
                [x, y + th / 2.0 + 0.12, z],
                [w / 2.0 - 0.6, 0.12, d / 2.0 - 0.6],
                Kind::Deck,
                yaw,
                0.0,
                t,
            );
        }
        let k = if self.rnd() < 0.15 { Kind::Green } else { Kind::Glow };
        self.put(
            shape,
            [x, y + th / 2.0 - 0.4, z],
            [w / 2.0 + 0.05, 0.05, d / 2.0 + 0.05],
            k,
            yaw,
            0.0,
            0.7,
        );
        let mut bot = y - th / 2.0;
        for k in 1..=decks {
            let gap = self.R(1.2, 2.2);
            let dt = self.R(1.4, 2.6);
            let shrink = 1.0 - k as f64 * self.R(0.03, 0.07);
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
            let t = self.R(0.5, 0.9);
            self.put(
                shape,
                at(0.0, 0.0, bot - gap / 2.0),
                [hw - 1.15, 0.07, hd - 0.75],
                Kind::Glow,
                yaw,
                0.0,
                t,
            );
            bot -= gap;
            let t = self.R(0.85, 1.05);
            let kd = if k % 2 == 1 { sk } else { mk };
            self.put(shape, at(0.0, 0.0, bot - dt / 2.0), [hw, dt / 2.0, hd], kd, yaw, 0.0, t);
            bot -= dt;
        }
        // the loop's limit is drawn again before every turn, as the JS's loop condition is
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
                [span / 2.0, 0.07, reach / 2.0 + 2.0],
                Kind::Blade,
                yaw,
                0.0,
                1.0,
            );
            b += 1;
        }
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
        if top {
            let mut b = 0;
            loop {
                if (b as f64) >= self.R(0.0, 4.0).floor() {
                    break;
                }
                let bw = self.R(2.0, (9.0f64).min(w / 3.0));
                let bd = self.R(1.5, (5.0f64).min(d / 2.5));
                let bh = self.R(2.0, 12.0);
                let u = self.R(-w / 5.0, w / 4.0);
                let v = self.R(-d / 6.0, d / 6.0);
                let base = y + th / 2.0 + 0.25;
                let bs = if self.rnd() < 0.4 {
                    Shape::Cyl
                } else if self.rnd() < 0.5 {
                    Shape::Drop
                } else {
                    Shape::Lens
                };
                let k = if self.rnd() < 0.3 { Kind::Shade } else { Kind::Struct };
                let t = self.R(0.9, 1.1);
                self.put(
                    bs,
                    at(u, v, base + bh / 2.0),
                    [bw / 2.0, bh / 2.0, bd / 2.0],
                    k,
                    yaw,
                    0.0,
                    t,
                );
                let mut l = 0;
                loop {
                    if (l as f64) >= self.R(1.0, 4.0).floor() {
                        break;
                    }
                    let hh = self.R(0.8, bh - 0.4);
                    let t = self.R(0.5, 0.9);
                    self.put(
                        bs,
                        at(u, v, base + hh),
                        [bw / 2.0 + 0.03, 0.05, bd / 2.0 + 0.03],
                        Kind::Glow,
                        yaw,
                        0.0,
                        t,
                    );
                    l += 1;
                }
                if bs != Shape::Cyl {
                    self.put(
                        Shape::Keel,
                        at(u, v, base + bh + 0.8),
                        [bw / 2.0, 0.8, bd / 2.0],
                        Kind::Shade,
                        yaw,
                        PI,
                        1.0,
                    );
                }
                b += 1;
            }
        }
        HullOut {
            top: y + th / 2.0 + 0.24,
            bot,
        }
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
    // great ribs following the sweep, round beams up the wall and across the roof, each with a thin polished line
    // beside it; ledges round the wall, each with a line of light under it and short slots of light above it
    let rib = inset(&wall, 2.4);
    let line = inset(&wall, 4.2);
    for k in 0..28 {
        let a = (k as f64 * 2.0 * PI) / 28.0;
        for i in 4..rib.len() - 3 {
            let t = b.R(0.9, 1.1);
            b.rod(
                polar(rib[i][0], a, rib[i][1]),
                polar(rib[i + 1][0], a, rib[i + 1][1]),
                1.1,
                Kind::Dark,
                t,
            );
            b.rod(
                polar(line[i][0], a, line[i][1]),
                polar(line[i + 1][0], a, line[i + 1][1]),
                0.16,
                Kind::Blade,
                1.0,
            );
        }
    }
    let ledges = [-120.0, -70.0, -25.0, 20.0, 65.0];
    for y in ledges {
        b.lathe(rect(h.r - 3.5, h.r + 0.5, y - 0.8, y, 0.25), Kind::Shade, o3, None);
        b.lathe(
            rect(h.r - 3.55, h.r - 3.4, y - 1.05, y - 0.9, 0.02),
            Kind::Glow,
            o3,
            None,
        );
    }
    for k in 0..70 {
        let a = b.R(0.0, 2.0 * PI);
        let y = ledges[k % 5] + b.R(1.5, 4.0);
        let len = b.R(0.8, 3.0);
        let t = b.R(0.6, 1.1);
        b.put(
            Shape::Box,
            polar(h.r - 0.1, a, y),
            [len, 0.12, 0.15],
            Kind::Glow,
            -a - PI / 2.0,
            0.0,
            t,
        );
    }

    // the tower: one dark turned form, two collars that taper long and sharp underneath, polished ribs, belts of light;
    // it rises on through the roof's opening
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
    for y in [-100.0, -30.0, 9.0, 40.0, 110.0] {
        b.lathe(
            rect(tw - 0.1, tw + 0.22, y - 0.25, y + 0.25, 0.03),
            Kind::Glow,
            o3,
            None,
        );
    }
    for [y, ro] in [[-60.0, 34.0], [72.0, 30.0]] {
        b.lathe(
            rect(ro - 0.05, ro + 0.05, y - 0.15, y + 0.15, 0.01),
            Kind::Glow,
            o3,
            None,
        );
    }
    // great blades standing out from the tower, thin, polished and sharp
    for _ in 0..7 {
        let a = b.R(0.0, 2.0 * PI);
        let len = b.R(10.0, 26.0);
        let hgt = b.R(18.0, 60.0);
        let y = b.R(30.0, 120.0);
        b.put(
            Shape::Prow,
            polar(tw + len / 2.0, a, y),
            [len / 2.0, hgt / 2.0, 0.14],
            Kind::Blade,
            -a,
            0.0,
            1.0,
        );
    }

    // the tower's foot: a stepped district below the bridge, each step a ring of deck with buildings on it, lines of
    // light along its edges, and slender pylons up to the bridge
    let steps = [[tw, 38.0, -26.0], [38.0, 66.0, -34.0], [66.0, 98.0, -46.0]];
    let mut foot = vec![[tw, -130.0]];
    foot.push([60.0, -95.0]);
    foot.push([100.0, -64.0]);
    for i in (0..steps.len()).rev() {
        let [r0, r1, y] = steps[i];
        foot.push([r1, y - 1.5]);
        foot.push([r1 - 0.4, y]);
        foot.push([r0 + 0.4, y]);
    }
    foot.push([tw, -24.0]);
    b.lathe(foot, Kind::Dark, o3, None);
    for [r0, r1, y] in steps {
        b.lathe(rect(r0 + 0.6, r1 - 0.6, y, y + 0.12, 0.03), Kind::Deck, o3, None);
        b.lathe(
            rect(r1 - 0.05, r1 + 0.02, y - 0.9, y - 0.75, 0.01),
            Kind::Glow,
            o3,
            None,
        );
        b.inlay(r1 - 1.4, 0.05, y + 0.12, Kind::Blade, o3);
        for _ in 0..js_round(r1 * 0.55) as i64 {
            let a = b.R(0.0, 2.0 * PI);
            let rad = b.R(r0 + 3.0, r1 - 3.0);
            let bw = b.R(2.0, 7.0);
            let bh = b.R(2.0, 14.0);
            let bs = if b.rnd() < 0.5 { Shape::Cyl } else { Shape::Drop };
            let yaw = -a + b.R(-0.3, 0.3);
            let c = polar(rad, a, y + 0.12 + bh / 2.0);
            if near(a, at_) < 0.12 && bh > 10.0 {
                continue;
            }
            let dz = (bw / 2.0) * b.R(0.5, 1.0);
            let k = if b.rnd() < 0.4 { Kind::Shade } else { Kind::Struct };
            let t = b.R(0.85, 1.1);
            b.put(bs, c, [bw / 2.0, bh / 2.0, dz], k, yaw, 0.0, t);
            let mut l = 0;
            loop {
                if (l as f64) >= b.R(1.0, 4.0).floor() {
                    break;
                }
                let hh = b.R(0.8, bh);
                let t = b.R(0.4, 0.8);
                b.put(
                    bs,
                    [c[0], y + hh, c[2]],
                    [bw / 2.0 + 0.03, 0.04, (bw / 2.0) * 0.75 + 0.03],
                    Kind::Glow,
                    yaw,
                    0.0,
                    t,
                );
                l += 1;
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

    // giant rings round the tower, each hung on thin spokes, with a line of light round the inside
    for (rad, y, to_wall) in [(55.0, 9.0, false), (110.0, -18.0, false), (175.0, 40.0, true)] {
        let c = [0.0, y, 0.0];
        b.lathe(rect(rad, rad + 1.4, -0.4, 0.4, 0.12), Kind::Shade, c, None);
        b.lathe(rect(rad - 0.04, rad, -0.06, 0.06, 0.01), Kind::Glow, c, None);
        let n = if to_wall { 12 } else { 6 };
        let a0 = b.R(0.0, 1.0);
        for k in 0..n {
            let a = a0 + (k as f64 * 2.0 * PI) / n as f64;
            let (from, to) = if to_wall { (rad + 1.4, h.r - 1.0) } else { (tw, rad) };
            b.put(
                Shape::Box,
                polar((from + to) / 2.0, a, y),
                [(to - from) / 2.0, 0.25, 0.5],
                Kind::Dark,
                -a,
                0.0,
                1.0,
            );
            b.hair(polar(from, a, y + 0.25), polar(to, a, y + 0.25), 0.06, Kind::Glow, 0.5);
        }
    }

    // structures growing out of the outer wall: stacks of hulls, one above another, their round sterns in the wall and
    // their points towards the tower, each held on braces from the wall, a dark spine up the wall behind them. Now and
    // then a thin bridge runs from a hull's point to the tower, which has a landing there.
    let n = 18;
    for k in 0..n {
        let a = ((k as f64 + 0.5) * 2.0 * PI) / n as f64 + b.R(-0.06, 0.06);
        if near(a, at_) < 0.32 {
            continue;
        }
        let mut y = b.R(-150.0, -90.0);
        let mut levels = Vec::new();
        while y < 95.0 {
            levels.push(y);
            y += b.R(16.0, 48.0);
        }
        let lo = levels[0];
        let hi = levels[levels.len() - 1];
        let sw = b.R(6.0, 12.0);
        let t = b.R(0.8, 1.0);
        b.put(
            Shape::Drop,
            polar(h.r - 1.0, a, (lo + hi) / 2.0),
            [sw, (hi - lo) / 2.0 + 12.0, sw * 0.6],
            Kind::Dark,
            PI - a,
            0.0,
            t,
        );
        for l in 0..((hi - lo) / 5.0).floor() as i64 {
            let t = b.R(0.3, 0.8);
            b.put(
                Shape::Box,
                polar(h.r - 1.0 - sw * 0.6, a, lo + l as f64 * 5.0),
                [0.05, 0.08, sw * 0.4],
                Kind::Glow,
                -a,
                0.0,
                t,
            );
        }
        let mut bridged = false;
        for &ly in &levels {
            let w = b.R(26.0, 80.0);
            let d = b.R(14.0, 34.0);
            let cr = h.r - w / 2.0 + 4.0;
            let yaw = PI - a;
            let dark = b.rnd() < 0.55;
            let decks = b.R(1.0, 4.99).floor() as u32;
            let hl = b.hull(HullSpec {
                x: a.cos() * cr,
                y: ly,
                z: a.sin() * cr,
                yaw,
                w,
                d,
                shape: Shape::Drop,
                dark,
                decks,
                top: true,
                keel: true,
            });
            for side in [-1.0, 1.0] {
                let off = (side * d) / 3.0 / h.r;
                let drop = b.R(14.0, 26.0);
                b.rod(
                    polar(h.r - 1.0, a + off, hl.bot - drop),
                    polar(h.r - w * 0.55, a + off * 0.8, hl.bot + 0.5),
                    0.6,
                    Kind::Dark,
                    1.0,
                );
            }
            let tip = h.r - w + 4.0;
            if !bridged && ly > -80.0 && ly < 80.0 && b.rnd() < 0.35 && tip > 60.0 {
                bridged = true;
                b.span(polar(tip - 1.0, a, 0.0), polar(tw + 4.0, a, 0.0), hl.top);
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

    // the pier the terrace stands at the end of: out of the wall behind the camera, a hull under a walkable deck
    let pier = b.hull(HullSpec {
        x: dirv[0] * (h.r - 47.0),
        y: -1.9,
        z: dirv[1] * (h.r - 47.0),
        yaw: -at_ + PI,
        w: 100.0,
        d: 34.0,
        shape: Shape::Drop,
        dark: true,
        decks: 3,
        top: false,
        keel: true,
    });
    for side in [-1.0, 1.0] {
        let off = (side * 10.0) / h.r;
        b.rod(
            polar(h.r - 1.0, at_ + off, pier.bot - 30.0),
            polar(h.r - 60.0, at_ + off * 0.8, pier.bot + 0.5),
            0.8,
            Kind::Dark,
            1.0,
        );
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

    // the walkways: smooth decks with fine inlays (a channel with a thread of light, polished lines, edge bands with
    // small lights, joints, inset plates), lines of light along their edges and thin round railings (none of it
    // collides; the solids come from solids()). The ring round the tower is one turned piece.
    let [r0, r1] = h.ring;
    b.lathe(rect(r0, r1, -0.8, 0.0, 0.06), Kind::Walk, o3, None);
    b.lathe(rect(r0 - 0.4, r1 + 0.4, -2.2, -0.8, 0.2), Kind::Dark, o3, None);
    b.inlay(r0 + 0.55, 0.7, 0.0, Kind::Shade, o3);
    b.inlay(r1 - 0.55, 0.7, 0.0, Kind::Shade, o3);
    b.inlay(r0 + 1.2, 0.03, 0.0, Kind::Blade, o3);
    b.inlay(r1 - 1.2, 0.03, 0.0, Kind::Blade, o3);
    b.inlay((r0 + r1) / 2.0, 0.36, 0.0, Kind::Dark, o3);
    b.inlay((r0 + r1) / 2.0, 0.03, 0.002, Kind::Glow, o3);
    for k in 0..64 {
        let a = (k as f64 * 2.0 * PI) / 64.0;
        if near(a, at_) < 0.06 {
            continue;
        }
        b.hair(
            polar(r0 + 1.3, a, 0.003),
            polar((r0 + r1) / 2.0 - 0.25, a, 0.003),
            0.02,
            Kind::Dark,
            1.0,
        );
        b.hair(
            polar((r0 + r1) / 2.0 + 0.25, a, 0.003),
            polar(r1 - 1.3, a, 0.003),
            0.02,
            Kind::Dark,
            1.0,
        );
        if k % 2 == 1 {
            for rr in [r0 + 0.55, r1 - 0.55] {
                b.put(
                    Shape::Box,
                    polar(rr, a, 0.012),
                    [0.1, 0.01, 0.05],
                    Kind::Glow,
                    -a,
                    0.0,
                    0.8,
                );
            }
        }
    }
    for rr in [r0 + 0.5, r1 - 0.5] {
        b.lathe(rect(rr - 0.05, rr + 0.05, -0.02, 0.0, 0.01), Kind::Glow, o3, None);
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
        if !["terrace", "bridge", "balcony", "pier"].contains(&sol.kind) {
            continue;
        }
        let [hx, _, hz] = sol.h;
        let top = sol.c[1] + sol.h[1];
        let yaw = 2.0 * sol.q[1].atan2(sol.q[3]);
        let (c, sn) = (yaw.cos(), yaw.sin());
        let sc = sol.c;
        let at = move |u: f64, v: f64, hh: f64| [sc[0] + u * c + v * sn, hh, sc[2] - u * sn + v * c];
        let flat = |b: &mut Build, u: f64, v: f64, hu: f64, hv: f64, kind: Kind, tone: f64, lift: f64| {
            b.put(
                Shape::Box,
                at(u, v, top + 0.006 + lift),
                [hu, 0.006, hv],
                kind,
                yaw,
                0.0,
                tone,
            )
        };
        // fine inlays: lanes along the deck's length, a channel with a thread of light, joints across, inset plates
        if sol.kind != "terrace" {
            let lanes: &[f64] = match sol.kind {
                "pier" => &[-4.5, -2.0, 2.0, 4.5],
                "bridge" => &[-0.9, 0.9],
                _ => &[-1.6, 1.6],
            };
            let jl = if sol.kind == "pier" { 5.0 } else { 4.0 };
            flat(&mut b, 0.0, 0.0, hx - 0.3, 0.22, Kind::Dark, 1.0, 0.0);
            flat(&mut b, 0.0, 0.0, hx - 0.3, 0.025, Kind::Glow, 0.5, 0.002);
            for &v in lanes {
                flat(&mut b, 0.0, v, hx - 0.3, 0.012, Kind::Blade, 1.0, 0.0);
            }
            for side in [-1.0, 1.0] {
                flat(&mut b, 0.0, side * (hz - 0.22), hx - 0.1, 0.18, Kind::Shade, 1.0, 0.0);
                let mut u = -hx + 1.0;
                while u < hx - 0.5 {
                    flat(&mut b, u, side * (hz - 0.22), 0.12, 0.05, Kind::Glow, 0.8, 0.004);
                    u += 2.0;
                }
            }
            let mut u = -hx + jl;
            while u < hx - 1.0 {
                flat(&mut b, u, 0.0, 0.012, hz - 0.45, Kind::Dark, 1.0, 0.001);
                for v in [-1.0, 1.0] {
                    flat(
                        &mut b,
                        u + jl / 2.0,
                        v * (lanes[lanes.len() - 1] / 2.0 + 0.2),
                        0.32,
                        0.14,
                        Kind::Shade,
                        1.0,
                        0.001,
                    );
                }
                u += jl;
            }
        } else {
            // the terrace: a border band, a fine square inside it, and a round emblem: rings of polished metal and
            // light with fine spokes between them
            for side in [-1.0, 1.0] {
                flat(&mut b, 0.0, side * (hz - 0.6), hx, 0.6, Kind::Shade, 1.0, 0.0);
                flat(&mut b, side * (hx - 0.6), 0.0, 0.6, hz - 1.2, Kind::Shade, 1.0, 0.0);
                flat(&mut b, 0.0, side * (hz - 1.5), hx - 1.5, 0.012, Kind::Blade, 1.0, 0.0);
                flat(&mut b, side * (hx - 1.5), 0.0, 0.012, hz - 1.5, Kind::Blade, 1.0, 0.0);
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
            }
            let ctr = at(0.0, 0.0, 0.0);
            b.inlay(2.2, 0.05, top, Kind::Blade, ctr);
            b.inlay(3.0, 0.04, top, Kind::Blade, ctr);
            b.inlay(5.4, 0.5, top, Kind::Dark, ctr);
            b.inlay(5.4, 0.012, top + 0.002, Kind::Glow, ctr);
            b.inlay(7.2, 0.04, top, Kind::Blade, ctr);
            for k in 0..16 {
                let t = (k as f64 * PI) / 8.0;
                b.hair(
                    at(t.cos() * 3.1, t.sin() * 3.1, top),
                    at(t.cos() * 5.1, t.sin() * 5.1, top),
                    0.02,
                    Kind::Blade,
                    1.0,
                );
                b.hair(
                    at(t.cos() * 5.7, t.sin() * 5.7, top),
                    at(t.cos() * 7.1, t.sin() * 7.1, top),
                    0.02,
                    Kind::Dark,
                    1.0,
                );
            }
        }
        // a line of light round the edge, a keel underneath
        for side in [-1.0, 1.0] {
            b.put(
                Shape::Box,
                at(0.0, side * (hz + 0.02), top - 0.2),
                [hx, 0.05, 0.03],
                Kind::Glow,
                yaw,
                0.0,
                0.8,
            );
            if sol.kind == "balcony" {
                b.put(
                    Shape::Box,
                    at(side * (hx + 0.02), 0.0, top - 0.2),
                    [0.03, 0.05, hz],
                    Kind::Glow,
                    yaw,
                    0.0,
                    0.8,
                );
            }
        }
        if sol.kind != "pier" {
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
            b.rod(p(u0, top + 1.1), p(u1, top + 1.1), 0.05, Kind::Blade, 1.0);
            b.rod(p(u0, top + 0.55), p(u1, top + 0.55), 0.03, Kind::Dark, 1.0);
            let len = u1 - u0;
            let m = js_round(len / 3.0).max(1.0) as i64;
            for k in 0..=m {
                let u = u0 + (k as f64 * len) / m as f64;
                b.rod(p(u, top), p(u, top + 1.1), 0.045, Kind::Dark, 1.0);
                b.put(
                    Shape::Box,
                    p(u, top + 1.16),
                    [0.06, 0.02, 0.06],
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

    // light falling through the roof's opening
    let mut shafts = Vec::new();
    for _ in 0..7 {
        let a = b.R(0.0, 2.0 * PI);
        let rad = b.R(20.0, 55.0);
        let len = b.R(200.0, 300.0);
        let tilt_a = b.R(0.12, 0.22);
        let hx = b.R(2.5, 6.0);
        let hz = b.R(2.5, 6.0);
        let yaw = b.R(0.0, PI);
        let alpha = b.R(0.05, 0.11);
        shafts.push(Shaft {
            c: [a.cos() * rad, h.roof - len / 2.0 + 6.0, a.sin() * rad],
            h: [hx, len / 2.0, hz],
            q: turn(yaw, tilt_a),
            alpha,
        });
    }

    // drones drifting on slow circles
    let mut drones = Vec::new();
    for _ in 0..40 {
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
