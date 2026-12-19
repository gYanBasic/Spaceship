//! The look test's fixed views of the great hall, found from the parts (after the grey-box's views,
//! crates/game/examples/greybox/launch.rs `launch_bay`): wide down the nave at the vehicle with the bore beyond; the
//! start from the balcony; ref49 from a mid-height ledge across layered machinery to the shield's face or edge (never
//! the vehicle's back); close at robot scale on the bridge by the cut opening; from the floor looking up. And where the
//! real robot figures stand for scale.

use super::mesh::{flat, lerp};
use super::parts::v;
use bevy::prelude::*;
use sim::places::bay::route::{door, start_point};
use sim::places::bay::{BAY, Bay, Job, State, WalkKind};

/// A view: name, eye, what it looks at (the world), vertical field of view (radians).
pub struct Shot {
    pub name: &'static str,
    pub eye: Vec3,
    pub to: Vec3,
    pub fov: f32,
}

/// Where points land in a 16:9 view (vertical fov in degrees): how much of the frame's height they span, how far the
/// furthest is from the centre (1 = the frame's edge), and whether all are in front.
fn framing(eye: Vec3, to: Vec3, fov: f32, pts: &[Vec3]) -> (f32, f32, bool) {
    let fwd = (to - eye).normalize();
    let right = fwd.cross(Vec3::Y).normalize();
    let up = right.cross(fwd);
    let ty = (fov.to_radians() * 0.5).tan();
    let tx = ty * 16.0 / 9.0;
    let (mut lo, mut hi, mut edge, mut front) = (f32::MAX, f32::MIN, 0.0f32, true);
    for &p in pts {
        let d = p - eye;
        let z = d.dot(fwd);
        if z < 1.0 {
            front = false;
            continue;
        }
        let (x, y) = (d.dot(right) / z / tx, d.dot(up) / z / ty);
        lo = lo.min(y);
        hi = hi.max(y);
        edge = edge.max(x.abs()).max(y.abs());
    }
    ((hi - lo) * 0.5, edge, front)
}

/// Whether the segment p..q passes through an upright cylinder (centre, radius, bottom, top).
fn seg_hits(p: Vec3, q: Vec3, (c, r, y0, y1): (Vec3, f32, f32, f32)) -> bool {
    let d = q - p;
    let (ox, oz) = (p.x - c.x, p.z - c.z);
    let a = d.x * d.x + d.z * d.z;
    let b = 2.0 * (ox * d.x + oz * d.z);
    let cc = ox * ox + oz * oz - r * r;
    let (t0, t1) = if a < 1e-9 {
        if cc > 0.0 {
            return false;
        }
        (0.0, 1.0)
    } else {
        let disc = b * b - 4.0 * a * cc;
        if disc < 0.0 {
            return false;
        }
        let sq = disc.sqrt();
        ((-b - sq) / (2.0 * a), (-b + sq) / (2.0 * a))
    };
    let (t0, t1) = (t0.max(0.0), t1.min(1.0));
    if t0 > t1 {
        return false;
    }
    let (ya, yb) = (p.y + d.y * t0, p.y + d.y * t1);
    ya.max(yb) >= y0 && ya.min(yb) <= y1
}

fn p64(p: Vec3) -> sim::math::V3 {
    sim::math::V3::new(p.x as f64, p.y as f64, p.z as f64)
}

/// The figures (feet in the world, and the way each faces as a turn about the vertical): on the balcony where a
/// fighter starts, on the bridge by the cut opening, on the floor.
pub fn figures(bay: &Bay) -> Vec<(Vec3, f32)> {
    let o = v(bay.origin);
    let s = sim::places::hall::start();
    let mut out = vec![(Vec3::new(s.x as f32, 0.0, s.z as f32), s.yaw as f32)];
    if let Some((p, d)) = on_bridge(bay, 0.86) {
        out.push((p + o, d.x.atan2(d.z)));
    }
    let (feet, face) = floor_spot(bay);
    out.push((feet + o, face.x.atan2(face.z)));
    out
}

