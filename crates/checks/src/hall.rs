//! The great hall (map 'hall'): the fighter starts on the terrace, walks the long bridge to the ring round the tower,
//! and drops onto the balcony beside the bridge (tools/checks/hall.mjs). Until the real hall replaces the stand-in floor
//! in sim.rs, this check fails.
use sim::math::V3;

use crate::fkit::{root_y, sim};

/// STAND-IN until places/hall.rs exports HALL: the numbers of src/hall.js this check walks by.
const RING: [f64; 2] = [20.0, 27.0];
const TERRACE: f64 = 150.0;

pub fn run() -> Result<(), String> {
    let mut bad = Vec::new();
    let mut fail = |msg: String| {
        println!("  FAIL {msg}");
        bad.push(msg);
    };
    let cfg = |c: &mut sim::Cfg| {
        c.map = "hall".into();
        c.foe = "none".into();
        c.mobs = 0;
    };
    let y = |s: &sim::Sim| root_y(s) - 1.05;
    let mut s = sim(cfg);
    for _ in 0..60 {
        s.step();
    }
    let f = s.f();
    println!(
        "start {:.1}, {:.1}: y {:.2} on ground {:.2}, standing {}",
        f.pos.x,
        f.pos.z,
        y(&s),
        f.gy,
        f.up
    );
    if !f.up || f.gy.abs() > 0.05 {
        fail("not standing on the terrace".into());
    }

    // walk to the tower along the bridge
    let t0 = s.time;
    let mut lowest = 0.0f64;
    let mut k = 0;
    while k < 120 * 60 && s.f().pos.x.hypot(s.f().pos.z) > (RING[0] + RING[1]) / 2.0 {
        let p = s.f().pos;
        let inward = (-p.set_y(0.0)).normalize();
        s.steer(inward, p.add_scaled(inward, 4.0), false, false, None, None);
        s.step();
        lowest = lowest.min(y(&s));
        s.events.clear();
        k += 1;
    }
    let f = s.f();
    let r = f.pos.x.hypot(f.pos.z);
    println!(
        "walked the bridge in {:.1} s: now {r:.1} m from the middle, ground {:.2}, lowest {lowest:.2}, standing {}",
        s.time - t0,
        f.gy,
        f.up
    );
    if r > RING[1] || lowest < -0.3 {
        fail("did not reach the ring along the bridge".into());
    }

    // a step off the bridge onto the balcony
    let mut s2 = sim(cfg);
    for _ in 0..60 {
        s2.step();
    }
    let out = s2.f().pos.set_y(0.0).normalize();
    let side = V3::new(-out.z, 0.0, out.x);
    let mut landed: Option<f64> = None;
    for _ in 0..120 * 20 {
        let p = s2.f().pos;
        let rr = p.x.hypot(p.z);
        let wish = if rr > TERRACE - 26.0 { -out } else { side };
        s2.steer(wish, p.add_scaled(wish, 4.0), false, false, None, None);
        s2.step();
        let f = s2.f();
        if f.gy < -2.0 && f.up && f.lift < 0.1 {
            landed = Some(f.gy);
            break;
        }
        s2.events.clear();
    }
    println!(
        "stepped off the bridge: {}",
        match landed {
            None => "never landed below".to_string(),
            Some(g) => format!("landed on ground {g:.2}"),
        }
    );
    if landed.is_none_or(|g| g < -3.0) {
        fail("did not land on the balcony".into());
    }
    if bad.is_empty() {
        println!("\nall great hall checks passed");
        Ok(())
    } else {
        println!("\n{} FAILED", bad.len());
        Err(bad.join("; "))
    }
}
