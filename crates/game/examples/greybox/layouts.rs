//! The three compositions: A canyon, B bowl, C cascade. Each is one dominant form, a few secondary ones, an
//! irregular start ledge and a route that curves and drops, plus the four fixed views.

use super::geo::*;
use bevy::prelude::*;
use std::collections::BTreeMap;
use std::f32::consts::PI;

/// What a surface is, which sets its tone (and whether it casts shadows / shows in the plan).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    /// the dominant form: near-black satin
    Dom,
    /// the hall's enclosing walls: dark, cast no shadow
    Wall,
    /// the roof: dark, casts no shadow, hidden in the plan
    Roof,
    /// the launch bore's coils, beyond the wall: dark, hidden in the plan
    Bore,
    /// the bore's lit coil rings: emissive, hidden in the plan
    BoreGlow,
    /// the floor of the void far below
    Floor,
    /// secondary masses: mid grey
    Mid,
    /// walkable decks and the route: pale
    Deck,
    /// emissive lines on the dominant form
    Glow,
    /// D's vessel and cradle: near-black satin that ignores the fog, so it holds at distance
    Vessel,
    /// the vessel's scorched side: blacker and rough, also unfogged
    Scorch,
    /// roof frames: dark, cast no shadow, hidden in the plan
    Frame,
}

pub struct Layout {
    pub parts: Vec<(Kind, Tris)>,
    /// the figure's feet
    pub start: Vec3,
    /// where the start view looks
    pub start_to: Vec3,
    /// where the start view's eye is, if not just behind the figure
    pub start_eye: Option<Vec3>,
    pub wide: (Vec3, Vec3),
    pub refv: (Vec3, Vec3),
    /// the ref view's vertical field of view, degrees
    pub ref_fov: f32,
    /// plan: centre, which way is up in the image, and how many metres the image is tall
    pub plan: (Vec3, Vec3, f32),
    /// where the sun stands (only the direction counts)
    pub sun: Vec3,
    /// how the layout was made, if it was generated (written next to the shots)
    pub notes: String,
}

const FLOOR: f32 = -175.0;
const ROOF: f32 = 200.0;

#[derive(Default)]
pub struct B(BTreeMap<Kind, Tris>);

impl B {
    pub fn t(&mut self, k: Kind) -> &mut Tris {
        self.0.entry(k).or_default()
    }
    pub fn done(self) -> Vec<(Kind, Tris)> {
        self.0.into_iter().collect()
    }
}

pub fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A wall along a plan path, `th` thick to the outside (left of travel if `out_left`).
pub fn wall(b: &mut B, path: &[Vec3], out_left: bool, y0: f32, y1: f32, th: f32) {
    let o = if out_left { th } else { -th };
    let flat: Vec<Vec3> = path.iter().map(|p| Vec3::new(p.x, 0.0, p.z)).collect();
    sweep(b.t(Kind::Wall), &flat, true, |_| vec![v2(0.0, y0), v2(o, y0), v2(o, y1), v2(0.0, y1)]);
}

/// A horizontal slab over the whole footprint (floor or roof).
pub fn sheet(b: &mut B, k: Kind, y: f32, x0: f32, x1: f32, z0: f32, z1: f32) {
    let t = b.t(k);
    t.quad(
        Vec3::new(x0, y, z0),
        Vec3::new(x1, y, z0),
        Vec3::new(x1, y, z1),
        Vec3::new(x0, y, z1),
    );
}

/// A deck along a path: a pale walking top and a body under it. `l` and `r` give the left and right edges (u, left
/// of travel positive), `d` the body's depth, all by length parameter; the underside narrows towards `keel` (u) by
/// `taper` (0 straight sides, 1 a blade at the keel).
#[allow(clippy::too_many_arguments)]
pub fn slab(
    b: &mut B,
    path: &[Vec3],
    body: Kind,
    l: impl Fn(f32) -> f32,
    r: impl Fn(f32) -> f32,
    d: impl Fn(f32) -> f32,
    keel: f32,
    taper: f32,
) {
    sweep(b.t(Kind::Deck), path, true, |s| {
        let (a, c) = (l(s), r(s));
        vec![v2(a, 0.0), v2(c, 0.0), v2(c, -0.8), v2(a, -0.8)]
    });
    sweep(b.t(body), path, true, |s| {
        let (a, c, dd) = (l(s), r(s), d(s));
        vec![
            v2(a - 0.15, -0.8),
            v2(c + 0.15, -0.8),
            v2(lerp(c, keel, taper), -dd),
            v2(lerp(a, keel, taper), -dd),
        ]
    });
}