/// A point on the robots' bridge into the vehicle (bay frame) at fraction s, and the way along it (level).
fn on_bridge(bay: &Bay, s: f32) -> Option<(Vec3, Vec3)> {
    let d = door(bay)?;
    let w = bay
        .walks
        .iter()
        .filter(|w| w.kind == WalkKind::Catwalk)
        .min_by(|a, b| {
            let da = v(*a.pts.last().unwrap()).distance(v(d.sill));
            let db = v(*b.pts.last().unwrap()).distance(v(d.sill));
            da.partial_cmp(&db).unwrap()
        })?;
    let pts: Vec<Vec3> = w.pts.iter().map(|q| v(*q)).collect();
    let (p, dir) = super::mesh::point_at(&pts, s);
    Some((p, flat(dir)))
}

/// A spot on the nave's floor near the vehicle, clear of the machines, and the way up to it.
fn floor_spot(bay: &Bay) -> (Vec3, Vec3) {
    let f = bay.frame();
    let Job::Vessel { pivot, .. } = bay.g.parts[bay.vessel].job else { unreachable!() };
    let pivot = v(pivot);
    let shield = v(f.shield());
    let blockers = blockers(bay);
    // round the vehicle on the side the bridge comes from, a little out, the first clear spot
    let from = on_bridge(bay, 0.5).map(|(p, _)| p).unwrap_or(pivot);
    let toward = flat(from - pivot);
    let base = Vec3::new(lerp(pivot.x, shield.x, 0.55), BAY as f32, lerp(pivot.z, shield.z, 0.55));
    for k in 0..40 {
        let p = base + toward * (70.0 + 4.0 * k as f32);
        let clear = blockers.iter().all(|&(c, r, y0, _)| y0 > BAY as f32 + 4.0 || Vec2::new(c.x - p.x, c.z - p.z).length() > r + 6.0);
        if clear && bay.nave.k(p64(p)) < 0.85 {
            let up = flat(shield - p);
            return (p, up);
        }
    }
    (base + toward * 40.0, flat(shield - base))
}

/// What can stand in front of an eye (vertical cylinders: centre, radius, bottom, top).
fn blockers(bay: &Bay) -> Vec<(Vec3, f32, f32, f32)> {
    let g = &bay.g;
    let bay_y = BAY as f32;
    let mut out = Vec::new();
    for p in &g.parts {
        match p.job {
            Job::Bank { c, r, h, plinth, flywheel } => {
                let top = (plinth + if flywheel { h } else { r * 2.3 + 8.0 }) as f32;
                out.push((v(c), r as f32 + 2.0, bay_y, bay_y + top));
            }
            Job::Stack { c, r, h } if p.state != State::Toppled => out.push((v(c), r as f32 + 5.0, bay_y, bay_y + h as f32)),
            Job::Tower { foot, top } => out.push((v(foot), 8.0, bay_y, top as f32)),
            Job::Module { c, r, len, .. } if p.state != State::Gone => {
                let c = v(c);
                out.push((c, (r.max(len * 0.5) + 3.0) as f32, c.y - r as f32 - 3.0, c.y + r as f32 + 3.0))
            }
            Job::Shack { c, sx, sz, h, .. } => {
                let c = v(c);
                out.push((c, (sx.max(sz) + 2.0) as f32, c.y - 1.0, c.y + h as f32 + 1.0))
            }
            _ => {}
        }
    }
    out
}

/// The great hall's fixed views, found once.
pub fn hall_shots() -> &'static [Shot] {
    static SHOTS: std::sync::OnceLock<Vec<Shot>> = std::sync::OnceLock::new();
    SHOTS.get_or_init(|| shots(sim::places::bay::hall()))
}

