//! Where a shared game's bytes go: per message, head (JSON) vs transforms vs shapes, and which parts change shape most.
//! Ported from tools/checks/netsize.mjs.
use std::collections::BTreeMap;

use serde_json::Value;
use sim::core::Owner;
use sim::net::{Seen, encode_state};
use sim::{Cfg, Event, Sim};

use crate::systems::fixed;

/// JS `Object.entries(o).sort((a, b) => b[1] - a[1])`: the largest first, ties in the order first met.
fn largest(o: &[(String, usize)]) -> Vec<(String, usize)> {
    let mut v = o.to_vec();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}
fn add(o: &mut Vec<(String, usize)>, k: &str, n: usize) {
    match o.iter_mut().find(|(key, _)| key == k) {
        Some(e) => e.1 += n,
        None => o.push((k.to_string(), n)),
    }
}

pub fn run() -> Result<(), String> {
    let mut sim = Sim::new(Cfg {
        players: 2,
        mobs: 6,
        ..Cfg::default()
    });
    let mut seen = Seen::new();
    let mut why: Vec<(String, usize)> = Vec::new();
    let mut part: Vec<(String, usize)> = Vec::new();
    let mut evs: Vec<(String, usize)> = Vec::new();
    let (mut head, mut total, mut shapes, mut msgs) = (0usize, 0usize, 0usize, 0usize);
    let mut ev: Vec<Event> = Vec::new();
    sim.cfg.foe = "any".into();
    for k in 0..30 * 120 {
        if k % 120 == 0 {
            sim.bind(0);
            sim.use_skill("attack");
        }
        sim.step();
        ev.append(&mut sim.events);
        if k % 4 != 0 {
            continue;
        }
        for (_, p) in sim.parts.iter() {
            if seen.shape.contains_key(&p.id) && seen.shape.get(&p.id) != Some(&p.version) {
                let o = match p.owner {
                    Owner::F => "F",
                    Owner::M => "M",
                    Owner::Z => "Z",
                    Owner::D => "D",
                };
                add(&mut why, &format!("{o}:{}", p.role), 1);
            }
        }
        let before: BTreeMap<u32, u32> = seen.shape.clone();
        let buf = encode_state(&mut sim, 0, &mut seen, &ev);
        let n = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
        ev.clear();
        msgs += 1;
        total += buf.len();
        head += n;
        let h: Value = serde_json::from_slice(&buf[4..4 + n]).map_err(|e| e.to_string())?;
        // JS key order (serde_json's map is sorted)
        for key in [
            "t", "me", "cfg", "shut", "sys", "crew", "M", "mobs", "bolts", "charges", "rack", "meta", "ev",
        ] {
            if let Some(v) = h.get(key) {
                add(&mut part, key, v.to_string().len());
            }
        }
        for e in h["ev"].as_array().into_iter().flatten() {
            add(&mut evs, e["type"].as_str().unwrap_or(""), e.to_string().len());
        }
        shapes += sim
            .parts
            .iter()
            .filter(|(_, p)| before.get(&p.id) != Some(&p.version))
            .count();
    }
    let kb = |b: usize| fixed(b as f64 / msgs as f64 / 1024.0, 2);
    println!(
        "per message: {} KB, head {} KB, shapes/msg {}, parts {}",
        kb(total),
        kb(head),
        fixed(shapes as f64 / msgs as f64, 1),
        sim.parts.len()
    );
    let list = |o: &[(String, usize)], top: usize, avg: bool| {
        largest(o)
            .into_iter()
            .take(top)
            .map(|(k, v)| {
                let v = if avg {
                    (v as f64 / msgs as f64).round() as usize
                } else {
                    v
                };
                format!("{k}: {v}")
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!("reshaped: [{}]", list(&why, 12, false));
    let per_key: Vec<String> = part
        .iter()
        .map(|(k, v)| format!("{k}: {}", (*v as f64 / msgs as f64).round()))
        .collect();
    println!("head bytes per message: {{ {} }}", per_key.join(", "));
    println!("event bytes per message: {{ {} }}", list(&evs, 8, true));
    Ok(())
}