/// A rounded width profile along 0..1: a at the start, swelling to m at `peak`, easing to b at the end.
pub fn lobe(s: f32, a: f32, m: f32, peak: f32, b: f32) -> f32 {
    if s < peak {
        a + (m - a) * (0.5 * PI * s / peak).sin().powf(0.6)
    } else {
        b + (m - b) * (0.5 * PI * (1.0 - s) / (1.0 - peak)).sin().powf(0.6)
    }
}

/// The void's floor and the roof, wide enough to fill every view.
fn sheets(b: &mut B) {
    sheet(b, Kind::Floor, FLOOR, -1500.0, 1500.0, -1500.0, 1500.0);
    sheet(b, Kind::Roof, ROOF, -1500.0, 1500.0, -1500.0, 1500.0);
}

/// A walkway or ramp of width w along a path (through its control points), a thin body under it.
pub fn walk(b: &mut B, ctrl: &[Vec3], w: f32, depth: f32) {
    let path = spline(ctrl, 10);
    slab(b, &path, Kind::Mid, |_| w * 0.5, |_| -w * 0.5, |_| depth, 0.0, 0.45);
}

/// A plan path's x at a given z (the path running along z), by its samples.
fn x_at(path: &[Vec3], z: f32) -> f32 {
    for w in path.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a.z - z) * (b.z - z) <= 0.0 && (a.z - b.z).abs() > 1e-6 {
            let t = (z - a.z) / (b.z - a.z);
            return lerp(a.x, b.x, t);
        }
    }
    path[0].x
}

/// Points along a wall (running along z) from z0 to z1 at height y, `inset` in from it towards +x.
fn along_wall(wall: &[Vec3], z0: f32, z1: f32, y: f32, inset: f32, n: usize) -> Vec<Vec3> {
    (0..=n)
        .map(|i| {
            let z = lerp(z0, z1, i as f32 / n as f32);
            Vec3::new(x_at(wall, z) + inset, y, z)
        })
        .collect()
}

