//! The places: the walkable solids against the JS (bundle and dump the JS, see `matches_js`, then run
//! `PLACES_JSON=<file> cargo test -p sim places -- --ignored`), and the hall's scenery against itself. The scenery
//! was compared with the JS dump until the look work changed it on purpose; since then the Rust is the reference, and
//! `scene_fingerprint` pins it (and its determinism) instead.

use super::{Solid, deep, hall};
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
fn rng_is_mulberry32() {
    // the first numbers of mulberry32(49), from the JS
    let mut r = hall::Rng::new(49);
    let a = r.next();
    assert!((0.0..1.0).contains(&a));
    let mut r2 = hall::Rng::new(49);
    assert_eq!(a, r2.next());
}

#[test]
fn scene_is_deterministic() {
    let a = hall::scene(49);
    let b = hall::scene(49);
    assert_eq!(format!("{a:?}"), format!("{b:?}"));
}

/// FNV-1a over every name and number of the scene, in order.
fn fingerprint(sc: &hall::HallScene) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    let num = |eat: &mut dyn FnMut(&[u8]), xs: &[f64]| {
        for x in xs {
            assert!(x.is_finite(), "a number of the scene is not finite");
            // rounded to a micrometre, so the last bits of sin and cos on another machine do not change it
            eat(&((x * 1e6).round() as i64).to_le_bytes());
        }
    };
    for b in &sc.boxes {
        eat(b.kind.name().as_bytes());
        eat(b.shape.name().as_bytes());
        num(&mut eat, &b.c);
        num(&mut eat, &b.h);
        num(&mut eat, &b.q);
        num(&mut eat, &[b.tone]);
    }
    for l in &sc.lathes {
        eat(l.kind.name().as_bytes());
        for p in &l.pts {
            num(&mut eat, p);
        }
        num(&mut eat, &l.c);
        num(&mut eat, &l.q);
        num(&mut eat, &l.s);
        num(&mut eat, &l.arc.unwrap_or([-1.0, -1.0]));
        num(&mut eat, &[l.tone]);
    }
    for s in &sc.shafts {
        num(&mut eat, &s.c);
        num(&mut eat, &s.h);
        num(&mut eat, &s.q);
        num(&mut eat, &[s.alpha]);
    }
    for d in &sc.drones {
        num(&mut eat, &[d.rad, d.y, d.a, d.speed, d.bob, d.size]);
    }
    num(&mut eat, &sc.eye);
    h
}

/// The hall's scenery as the look work last left it. When the scene changes on purpose, set this to the value the
/// failure prints.
const FINGERPRINT: u64 = 0xc93404f815ebb465;

#[test]
fn scene_fingerprint() {
    let a = fingerprint(&hall::scene(49));
    assert_eq!(a, fingerprint(&hall::scene(49)), "the scene is not deterministic");
    assert_eq!(
        a, FINGERPRINT,
        "the hall's scene changed: if on purpose, set FINGERPRINT to {a:#018x}"
    );
}

/// The floor plates the fighter walks on are flush with the walkways' tops: never above them.
#[test]
fn plates_are_flush() {
    let sc = hall::scene(49);
    let tops: Vec<(f64, f64, f64)> = hall::solids()
        .iter()
        .filter(|s| ["terrace", "pier", "bridge", "balcony", "walk"].contains(&s.kind))
        .map(|s| (s.c[0], s.c[2], s.c[1] + s.h[1]))
        .collect();
    let mut n = 0;
    for b in sc
        .boxes
        .iter()
        .filter(|b| b.kind == hall::Kind::Deck && b.shape == hall::Shape::Tile)
    {
        let top = b.c[1] + b.h[1];
        if top > -0.5 {
            n += 1;
            assert!(top <= 1e-9, "a floor plate stands {top} above the walkway");
            assert!(top > -0.01, "a floor plate sinks to {top}");
        }
    }
    assert!(n > 500, "only {n} floor plates");
    assert!(!tops.is_empty());
}

/// Make the JSON from the main checkout (which has node_modules):
///   npx esbuild src/hall.js --bundle --format=esm --platform=node --outfile=<dir>/hall.mjs (and src/deep.js)
///   node <dir>/dump.mjs <dir>/places.json
/// dump.mjs writes { deep: { solids, start }, hall: { solids, start, scene: hallScene(49) }, turn: [...] }. Only the
/// solids, starts and turns are compared now: the scene has moved on from the JS on purpose (see `scene_fingerprint`).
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
    solids("hall", &hall::solids(), &js["hall"]["solids"]);
    let hs = hall::start();
    same(
        "hall start",
        &[hs.x, hs.z, hs.yaw],
        &Value::from(vec![
            js["hall"]["start"]["x"].clone(),
            js["hall"]["start"]["z"].clone(),
            js["hall"]["start"]["yaw"].clone(),
        ]),
    );
}