/// The fixed views (the world).
pub fn shots(bay: &Bay) -> Vec<Shot> {
    let o = v(bay.origin);
    let nave = bay.nave;
    let g = &bay.g;
    let f = bay.frame();
    let outline: Vec<Vec3> = f.outline().into_iter().map(v).collect();
    let vc = outline.iter().copied().sum::<Vec3>() / outline.len() as f32;
    let Job::Tunnel { mouth, .. } = g.parts[bay.tunnel].job else { unreachable!() };
    let mouth = v(mouth);
    let Job::Vessel { pivot, .. } = g.parts[bay.vessel].job else { unreachable!() };
    let pivot = v(pivot);
    let fa = v(f.a);
    let shield = v(f.shield());
    let rs = f.rs as f32;
    let blockers = blockers(bay);
    // how much of the vehicle's outline an eye sees past the machines
    let seen = |eye: Vec3| {
        outline.iter().filter(|&&q| !blockers.iter().any(|&b| seg_hits(eye, q, b))).count() as f32 / outline.len() as f32
    };
    // the share of a view that a machine fills closer than `near`
    let crowd = |eye: Vec3, to: Vec3, fov: f32, near: f32| {
        let fwd = (to - eye).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let ty = (fov.to_radians() * 0.5).tan();
        let tx = ty * 16.0 / 9.0;
        let mut n = 0;
        for i in 0..12 {
            for j in 0..7 {
                let x = (i as f32 + 0.5) / 12.0 * 2.0 - 1.0;
                let y = (j as f32 + 0.5) / 7.0 * 2.0 - 1.0;
                let d = (fwd + right * (x * tx) + up * (y * ty)).normalize();
                if blockers.iter().any(|&b| seg_hits(eye, eye + d * near, b)) {
                    n += 1;
                }
            }
        }
        n as f32 / 84.0
    };
    let uncluttered = |eye: Vec3, to: Vec3, fov: f32, near: f32| {
        blockers.iter().all(|&(c, r, y0, y1)| {
            let q = Vec3::new(c.x, eye.y.clamp(y0, y1), c.z);
            let (_, e, ok) = framing(eye, to, fov, &[q]);
            eye.distance(q) - r > near || !ok || e > 1.15
        })
    };
    // what layers the views can have in front of the vehicle
    let mut layers: Vec<Vec3> = Vec::new();
    for &t in &bay.terraces {
        layers.push(v(bay.lip(t, 0.25, 0.0)));
        layers.push(v(bay.lip(t, 0.75, 0.0)));
    }
    for &(c, _, _, y1) in &blockers {
        layers.push(Vec3::new(c.x, y1, c.z));
    }
    let count_layers = |eye: Vec3, to: Vec3, fov: f32| {
        let dv = eye.distance(vc);
        layers
            .iter()
            .filter(|&&q| {
                let (_, e, ok) = framing(eye, to, fov, &[q]);
                ok && e < 0.95 && eye.distance(q) > 25.0 && eye.distance(q) < dv - 25.0
            })
            .count()
            .min(6)
    };
    // inside a shelf's body, or just under one
    let shelves: Vec<_> = bay.walks.iter().filter(|w| matches!(w.kind, WalkKind::Terrace | WalkKind::Balcony)).collect();
    let buried = |eye: Vec3| {
        shelves.iter().any(|w| {
            let top = w.pts[0].y as f32;
            let near = (-2.0..=2.0).any_hit(|du, dw| w.top_at(p64(eye + Vec3::new(du, 0.0, dw))).is_some());
            near && eye.y < top + 3.0 && eye.y > top - 45.0
        })
    };
    let mut out = Vec::new();

    // start: the figure at the balcony, from back and off to its side, down the nave over the machines
    let start = v(start_point(bay));
    let v_ = flat(vc - start);
    let right = v_.cross(Vec3::Y);
    let mut pick = (f32::MIN, start - v_ * 12.0 + Vec3::Y * 9.0);
    for s in [1.0f32, -1.0] {
        for ang in [20.0f32, 30.0, 40.0, 50.0] {
            for (back, up) in [(10.0, 7.0), (12.0, 9.0), (15.0, 12.0)] {
                let a = ang.to_radians();
                let eye = start - (v_ * a.cos() + right * (s * a.sin())) * back + Vec3::Y * up;
                if nave.k(p64(eye)) > 0.98 {
                    continue;
                }
                let (_, ef, okf) = framing(eye, vc, 58.0, &[start + Vec3::Y * 1.5]);
                if !okf || ef > 0.97 {
                    continue;
                }
                let (fv, _, _) = framing(eye, vc, 58.0, &outline);
                let score = seen(eye) * 6.0 - crowd(eye, vc, 58.0, 70.0) * 8.0 - (ang - 35.0).abs() / 60.0
                    - (fv - 0.3).abs();
                if score > pick.0 {
                    pick = (score, eye);
                }
            }
        }
    }
    let start_eye = pick.1;
    let dist = flat(vc - start_eye).length().max(1.0);
    let drop = (start_eye.y - vc.y).min(dist * 0.32);
    let start_to = start_eye + flat(vc - start_eye) * dist - Vec3::Y * drop;

    // wide: low or mid, from the far end of the nave, along it at the vehicle with the bore beyond and the machines
    // between, a little upward so the height reads
    let far = nave.hit(p64(pivot.with_y(0.0)), p64((-fa).with_y(0.0).normalize())) as f32;
    let back = -flat(fa);
    let wide_to = vc.lerp(mouth, 0.3) + Vec3::Y * 30.0;
    let mut wide = (f32::MIN, pivot + back * (far * 0.8));
    let ay = v(nave.ay);
    // the decay the wide view should show: the toppled stack's middle
    let topple: Option<Vec3> = bay.g.parts.iter().find_map(|p| match p.job {
        Job::Stack { c, h, .. } if p.state == State::Toppled => Some(v(c) + Vec3::Y * (h as f32 * 0.25)),
        _ => None,
    });
    for k in 0..=8 {
        for j in 0..=10 {
            for y in [40.0f32, 90.0, 140.0, 190.0, 240.0] {
                let along = lerp(far - 25.0, rs + 120.0, k as f32 / 8.0);
                let lat = lerp(-0.8, 0.8, j as f32 / 10.0) * nave.rb as f32;
                let eye = Vec3::new(pivot.x, BAY as f32 + y, pivot.z) + back * along + ay * lat;
                if nave.k(p64(eye)) > 0.95 || buried(eye) {
                    continue;
                }
                let near = if uncluttered(eye, wide_to, 68.0, 70.0) { 0.0 } else { 1.5 };
                let sn = seen(eye);
                let cr = crowd(eye, wide_to, 68.0, 90.0);
                let (fv, ev, ok) = framing(eye, wide_to, 68.0, &outline);
                if !ok || ev > 0.88 {
                    continue;
                }
                let (_, em, okm) = framing(eye, wide_to, 68.0, &[mouth]);
                let fallen = topple.is_some_and(|t| {
                    let (_, et, okt) = framing(eye, wide_to, 68.0, &[t]);
                    okt && et < 0.85 && !blockers.iter().any(|&b| seg_hits(eye, t, b))
                });
                // the shield big enough to read as the hall's subject, not a disc in the distance
                let big = 12.0 * rs / eye.distance(shield).max(1.0);
                let score = -(fv - 0.33).abs() * 8.0 + if okm && em < 0.9 { 2.0 } else { 0.0 }
                    + if fallen { 2.0 } else { 0.0 }
                    + big
                    + count_layers(eye, wide_to, 68.0) as f32 * 0.5
                    - (y - 90.0).abs() / 120.0
                    + sn * 8.0
                    - cr * 20.0
                    - near;
                if score > wide.0 {
                    wide = (score, eye);
                }
            }
        }
    }

    // ref49: from a mid-height ledge (a terrace's edge, or the wall further off), machinery and gantries layered in
    // front of the tall disc, the bore beyond; at the shield's face or its edge, never the vehicle's back
    let overhung = |eye: Vec3| {
        shelves.iter().any(|w| {
            let top = w.pts[0].y as f32;
            top > eye.y + 1.0 && (-6.0..=6.0).any_hit(|du, dw| w.top_at(p64(eye + Vec3::new(du, 0.0, dw))).is_some())
        })
    };
    let mut cands = Vec::new();
    for &t in &bay.terraces {
        for k in 0..=8 {
            for up in [3.0f32, 15.0, 30.0] {
                let e = v(bay.lip(t, k as f64 / 8.0, 0.5)) + Vec3::Y * up;
                if (BAY as f32 + 30.0..BAY as f32 + 260.0).contains(&e.y) {
                    cands.push(e);
                }
            }
        }
    }
    for k in 0..120 {
        let th = k as f64 * 3.0;
        for y in [40.0, 80.0, 120.0, 160.0] {
            let e = v(nave.inset(th, 8.0, BAY + y));
            if flat(e - vc).length() > 0.0 && Vec2::new(e.x - vc.x, e.z - vc.z).length() > 150.0
                && Vec2::new(e.x - mouth.x, e.z - mouth.z).length() > 150.0
            {
                cands.push(e);
            }
        }
    }
    let mut best = (f32::MIN, cands.first().copied().unwrap_or(wide.1), vc, 60.0f32);
    for &eye in &cands {
        let rel = eye - shield;
        if rel.dot(fa) < -0.25 * rel.length() {
            continue;
        }
        if overhung(eye) || !uncluttered(eye, vc, 70.0, 45.0) || crowd(eye, vc, 62.0, 45.0) > 0.12 {
            continue;
        }
        let sn = seen(eye);
        if sn < 0.6 {
            continue;
        }
        for to in [vc, vc.lerp(mouth, 0.2), vc.lerp(shield, 0.5)] {
            for fov in [55.0f32, 62.0, 70.0] {
                let (fv, ev, ok) = framing(eye, to, fov, &outline);
                if !ok || ev > 0.92 {
                    continue;
                }
                let (_, em, okm) = framing(eye, to, fov, &[mouth]);
                // the vehicle filling a good part of the frame, so no half of it is empty haze
                let score = -(fv - 0.58).abs() * 12.0 + if okm && em < 0.95 { 1.5 } else { 0.0 }
                    + count_layers(eye, to, fov) as f32 * 0.8
                    - (fov - 55.0) / 15.0 * 0.4
                    + (rel.normalize().dot(fa)).max(0.0) * 1.5
                    + sn * 4.0
                    // across, not up: a level look from a mid-height ledge
                    - ((to.y - eye.y) / Vec2::new(to.x - eye.x, to.z - eye.z).length().max(1.0)).abs() * 10.0;
                if score > best.0 {
                    best = (score, eye, to, fov);
                }
            }
        }
    }

    out.push(Shot { name: "wide", eye: wide.1 + o, to: wide_to + o, fov: 68f32.to_radians() });
    out.push(Shot { name: "start", eye: start_eye + o, to: start_to + o, fov: 58f32.to_radians() });
    info!(
        "views: vehicle centre {vc:.0}, shield {shield:.0}; wide from {:.0}, ref49 from {:.0} at {:.0} (fov {:.0}, of {} ledges)",
        wide.1,
        best.1,
        best.2,
        best.3,
        cands.len()
    );
    out.push(Shot { name: "ref49", eye: best.1 + o, to: best.2 + o, fov: best.3.to_radians() });
    // close: at robot scale behind the figure on the bridge, the cut opening ahead
    if let (Some((p, d)), Some(dr)) = (on_bridge(bay, 0.86), door(bay)) {
        let side = Vec3::Y.cross(d);
        let eye = p - d * 3.4 + side * 1.6 + Vec3::Y * 2.3;
        let to = p.lerp(v(dr.at), 0.55) + Vec3::Y * 0.6;
        out.push(Shot { name: "close", eye: eye + o, to: to + o, fov: 55f32.to_radians() });
    }
    // floor: standing on the nave's floor by a figure, looking up at the vehicle and the bridge
    let (feet, face) = floor_spot(bay);
    let eye = feet - face * 5.0 + face.cross(Vec3::Y) * 2.0 + Vec3::Y * 1.6;
    let to = feet + face * 60.0 + Vec3::Y * 40.0;
    out.push(Shot { name: "floor", eye: eye + o, to: to + o, fov: 72f32.to_radians() });
    out
}