/// A glowing line along a slab's edge: the path's points pushed to u (left positive) by `u(s)`, between s0 and s1.
fn edge_glow(b: &mut B, path: &[Vec3], u: impl Fn(f32) -> f32, dy: f32, s0: f32, s1: f32) {
    let ps = params(path);
    let sd = sides(path);
    let pts: Vec<Vec3> = path
        .iter()
        .zip(ps.iter().zip(sd.iter()))
        .filter(|(_, (s, _))| **s >= s0 && **s <= s1)
        .map(|(p, (s, side))| *p + *side * (u(*s) + 0.2 * u(*s).signum()) + Vec3::Y * dy)
        .collect();
    if pts.len() >= 2 {
        glow_line(b.t(Kind::Glow), &pts, 0.9);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// A: the canyon

pub fn canyon() -> Layout {
    let mut b = B::default();
    let west = spline(
        &at_y(
            &[(-75.0, 250.0), (-88.0, 150.0), (-72.0, 40.0), (-40.0, -100.0), (20.0, -240.0), (105.0, -380.0)],
            0.0,
        ),
        14,
    );
    let east = spline(
        &at_y(
            &[(85.0, 250.0), (86.0, 150.0), (104.0, 30.0), (150.0, -110.0), (200.0, -250.0), (290.0, -370.0)],
            0.0,
        ),
        14,
    );
    wall(&mut b, &west, true, FLOOR, ROOF, 14.0);
    wall(&mut b, &east, false, FLOOR, ROOF, 14.0);
    let near = spline(&at_y(&[(-78.0, 250.0), (0.0, 266.0), (88.0, 250.0)], 0.0), 10);
    wall(&mut b, &near, false, FLOOR, ROOF, 14.0);
    let far = spline(&at_y(&[(103.0, -382.0), (200.0, -425.0), (292.0, -368.0)], 0.0), 10);
    wall(&mut b, &far, true, FLOOR, ROOF, 14.0);
    sheets(&mut b);

    // the spine: a tapered keel rooted in the east wall, leaning ~11 degrees out over the canyon, bowed
    let base = Vec3::new(126.0, FLOOR, -94.0);
    let top = Vec3::new(38.0, 165.0, -76.0);
    let yaw = -0.3;
    let centre = |s: f32| base.lerp(top, s) + Vec3::new(-(PI * s).sin() * 12.0, 0.0, 0.0);
    let sec = |s: f32| {
        let k = s.powf(0.8);
        lens(lerp(96.0, 14.0, k), lerp(24.0, 3.5, k), lerp(14.0, 2.2, k), yaw, 16)
    };
    column(b.t(Kind::Dom), 30, centre, sec);
    // its knife edge (the tip pointing into the canyon), lit full height; a shorter line on its near flank
    let tip = |s: f32, k: usize| {
        let q = sec(s)[k];
        centre(s) + Vec3::new(q.x, 0.0, q.y) * 1.012
    };
    let edge: Vec<Vec3> = (0..=30).map(|i| tip(i as f32 / 30.0, 8)).collect();
    glow_line(b.t(Kind::Glow), &edge, 1.2);
    let flank: Vec<Vec3> = (7..=18).map(|i| tip(i as f32 / 30.0, 11)).collect();
    glow_line(b.t(Kind::Glow), &flank, 0.8);

    // start: a small irregular ledge high on the west wall
    let ledge = along_wall(&west, 208.0, 148.0, 60.0, -1.0, 16);
    let lw = |s: f32| lobe(s, 4.0, 18.0, 0.4, 9.0) + 3.0 * (s * 9.0).sin().max(0.0) * s;
    slab(&mut b, &ledge, Kind::Mid, |_| 3.0, |s| -lw(s), |s| 4.0 + lw(s) * 0.5, 0.0, 0.9);
    let start = Vec3::new(-70.0, 60.0, 166.0);

    // the arm: a cantilever springing from the west wall, curling out and south over the route
    let arm = spline(
        &[
            Vec3::new(-90.0, 50.0, 116.0),
            Vec3::new(-62.0, 51.0, 96.0),
            Vec3::new(-38.0, 52.0, 62.0),
            Vec3::new(-24.0, 52.0, 20.0),
        ],
        10,
    );
    let aw = |s: f32| lobe(s, 30.0, 22.0, 0.25, 7.0);
    slab(&mut b, &arm, Kind::Mid, |s| aw(s) * 0.55, |s| -aw(s) * 0.45, |s| lerp(14.0, 3.0, s), 0.0, 0.55);

    // the route: down from the ledge in a long S, under the arm, onto the landing
    walk(
        &mut b,
        &[
            Vec3::new(-79.0, 60.0, 160.0),
            Vec3::new(-60.0, 55.0, 140.0),
            Vec3::new(-46.0, 45.0, 106.0),
            Vec3::new(-52.0, 33.0, 72.0),
            Vec3::new(-62.0, 21.0, 40.0),
            Vec3::new(-56.0, 11.0, 10.0),
            Vec3::new(-44.0, 3.0, -12.0),
            Vec3::new(-34.0, 0.0, -24.0),
        ],
        5.0,
        2.2,
    );

    // the landing: a broad rounded lobe off the west wall
    let d1 = along_wall(&west, 12.0, -124.0, 0.0, -1.0, 26);
    let w1 = |s: f32| lobe(s, 12.0, 46.0, 0.3, 16.0);
    slab(&mut b, &d1, Kind::Mid, |_| 3.0, |s| -w1(s), |s| 5.0 + w1(s) * 0.35, 0.0, 0.85);

    // the low barge: a great crescent leaving the west wall far down and sweeping across under the spine
    let d3 = spline(
        &[
            Vec3::new(-44.0, -72.0, -84.0),
            Vec3::new(-14.0, -73.0, -140.0),
            Vec3::new(32.0, -75.0, -186.0),
            Vec3::new(92.0, -76.0, -212.0),
        ],
        12,
    );
    let w3 = |s: f32| lobe(s, 44.0, 74.0, 0.45, 26.0);
    slab(&mut b, &d3, Kind::Mid, |s| w3(s) * 0.4, |s| -w3(s) * 0.6, |s| 12.0 + w3(s) * 0.3, 0.0, 0.7);

    // a lookout far down the west wall, facing back up the canyon at the spine
    let look = along_wall(&west, -186.0, -228.0, 30.0, -1.0, 10);
    let lk = |s: f32| lobe(s, 3.0, 13.0, 0.6, 4.0);
    slab(&mut b, &look, Kind::Mid, |_| 3.0, |s| -lk(s), |s| 3.0 + lk(s) * 0.6, 0.0, 0.9);

    // the bridge: long, thin, diagonal, from the landing across the canyon to the spine's knife edge
    let s_b = (12.0 - FLOOR) / (165.0 - FLOOR);
    let land = tip(s_b, 8);
    walk(
        &mut b,
        &[Vec3::new(-16.0, 0.0, -34.0), Vec3::new(12.0, 5.0, -58.0), Vec3::new(land.x - 1.0, 12.0, land.z + 1.0)],
        3.2,
        1.4,
    );

    Layout {
        parts: b.done(),
        start,
        start_eye: None,
        start_to: Vec3::new(-46.0, 42.0, 104.0),
        wide: (Vec3::new(-56.0, 136.0, 240.0), Vec3::new(50.0, 0.0, -90.0)),
        refv: (Vec3::new(-20.0, 55.0, 8.0), Vec3::new(88.0, 0.0, -98.0)),
        ref_fov: 55.0,
        plan: (Vec3::new(60.0, 0.0, -60.0), Vec3::NEG_X, 470.0),
        sun: Vec3::new(-0.7, 1.0, 0.35),
        notes: String::new(),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// B: the bowl

const RX: f32 = 200.0;
const RZ: f32 = 145.0;

/// A point of the bowl's ellipse at angle th (degrees), scaled in by k, at height y.
fn ell(th: f32, k: f32, y: f32) -> Vec3 {
    let a = th.to_radians();
    Vec3::new(RX * k * a.cos(), y, RZ * k * a.sin())
}

/// Points round the ellipse from th0 to th1 (degrees), radius factor and height by parameter.
fn arc(th0: f32, th1: f32, n: usize, k: impl Fn(f32) -> f32, y: impl Fn(f32) -> f32) -> Vec<Vec3> {
    (0..=n)
        .map(|i| {
            let s = i as f32 / n as f32;
            ell(lerp(th0, th1, s), k(s), y(s))
        })
        .collect()
}

pub fn bowl() -> Layout {
    let mut b = B::default();
    // the recess: one great bay pushed out of the far wall, off the axis
    let (r0, r1) = (236.0, 284.0);
    let bay = |th: f32| {
        let e = 5.0;
        let up = ((th - r0) / e).clamp(0.0, 1.0);
        let down = ((r1 - th) / e).clamp(0.0, 1.0);
        let t = up.min(down);
        t * t * (3.0 - 2.0 * t)
    };
    let wall_path: Vec<Vec3> = (0..=360)
        .map(|i| {
            let th = i as f32;
            let k = 1.0 + 0.42 * bay(th);
            ell(th, k, 0.0)
        })
        .collect();
    wall(&mut b, &wall_path, true, FLOOR, ROOF, 14.0);
    // the bay's head and sill, filling it above and below the opening
    let mouth = arc(r0 - 1.0, r1 + 1.0, 30, |_| 0.995, |_| 0.0);
    sweep(b.t(Kind::Wall), &mouth, true, |_| vec![v2(-2.0, 118.0), v2(70.0, 118.0), v2(70.0, ROOF), v2(-2.0, ROOF)]);
    sweep(b.t(Kind::Wall), &mouth, true, |_| vec![v2(-2.0, FLOOR), v2(70.0, FLOOR), v2(70.0, -96.0), v2(-2.0, -96.0)]);
    sheets(&mut b);

    // the tower: well off centre (north-east), tilting ~9 degrees towards the north-west, an uneven oval section
    let base = Vec3::new(90.0, FLOOR, -20.0);
    let top = Vec3::new(30.0, ROOF, -82.0);
    let centre = |s: f32| base.lerp(top, s);
    let sec = |s: f32| {
        let k = lerp(1.0, 0.55, s.powf(0.7));
        blob(31.0 * k, 22.0 * k, &[(2.0, 0.05, 0.4), (3.0, 0.06, 1.3), (5.0, 0.02, 2.0)], 0.5 + 0.3 * s, 22)
    };
    column(b.t(Kind::Dom), 24, centre, sec);
    let line = |k: usize, s0: f32, s1: f32| -> Vec<Vec3> {
        (0..=24)
            .map(|i| lerp(s0, s1, i as f32 / 24.0))
            .map(|s| {
                let q = sec(s)[k] * 1.02;
                centre(s) + Vec3::new(q.x, 0.0, q.y)
            })
            .collect()
    };
    glow_line(b.t(Kind::Glow), &line(8, 0.0, 1.0), 1.3);
    glow_line(b.t(Kind::Glow), &line(13, 0.12, 0.47), 0.9);

    // start: a curved balcony on the south wall
    let bal = arc(64.0, 107.0, 18, |_| 0.995, |_| 55.0);
    let bw = |s: f32| lobe(s, 5.0, 17.0, 0.35, 7.0);
    slab(&mut b, &bal, Kind::Mid, |_| 3.0, |s| -bw(s), |s| 5.0 + bw(s) * 0.4, 0.0, 0.9);
    let start = ell(101.0, 0.925, 55.0);

    // deck gamma: high, short, over the route
    let g = arc(124.0, 182.0, 22, |s| lerp(0.995, 0.72, s * s), |_| 92.0);
    let gw = |s: f32| lobe(s, 10.0, 46.0, 0.4, 16.0);
    slab(&mut b, &g, Kind::Mid, |_| 3.0, |s| -gw(s), |s| 4.0 + gw(s) * 0.25, 0.0, 0.9);

    // the route: spirals down round the west side (under gamma), about a quarter turn, onto deck alpha
    let route = arc(
        104.0,
        200.0,
        40,
        |s| lerp(0.93, 0.83, s),
        |s| lerp(55.0, 12.0, s * s * (3.0 - 2.0 * s)),
    );
    slab(&mut b, &route, Kind::Mid, |_| 2.6, |_| -2.6, |_| 2.4, 0.0, 0.45);

    // deck alpha: mid height, peels off the west wall and swings in towards the bay
    let a = arc(186.0, 262.0, 30, |s| lerp(0.97, 0.6, s * s), |_| 12.0);
    let aw = |s: f32| lobe(s, 22.0, 44.0, 0.3, 16.0);
    slab(&mut b, &a, Kind::Mid, |s| aw(s) * 0.5, |s| -aw(s) * 0.5, |s| 4.0 + aw(s) * 0.3, 0.0, 0.6);
    // and a short bridge from its end to the tower
    let end = *a.last().unwrap();
    let face = centre((12.0 - FLOOR) / (ROOF - FLOOR));
    let to = end + (face - end).normalize() * ((face - end).length() - 20.0);
    walk(&mut b, &[end, end.lerp(to, 0.5) + Vec3::new(0.0, 0.0, 6.0), Vec3::new(to.x, 12.0, to.z)], 4.0, 1.5);

    // deck beta: low, long, hugging the east wall
    let be = arc(296.0, 412.0, 44, |s| 0.99 - 0.4 * (PI * s).sin().max(0.0).powf(1.2) * (1.0 - 0.3 * s), |s| -45.0 - 10.0 * s);
    let bew = |s: f32| lobe(s, 10.0, 58.0, 0.7, 20.0) + 10.0 * (s * 7.0).sin().max(0.0) * (1.0 - s);
    slab(&mut b, &be, Kind::Mid, |_| 3.0, |s| -bew(s), |s| 6.0 + bew(s) * 0.35, 0.0, 0.85);

    Layout {
        parts: b.done(),
        start,
        start_eye: None,
        start_to: ell(160.0, 0.62, 10.0),
        wide: (ell(93.0, 0.95, 165.0), Vec3::new(20.0, -30.0, -50.0)),
        refv: (ell(146.0, 0.66, 93.6), Vec3::new(62.0, 10.0, -50.0)),
        ref_fov: 55.0,
        plan: (Vec3::new(0.0, 0.0, -25.0), Vec3::NEG_Z, 430.0),
        sun: Vec3::new(-0.6, 1.0, 0.45),
        notes: String::new(),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// C: the cascade

enum Under {
    /// a solid mass down to this height
    Solid(f32),
    /// a cantilevered wedge this thick at the wall
    Hung(f32),
}

pub fn cascade() -> Layout {
    let mut b = B::default();
    let west = spline(
        &at_y(&[(-140.0, 285.0), (-165.0, 120.0), (-150.0, -40.0), (-120.0, -200.0), (-70.0, -330.0)], 0.0),
        14,
    );
    let east = spline(
        &at_y(&[(150.0, 285.0), (172.0, 80.0), (185.0, -100.0), (145.0, -260.0), (85.0, -340.0)], 0.0),
        14,
    );
    wall(&mut b, &west, true, FLOOR, ROOF, 14.0);
    wall(&mut b, &east, false, FLOOR, ROOF, 14.0);
    let near = spline(&at_y(&[(-142.0, 282.0), (0.0, 296.0), (152.0, 280.0)], 0.0), 10);
    wall(&mut b, &near, false, FLOOR, ROOF, 14.0);
    let far = spline(&at_y(&[(-72.0, -326.0), (5.0, -352.0), (88.0, -338.0)], 0.0), 10);
    wall(&mut b, &far, true, FLOOR, ROOF, 14.0);
    sheets(&mut b);

    // the cascade: terraces of very different sizes stepping down the west wall
    // how much each solid mass widens (+) or is undercut (-) towards its foot
    let batter = [-0.35, 0.18, 0.0, -0.22, 0.4, 0.0, 0.12, 0.3];
    // and how far its foot slides along the wall from its top (so the faces twist instead of standing as prisms)
    let slide = [0.12, -0.18, 0.0, 0.2, -0.25, 0.0, -0.14, 0.22];
    let terraces: Vec<(f32, f32, f32, Vec<(f32, f32)>, Under)> = vec![
        (115.0, 172.0, 72.0, vec![(0.0, 8.0), (0.35, 34.0), (0.75, 26.0), (1.0, 6.0)], Under::Solid(30.0)),
        (
            88.0,
            196.0,
            14.0,
            vec![(0.0, 12.0), (0.25, 58.0), (0.6, 66.0), (0.85, 30.0), (1.0, 10.0)],
            Under::Solid(-20.0),
        ),
        (74.0, 24.0, -40.0, vec![(0.0, 6.0), (0.5, 30.0), (1.0, 8.0)], Under::Hung(9.0)),
        (
            40.0,
            142.0,
            -82.0,
            vec![(0.0, 20.0), (0.2, 82.0), (0.5, 98.0), (0.8, 60.0), (1.0, 14.0)],
            Under::Solid(-100.0),
        ),
        (14.0, -48.0, -162.0, vec![(0.0, 10.0), (0.4, 52.0), (1.0, 20.0)], Under::Solid(-60.0)),
        (-8.0, 102.0, -6.0, vec![(0.0, 30.0), (0.3, 132.0), (0.7, 120.0), (1.0, 24.0)], Under::Hung(16.0)),
        (
            -60.0,
            12.0,
            -238.0,
            vec![(0.0, 18.0), (0.3, 80.0), (0.6, 62.0), (0.9, 92.0), (1.0, 14.0)],
            Under::Solid(FLOOR),
        ),
        (-118.0, 192.0, 68.0, vec![(0.0, 20.0), (0.4, 150.0), (0.8, 122.0), (1.0, 30.0)], Under::Solid(FLOOR)),
    ];
    let mut paths = Vec::new();
    for (ti, (y, z0, z1, keys, under)) in terraces.iter().enumerate() {
        let (bat, sl) = (batter[ti], slide[ti]);
        let n = ((z0 - z1).abs() / 6.0) as usize;
        let p = along_wall(&west, *z0, *z1, *y, -1.0, n.max(8));
        let w = |s: f32| key(keys, s);
        sweep(b.t(Kind::Deck), &p, true, |s| vec![v2(3.0, 0.0), v2(-w(s), 0.0), v2(-w(s), -0.8), v2(3.0, -0.8)]);
        match under {
            Under::Solid(bot) => {
                let h = y - bot;
                sweep(b.t(Kind::Dom), &p, true, |s| {
                    vec![v2(3.0, -0.8), v2(-w(s) + 0.15, -0.8), v2((-w((s + sl).clamp(0.0, 1.0)) * (1.0 + bat)).min(-4.0), -h), v2(3.0, -h)]
                });
            }
            Under::Hung(th) => {
                sweep(b.t(Kind::Dom), &p, true, |s| {
                    vec![v2(3.0, -0.8), v2(-w(s) + 0.15, -0.8), v2(-w(s) * 0.92, -3.5), v2(3.0, -th)]
                });
            }
        }
        paths.push((p, keys.clone()));
    }
    // a few lit lips: T2 over part of its edge, T4 along its prow, T6's tip
    for (i, s0, s1) in [(1usize, 0.18, 0.62), (3, 0.3, 0.86), (5, 0.22, 0.48)] {
        let (p, keys) = &paths[i];
        edge_glow(&mut b, p, |s| -key(keys, s), -0.4, s0, s1);
    }

    // start near the top, on T1
    let start = Vec3::new(-138.0, 115.0, 112.0);
    // switchbacks of uneven length: T1 -> T2 -> T3 -> T4 (walk across) -> T6 -> T7
    let legs: [&[Vec3]; 5] = [
        &[Vec3::new(-140.0, 115.0, 100.0), Vec3::new(-127.0, 102.0, 66.0), Vec3::new(-118.0, 88.0, 30.0)],
        &[Vec3::new(-110.0, 88.0, 32.0), Vec3::new(-118.0, 81.0, 6.0), Vec3::new(-126.0, 74.0, -22.0)],
        &[
            Vec3::new(-114.0, 74.0, -28.0),
            Vec3::new(-100.0, 62.0, 22.0),
            Vec3::new(-96.0, 50.0, 70.0),
            Vec3::new(-88.0, 40.0, 112.0),
        ],
        &[
            Vec3::new(-62.0, 40.0, -58.0),
            Vec3::new(-48.0, 26.0, -18.0),
            Vec3::new(-40.0, 8.0, 30.0),
            Vec3::new(-34.0, -8.0, 72.0),
        ],
        &[Vec3::new(-28.0, -8.0, 4.0), Vec3::new(-44.0, -32.0, -38.0), Vec3::new(-70.0, -60.0, -84.0)],
    ];
    for l in legs {
        walk(&mut b, l, 5.0, 2.0);
    }

    // the counterweight: one slender arc, hung high across the east side, its low point off centre
    let hang = spline(
        &[
            Vec3::new(118.0, 168.0, -318.0),
            Vec3::new(82.0, 96.0, -170.0),
            Vec3::new(58.0, 56.0, -42.0),
            Vec3::new(72.0, 80.0, 112.0),
            Vec3::new(146.0, 128.0, 276.0),
        ],
        16,
    );
    sweep(b.t(Kind::Mid), &hang, true, |_| vec![v2(2.5, 0.0), v2(-2.5, 0.0), v2(-1.6, -3.2), v2(1.6, -3.2)]);
    for s in [0.47, 0.81] {
        let p = point_at(&hang, s);
        glow_line(b.t(Kind::Mid), &[p, Vec3::new(p.x + 6.0, ROOF, p.z - 4.0)], 0.7);
    }
    // a small ledge on the east wall to look back from
    let look = along_wall(&east, 150.0, 70.0, 6.0, 1.0, 12);
    let lk = |s: f32| key(&[(0.0, 4.0), (0.4, 15.0), (0.7, 11.0), (1.0, 3.0)], s);
    slab(&mut b, &look, Kind::Mid, |s| lk(s), |_| -3.0, |s| 3.0 + lk(s) * 0.4, 0.0, 0.9);

    Layout {
        parts: b.done(),
        start,
        start_eye: None,
        start_to: Vec3::new(-70.0, 50.0, -10.0),
        wide: (Vec3::new(20.0, 125.0, 268.0), Vec3::new(-60.0, -25.0, -60.0)),
        refv: (Vec3::new(160.0, 7.6, 104.0), Vec3::new(-110.0, 25.0, 0.0)),
        ref_fov: 55.0,
        plan: (Vec3::new(10.0, 0.0, -25.0), Vec3::NEG_X, 400.0),
        sun: Vec3::new(0.75, 1.0, -0.25),
        notes: String::new(),
    }
}
