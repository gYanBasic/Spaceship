//! Every map builds and runs: for each map (arena, ship, deep, hall), a fresh Sim stepped through 10 s of game time with
//! no input. Prints what is in the world and how long a step takes; fails on a panic or a position that is not finite.
use std::panic::AssertUnwindSafe;
use std::time::Instant;

use sim::{Cfg, Sim};

pub fn run() -> Result<(), String> {
    let mut bad = Vec::new();
    for map in ["arena", "ship", "deep", "hall"] {
        let out = std::panic::catch_unwind(AssertUnwindSafe(|| boot(map)));
        match out {
            Ok(Ok(line)) => println!("  {line}"),
            Ok(Err(why)) => {
                println!("  {map:<6} FAIL {why}");
                bad.push(format!("{map}: {why}"));
            }
            Err(_) => {
                println!("  {map:<6} FAIL panicked");
                bad.push(format!("{map}: panicked"));
            }
        }
    }
    if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
}

fn boot(map: &str) -> Result<String, String> {
    let t0 = Instant::now();
    let mut s = Sim::new(Cfg {
        map: map.into(),
        mobs: 6,
        ..Cfg::default()
    });
    let built = t0.elapsed().as_secs_f64() * 1000.0;
    let steps = 120 * 10;
    let mut events = 0;
    let mut worst = 0.0f64;
    let t1 = Instant::now();
    for _ in 0..steps {
        let t = Instant::now();
        s.step();
        worst = worst.max(t.elapsed().as_secs_f64() * 1000.0);
        events += s.events.len();
        s.events.clear();
    }
    let per = t1.elapsed().as_secs_f64() * 1000.0 / steps as f64;
    for (id, p) in s.parts.iter() {
        if !(p.p.x.is_finite() && p.p.y.is_finite() && p.p.z.is_finite()) {
            return Err(format!("part {} ({}) at {:?}", id.0, p.role, p.p));
        }
    }
    let f = s.f();
    if !(f.pos.x.is_finite() && f.pos.z.is_finite() && f.air.is_finite()) {
        return Err(format!("fighter at {:?}", f.pos));
    }
    Ok(format!(
        "{map:<6} built {built:6.1} ms | {:>4} bodies {:>4} colliders {:>3} parts | {:.1} s: {:.3} ms a step (worst {:.2}) | \
         {} events | fighter {:.2}, {:.2}, {:.2} up {} | giant {:.2}, {:.2} alive {}",
        s.world.bodies.len(),
        s.world.colliders.len(),
        s.parts.len(),
        s.time,
        per,
        worst,
        events,
        f.pos.x,
        f.air,
        f.pos.z,
        f.up,
        s.monster.pos.x,
        s.monster.pos.z,
        s.monster.alive,
    ))
}
