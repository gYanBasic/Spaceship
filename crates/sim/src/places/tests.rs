//! The places: the deep room's solids against the JS (bundle and dump the JS, see `matches_js`, then run
//! `PLACES_JSON=<file> cargo test -p sim places -- --ignored`), and the great hall (the launch bay, which the JS
//! never had) against itself: `scene_fingerprint` pins its parts and walks, and the route is checked walkable.

use super::bay::{self, Bay, Job, WalkKind};
use super::{Solid, deep, hall};
use crate::math::{Q4, V3};
use serde_json::Value;

const TOL: f64 = 1e-9;

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn same(what: &str, a: &[f64], b: &Value) {
    let b = b.as_array().unwrap_or_else(|| panic!("{what}: not an array"));
    assert_eq!(a.len(), b.len(), "{what}: length");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        let y = num(y);
        assert!((x - y).abs() <= TOL * (1.0 + y.abs()), "{what}[{i}]: rust {x} js {y}");
    }
}

fn solids(what: &str, ours: &[Solid], js: &Value) {
    let js = js.as_array().unwrap();
    assert_eq!(ours.len(), js.len(), "{what}: count");
    for (i, (s, j)) in ours.iter().zip(js).enumerate() {
        assert_eq!(s.kind, j["kind"].as_str().unwrap(), "{what}[{i}].kind");
        same(&format!("{what}[{i}].c"), &s.c, &j["c"]);
        same(&format!("{what}[{i}].h"), &s.h, &j["h"]);
        same(&format!("{what}[{i}].q"), &s.q, &j["q"]);
    }
}

#[test]
fn bay_is_deterministic() {
    let a = Bay::build(bay::SEED);
    let b = Bay::build(bay::SEED);
    assert_eq!(format!("{:?}", a.g), format!("{:?}", b.g));
    assert_eq!(format!("{:?}", a.walks), format!("{:?}", b.walks));
}

/// FNV-1a over every role, state, layer and number of the bay's parts and walks, in order.
fn fingerprint(b: &Bay) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    let num = |eat: &mut dyn FnMut(&[u8]), xs: &[f64]| {
        for x in xs {
            assert!(x.is_finite(), "a number of the bay is not finite");
            // rounded to a micrometre, so the last bits of sin and cos on another machine do not change it
            eat(&((x * 1e6).round() as i64).to_le_bytes());
        }
    };
    for p in &b.g.parts {
        eat(p.job.role().as_bytes());
        eat(format!("{:?} {:?} {:?}", p.serves, p.layer, p.state).as_bytes());
        num(&mut eat, &p.job.numbers());
    }
    for w in &b.walks {
        eat(w.kind.name().as_bytes());
        for (i, p) in w.pts.iter().enumerate() {
            num(&mut eat, &[p.x, p.y, p.z, w.lo[i], w.hi[i]]);
        }
        for run in &w.rails {
            for p in run {
                num(&mut eat, &[p.x, p.y, p.z]);
            }
        }
    }
    num(&mut eat, &[b.origin.y]);
    h
}

/// The hall's bay as the recipe last left it. When it changes on purpose, set this to the value the failure prints.
const FINGERPRINT: u64 = 0x3b55345fee379a77;

#[test]
fn scene_fingerprint() {
    let a = fingerprint(hall::bay());
    assert_eq!(a, fingerprint(&Bay::build(bay::SEED)), "the bay is not deterministic");
    assert_eq!(a, FINGERPRINT, "the hall's bay changed: if on purpose, set FINGERPRINT to {a:#018x}");
}

/// The port of the grey-box recipe keeps seed 2's layout (crates/game/examples/greybox, D2_graph.txt).
#[test]
fn bay_is_seed_two() {
    let b = hall::bay();
    assert_eq!(b.g.parts.len(), 94);
    let Job::Vessel { pivot, len, .. } = b.g.parts[b.vessel].job else { panic!() };
    assert!((pivot.x + 1.6).abs() < 0.1 && (pivot.y - 12.4).abs() < 0.1 && (pivot.z - 10.9).abs() < 0.1);
    assert!((len - 114.0).abs() < 0.1);
    let Job::Tunnel { mouth, r, .. } = b.g.parts[b.tunnel].job else { panic!() };
    assert!((mouth.z + 297.6).abs() < 0.1 && (r - 97.3).abs() < 0.1);
    assert_eq!(b.terraces.len(), 7);
}

/// The fighter starts on the balcony, standing on a solid at y = 0.
#[test]
fn starts_on_the_balcony() {
    let s = hall::start();
    let top = top_under(&hall::solids(), s.x, s.z, 5.0);
    assert!(top.is_some_and(|y| y.abs() < 0.05), "no floor at the start: {top:?}");
}

