//! The ship's conduits on their own (no Sim, no drawing): where each link runs, what carries it, and that nothing lies
//! where it should not. Checks: every link with a body is laid; bodies never sit inside a machine; floor-level pieces
//! only (all below the cutaway's wall stub); the same input always gives the same conduits.
//! Ported from tools/checks/conduits.mjs; it prints the same lines.
use std::time::Instant;

use sim::conduits::{LinkIn, carrier_of, conduits_for, hints_for, lay_conduits};
use sim::map::map_named;
use sim::systems::{Systems, js_num};

use crate::systems::fixed;

pub fn run() -> Result<(), String> {
    let map = map_named("ship").ok_or("no ship map")?;
    let sys = Systems::new();
    let t0 = Instant::now();
    let links = sys.links();
    let c = conduits_for(&map, &links);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    let mut bad = Vec::new();
    let mut fail = |s: String| {
        println!("  FAIL {s}");
        bad.push(s);
    };
    let place = |x: f64, z: f64| {
        if let Some(d) = map.door_at(x, z) {
            return format!("door:{}", map.doors[d].id);
        }
        if map.rooms.is_empty() {
            "?".into()
        } else {
            map.rooms[map.near_room(x, z)].id.clone()
        }
    };
    for k in &c.list {
        let len = k.segs.iter().fold(0.0, |s, q| s + q.len);
        // length by kind, in the order kinds first appear, each sum rounded to a tenth as it grows (as the JS did)
        let mut kinds: Vec<(&str, f64)> = Vec::new();
        for s in &k.segs {
            match kinds.iter_mut().find(|(n, _)| *n == s.kind) {
                Some(e) => e.1 = fixed(e.1 + s.len, 1).parse().unwrap(),
                None => kinds.push((s.kind, fixed(s.len, 1).parse().unwrap())),
            }
        }
        let kinds = format!(
            "{{{}}}",
            kinds
                .iter()
                .map(|(n, v)| format!("\"{n}\":{}", js_num(*v)))
                .collect::<Vec<_>>()
                .join(",")
        );
        let mut rooms: Vec<&str> = Vec::new();
        for s in &k.segs {
            if let Some(r) = &s.room
                && rooms.last() != Some(&r.as_str())
            {
                rooms.push(r);
            }
        }
        println!(
            "{:<34} {:<5} {:>5} m  {kinds}",
            k.key,
            k.carrier.unwrap_or("-"),
            fixed(len, 1)
        );
        println!("{:<34} via {}", "", rooms.join(" > "));
        if k.pts.iter().any(|p| p.y > 0.45) {
            fail(format!("{}: above the wall stub", k.key));
        }
    }
    for (i, l) in links.iter().enumerate() {
        if carrier_of(&l.flow).is_some() && c.by_key(&format!("{i}:{}>{}", l.from, l.to)).is_none() {
            fail(format!("link {i} {}>{} not laid", l.from, l.to));
        }
    }
    // bodies never inside a machine or prop box (ports end on the face)
    let boxes: Vec<_> = map.machines.iter().chain(map.props.iter()).map(|m| m.bx).collect();
    for r in &c.runs {
        if r.mount == "port" {
            continue;
        }
        let mut t = 0.0;
        while t <= 1.0 {
            let x = r.a.x + (r.b.x - r.a.x) * t;
            let z = r.a.z + (r.b.z - r.a.z) * t;
            if boxes
                .iter()
                .any(|b| x > b.x0 + 0.01 && x < b.x1 - 0.01 && z > b.z0 + 0.01 && z < b.z1 - 0.01)
            {
                fail(format!(
                    "run {} {} at {},{} inside a machine",
                    r.carrier,
                    r.mount,
                    fixed(x, 2),
                    fixed(z, 2)
                ));
            }
            t += 0.1;
        }
    }
    let mut by_carrier: Vec<(String, usize)> = Vec::new();
    for r in &c.runs {
        let k = format!("{} {}", r.carrier, r.mount);
        match by_carrier.iter_mut().find(|(n, _)| *n == k) {
            Some(e) => e.1 += 1,
            None => by_carrier.push((k, 1)),
        }
    }
    println!(
        "runs {} {{{}}}",
        c.runs.len(),
        by_carrier
            .iter()
            .map(|(k, n)| format!("\"{k}\":{n}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    println!(
        "widest tray {} cables",
        c.runs
            .iter()
            .filter(|r| r.carrier == "tray")
            .map(|r| r.members.len())
            .max()
            .unwrap_or(0)
    );
    let shared: Vec<_> = c.runs.iter().filter(|r| r.off != 0.0).collect();
    println!(
        "pieces moved aside to share a cell {} {}",
        shared.len(),
        shared
            .iter()
            .map(|r| format!("{}@{}", r.carrier, place(r.a.x, r.a.z)))
            .collect::<Vec<_>>()
            .join(" ")
    );
    // the same again, laid fresh: identical
    let again = lay_conduits(
        &map,
        &c.list
            .iter()
            .map(|k| LinkIn {
                key: k.key.clone(),
                link: k.link,
                from: k.from.clone(),
                to: k.to.clone(),
                flow: k.flow.clone(),
            })
            .collect::<Vec<_>>(),
        &hints_for(&map),
    );
    if again.runs != c.runs {
        fail("not the same when laid again".into());
    }
    println!(
        "laid in {} ms; {}",
        fixed(ms, 0),
        if bad.is_empty() {
            "all fine".to_string()
        } else {
            format!("{} FAILED", bad.len())
        }
    );
    if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
}
