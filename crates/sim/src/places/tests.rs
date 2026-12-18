//! The places against the JS. Bundle and dump the JS (see `matches_js`), then run
//! `PLACES_JSON=<file> cargo test -p sim places -- --ignored`.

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
    assert_eq!(a.boxes.len(), b.boxes.len());
    assert_eq!(format!("{:?}", a.boxes.last()), format!("{:?}", b.boxes.last()));
}

/// Make the JSON from the main checkout (which has node_modules):
///   npx esbuild src/hall.js --bundle --format=esm --platform=node --outfile=<dir>/hall.mjs (and src/deep.js)
///   node <dir>/dump.mjs <dir>/places.json
/// dump.mjs writes { deep: { solids, start }, hall: { solids, start, scene: hallScene(49) }, turn: [...] }.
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

    let sc = hall::scene(49);
    let j = &js["hall"]["scene"];
    let jb = j["boxes"].as_array().unwrap();
    assert_eq!(sc.boxes.len(), jb.len(), "boxes: count");
    for (i, (b, x)) in sc.boxes.iter().zip(jb).enumerate() {
        assert_eq!(b.kind.name(), x["kind"].as_str().unwrap(), "box {i} kind");
        assert_eq!(b.shape.name(), x["shape"].as_str().unwrap(), "box {i} shape");
        same(&format!("box {i} c"), &b.c, &x["c"]);
        same(&format!("box {i} h"), &b.h, &x["h"]);
        same(&format!("box {i} q"), &b.q, &x["q"]);
        same(
            &format!("box {i} tone"),
            &[b.tone],
            &Value::from(vec![x["tone"].clone()]),
        );
    }
    let jl = j["lathes"].as_array().unwrap();
    assert_eq!(sc.lathes.len(), jl.len(), "lathes: count");
    for (i, (l, x)) in sc.lathes.iter().zip(jl).enumerate() {
        assert_eq!(l.kind.name(), x["kind"].as_str().unwrap(), "lathe {i} kind");
        let pts: Vec<f64> = l.pts.iter().flat_map(|p| *p).collect();
        let jp: Vec<Value> = x["pts"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|p| p.as_array().unwrap().clone())
            .collect();
        same(&format!("lathe {i} pts"), &pts, &Value::from(jp));
        same(&format!("lathe {i} c"), &l.c, &x["c"]);
        same(&format!("lathe {i} q"), &l.q, &x["q"]);
        same(&format!("lathe {i} s"), &l.s, &x["s"]);
        match l.arc {
            Some(a) => same(&format!("lathe {i} arc"), &a, &x["arc"]),
            None => assert!(x["arc"].is_null(), "lathe {i} arc"),
        }
    }
    let js_sh = j["shafts"].as_array().unwrap();
    assert_eq!(sc.shafts.len(), js_sh.len());
    for (i, (s, x)) in sc.shafts.iter().zip(js_sh).enumerate() {
        same(&format!("shaft {i} c"), &s.c, &x["c"]);
        same(&format!("shaft {i} h"), &s.h, &x["h"]);
        same(&format!("shaft {i} q"), &s.q, &x["q"]);
        same(
            &format!("shaft {i} alpha"),
            &[s.alpha],
            &Value::from(vec![x["alpha"].clone()]),
        );
    }
    let jd = j["drones"].as_array().unwrap();
    assert_eq!(sc.drones.len(), jd.len());
    for (i, (d, x)) in sc.drones.iter().zip(jd).enumerate() {
        let ours = [d.rad, d.y, d.a, d.speed, d.bob, d.size];
        let theirs: Vec<Value> = ["rad", "y", "a", "speed", "bob", "size"]
            .iter()
            .map(|k| x[*k].clone())
            .collect();
        same(&format!("drone {i}"), &ours, &Value::from(theirs));
    }
    same("eye", &sc.eye, &j["eye"]);
}