/// The game camera's turn in the great hall: behind the fighter as it starts (facing down the nave), a little off.
pub fn game_turn() -> f32 {
    let s = sim::places::hall::start();
    s.yaw as f32 + std::f32::consts::PI + 0.15
}

/// A tiny search: whether any offset in a square grid over the range hits.
trait AnyHit {
    fn any_hit(&self, f: impl Fn(f32, f32) -> bool) -> bool;
}

impl AnyHit for std::ops::RangeInclusive<f32> {
    fn any_hit(&self, f: impl Fn(f32, f32) -> bool) -> bool {
        let (a, b) = (*self.start(), *self.end());
        for i in 0..3 {
            for j in 0..3 {
                let (du, dw) = (lerp(a, b, i as f32 / 2.0), lerp(a, b, j as f32 / 2.0));
                if f(du, dw) {
                    return true;
                }
            }
        }
        false
    }
}

/// The in-game tour of the route (the `--bot` walker in the great hall): the route in the world and where along it
/// (metres) to take pictures: on the balcony, on the first freight ramp down, on the robots' bridge to the vehicle,
/// and at the cut opening.
pub fn tour() -> (Vec<sim::math::V3>, Vec<(f64, &'static str)>) {
    let bay = sim::places::hall::bay();
    let local = sim::places::bay::route::route(bay);
    let world: Vec<sim::math::V3> = local.iter().map(|p| bay.world(*p)).collect();
    let mut along = vec![0.0];
    for w in local.windows(2) {
        along.push(along.last().unwrap() + w[0].distance_to(w[1]));
    }
    let total = *along.last().unwrap();
    // what each route point stands on
    let kind = |p: sim::math::V3| {
        let probe = sim::math::V3::new(p.x, p.y + 0.6, p.z);
        bay.walks
            .iter()
            .filter(|w| w.kind != WalkKind::Floor)
            .filter_map(|w| w.top_at(probe).filter(|t| (t - p.y).abs() < 0.8).map(|_| w.kind))
            .min_by_key(|k| match k {
                WalkKind::Ramp => 0,
                WalkKind::Catwalk => 1,
                _ => 2,
            })
    };
    let kinds: Vec<Option<WalkKind>> = local.iter().map(|p| kind(*p)).collect();
    let first_ramp = kinds.iter().position(|k| *k == Some(WalkKind::Ramp)).map_or(total * 0.35, |i| along[i] + 12.0);
    // the bridge: the last run of catwalk before the end
    let bridge = match kinds.iter().rposition(|k| *k == Some(WalkKind::Catwalk)) {
        Some(e) => {
            let mut s = e;
            while s > 0 && kinds[s - 1] == Some(WalkKind::Catwalk) {
                s -= 1;
            }
            (along[s] + along[e]) * 0.5
        }
        None => total * 0.85,
    };
    let marks = vec![(4.0, "balcony"), (first_ramp, "ramp"), (bridge, "bridge"), ((total - 16.0).max(0.0), "opening")];
    (world, marks)
}