/// The top of the highest solid under (x, z), below y.
fn top_under(solids: &[Solid], x: f64, z: f64, y: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for s in solids {
        let q = Q4::from_array(s.q);
        let inv = q.invert();
        // cast straight down: the box's local frame
        let o = (V3::new(x, y, z) - V3::from_array(s.c)).apply_quaternion(inv);
        let d = V3::new(0.0, -1.0, 0.0).apply_quaternion(inv);
        let (mut t0, mut t1) = (0.0f64, 1000.0f64);
        let mut hit = true;
        for k in 0..3 {
            let (oo, dd, hh) = (o.get_component(k), d.get_component(k), s.h[k]);
            if dd.abs() < 1e-12 {
                if oo.abs() > hh {
                    hit = false;
                }
                continue;
            }
            let (a, b) = ((-hh - oo) / dd, (hh - oo) / dd);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
        }
        if hit && t0 <= t1 {
            let yy = y - t0;
            if best.is_none_or(|b| yy > b) {
                best = Some(yy);
            }
        }
    }
    best
}

/// Every point of the route has a walkable floor under it within a step, and no stretch is steeper than the fighter
/// can walk.
#[test]
fn the_route_is_walkable() {
    let solids: Vec<Solid> = hall::solids().into_iter().filter(|s| s.kind != "rail").collect();
    let route = hall::route();
    assert!(route.len() > 50, "the route is {} points", route.len());
    let mut last = route[0];
    let mut total = 0.0;
    for w in route.windows(2) {
        let (a, b) = (w[0], w[1]);
        total += a.distance_to(b);
        for k in 0..=4 {
            let p = a.lerp(b, k as f64 / 4.0);
            let top = top_under(&solids, p.x, p.z, p.y + 0.5);
            assert!(
                top.is_some_and(|y| (y - p.y).abs() < 0.3),
                "no floor under the route at {p:?} (found {top:?})"
            );
        }
        let run = (b.x - a.x).hypot(b.z - a.z);
        if run > 0.5 {
            assert!(((b.y - a.y) / run).abs() <= bay::route::MAX_SLOPE + 0.02, "too steep at {a:?}");
        }
        last = b;
    }
    let door = bay::route::door(hall::bay()).unwrap();
    let inside = hall::bay().world(door.sill - door.out * 4.0);
    assert!(last.distance_to(inside) < 9.0, "the route ends at {last:?}, not inside the vehicle");
    assert!(total > 300.0);
}

/// Where walks cross in plan, one passes far enough over the other to walk under.
#[test]
fn walks_keep_head_room() {
    let b = hall::bay();
    let walks = &b.walks;
    for (i, w) in walks.iter().enumerate() {
        if w.kind == WalkKind::Floor {
            continue;
        }
        for p in &w.pts {
            for (j, o) in walks.iter().enumerate() {
                if i == j || o.kind == WalkKind::Floor {
                    continue;
                }
                if let Some(y) = o.top_at(*p) {
                    let gap = (y - p.y).abs();
                    assert!(gap < 0.35 || gap > 3.0, "walk {i} ({:?}) passes {gap:.2} m from walk {j} ({:?}) at {p:?}", w.kind, o.kind);
                }
            }
        }
    }
}

/// Make the JSON from the main checkout (which has node_modules):
///   npx esbuild src/hall.js --bundle --format=esm --platform=node --outfile=<dir>/hall.mjs (and src/deep.js)
///   node <dir>/dump.mjs <dir>/places.json
/// dump.mjs writes { deep: { solids, start }, turn: [...] } (and the old hall, which the launch bay replaced and is no
/// longer compared).
#[test]
#[ignore]
fn matches_js() {
    let path = std::env::var("PLACES_JSON").expect("set PLACES_JSON to the JS dump");
    let js: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();

    for (i, (yaw, tilt)) in [(0.3, 0.0), (1.2, -0.4), (-2.5, 3.1)].into_iter().enumerate() {
        same(&format!("turn{i}"), &deep::turn(yaw, tilt), &js["turn"][i]);
    }
    solids("deep", &deep::solids(), &js["deep"]["solids"]);
    let ds = deep::start();
    same(
        "deep start",
        &[ds.x, ds.z, ds.yaw],
        &Value::from(vec![
            js["deep"]["start"]["x"].clone(),
            js["deep"]["start"]["z"].clone(),
            js["deep"]["start"]["yaw"].clone(),
        ]),
    );
}
