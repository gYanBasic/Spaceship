//! The deep room (map 'deep'): can the fighter walk the spiral ramp down, does it know how high the ground under it is,
//! and what happens when it steps off into the pit (tools/checks/deep.mjs).
//!
//! The stepping stones are read from the built room (Sim::deep_solids, the JS deepSolids()). Until the real deep room
//! replaces the stand-in floor in sim.rs there is no spiral and no stones, so this check fails.
use sim::math::V3;

use crate::fkit::{root_y, sim};

/// STAND-IN until places/deep.rs exports DEEP: the numbers of src/deep.js this check walks by.
const PIT: f64 = 6.5;
const OUTER: f64 = 15.0;
const DEPTH: f64 = 24.0;

pub fn run() -> Result<(), String> {
    let mut bad = Vec::new();
    let mut fail = |msg: String| {
        println!("  FAIL {msg}");
        bad.push(msg);
    };
    let cfg = |c: &mut sim::Cfg| {
        c.map = "deep".into();
        c.foe = "none".into();
        c.mobs = 0;
    };
    let mut s = sim(cfg);
    let y = |s: &sim::Sim| root_y(s) - 1.05;
    println!(
        "start at {:.1}, {:.1}, standing at y {:.2}, ground {:.2}",
        s.f().pos.x,
        s.f().pos.z,
        y(&s),
        s.f().gy
    );
    for _ in 0..60 {
        s.step();
    }
    println!(
        "after 0.5 s: y {:.2}, ground {:.2}, standing {}",
        y(&s),
        s.f().gy,
        s.f().up
    );

    // walk the ramp: keep going round the hall's middle line, the way it descends (angle increasing)
    let mid = (PIT + OUTER) / 2.0;
    let (mut lowest, mut falls, mut t, mut last_log) = (0.0f64, 0, 0.0, 0.0);
    let mut lap = Vec::new();
    for _ in 0..120 * 70 {
        let p = s.f().pos;
        let a = p.z.atan2(p.x);
        let r = p.x.hypot(p.z);
        let tan = V3::new(-a.sin(), 0.0, a.cos());
        let inward = V3::new(-a.cos(), 0.0, -a.sin()).scale((r - mid) * 0.4);
        let wish = (tan + inward).normalize();
        s.steer(wish, p.add_scaled(wish, 4.0), false, false, None, None);
        s.step();
        t += 1.0 / 120.0;
        if !s.f().up {
            falls += 1;
        }
        lowest = lowest.min(y(&s));
        if t - last_log >= 10.0 {
            last_log = t;
            lap.push(format!("{t:.0} s: y {:.1} (ground {:.1}), r {r:.1}", y(&s), s.f().gy));
        }
        s.events.clear();
    }
    println!("walking the spiral:\n  {}", lap.join("\n  "));
    println!("  lowest {lowest:.1} m; steps spent fallen {falls}");
    if lowest > -DEPTH + 3.0 {
        fail("the fighter did not get far down the spiral".into());
    }

    // off the edge: from the top, walk straight into the pit
    let mut s2 = sim(cfg);
    for _ in 0..60 {
        s2.step();
    }
    let (mut fell, mut low) = (false, 0.0f64);
    for _ in 0..120 * 8 {
        let p = s2.f().pos;
        let inward = (-p.set_y(0.0)).normalize();
        s2.steer(
            if p.length() > 1.0 { inward } else { V3::ZERO },
            p + inward,
            false,
            false,
            None,
            None,
        );
        s2.step();
        low = low.min(root_y(&s2) - 1.05);
        if s2.events.iter().any(|e| e.kind == "fall") {
            fell = true;
        }
        s2.events.clear();
    }
    let now = root_y(&s2) - 1.05;
    println!(
        "\nwalked off into the pit: lowest {low:.1} m, now at y {now:.1} on ground {:.1}; knocked down by the fall {fell}; \
         standing {}",
        s2.f().gy,
        s2.f().up
    );
    if s2.f().up && (now - s2.f().gy).abs() > 0.3 {
        fail("standing but not on the ground".into());
    }

    // down the stepping stones: walk round the top floor to the stones' side, then hop from stone to stone
    let mut s3 = sim(cfg);
    let stones: Vec<(f64, f64, f64)> = s3
        .deep_solids
        .iter()
        .filter(|o| o.kind == "stone")
        .map(|o| (o.c[0], o.c[2], o.c[1] + o.h[1]))
        .collect();
    for _ in 0..60 {
        s3.step();
    }
    let ring = (PIT + OUTER) / 2.0 - 2.0;
    let mut k = 0;
    while k < 120 * 30 && {
        let p = s3.f().pos;
        p.z.atan2(p.x) + if p.z < 0.0 { 2.0 * std::f64::consts::PI } else { 0.0 } > 3.75
    } {
        let p = s3.f().pos;
        let a = p.z.atan2(p.x);
        let r = p.x.hypot(p.z);
        let wish =
            (V3::new(a.sin(), 0.0, -a.cos()) + V3::new(-a.cos(), 0.0, -a.sin()).scale((r - ring) * 0.4)).normalize();
        s3.steer(wish, p.add_scaled(wish, 4.0), false, false, None, None);
        s3.step();
        s3.events.clear();
        k += 1;
    }
    let (mut reached, mut jumps, mut downs) = (0, 0, 0);
    for &(sx, sz, top) in &stones {
        let mut on = false;
        let mut k = 0;
        while k < 120 * 6 && !on {
            let f = s3.f();
            let to = V3::new(sx - f.pos.x, 0.0, sz - f.pos.z);
            let d = to.length();
            let wish = if d > 0.6 { to.normalize() } else { V3::ZERO }; // let go of the keys once over the stone
            let aim = f.pos + to.set_y(0.0);
            s3.steer(wish, aim, false, false, None, None);
            let f = s3.f();
            let lv = V3::from(s3.world.bodies[f.root].linvel());
            let hs = if d > 0.01 {
                (lv.x * (sx - f.pos.x) + lv.z * (sz - f.pos.z)) / d
            } else {
                0.0
            }; // speed toward the stone
            if f.up && f.lift < 0.05 && d > 1.2 && d < hs * 0.7 + 0.2 && f.gy > top + 0.5 {
                s3.use_skill("jump"); // jump when the flight (~0.75 s down a stone) carries you there
            }
            s3.step();
            for e in &s3.events {
                if e.kind == "jump" {
                    jumps += 1;
                }
                if e.kind == "fall" {
                    downs += 1;
                }
            }
            s3.events.clear();
            let f = s3.f();
            on = f.up && f.lift < 0.1 && (f.gy - top).abs() < 0.15 && (sx - f.pos.x).hypot(sz - f.pos.z) < 0.9;
            k += 1;
        }
        if !on {
            break;
        }
        reached += 1;
        for _ in 0..30 {
            s3.step(); // settle
        }
        s3.events.clear();
    }
    let end = root_y(&s3) - 1.05;
    println!(
        "\nstepping stones: reached {reached} of {} ({jumps} jumps, knocked down {downs} times); now at y {end:.1} on \
         ground {:.1}",
        stones.len(),
        s3.f().gy
    );
    if reached < stones.len() {
        fail(format!("stopped at stone {}", reached + 1));
    }
    if bad.is_empty() {
        println!("\nall deep room checks passed");
        Ok(())
    } else {
        println!("\n{} FAILED", bad.len());
        Err(bad.join("; "))
    }
}
