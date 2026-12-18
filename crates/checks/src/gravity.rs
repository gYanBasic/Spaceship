//! Jumping, and what changing gravity does: how high and how long a jump is at each strength, and whether the fighter,
//! the giant, the robots and loose pieces stay sane when gravity weakens, vanishes or grows (tools/checks/gravity.mjs).
//!
//! The JS seeded Math.random once (SEED, default 1) and every Sim drew from that one stream; here each Sim gets the
//! seed itself.
use sim::Sim;
use sim::math::V3;

use crate::fkit::sim;

fn hold(s: &mut Sim) {
    let aim = s.f().pos + V3::new(0.0, 0.0, -3.0);
    s.steer(V3::ZERO, aim, false, false, None, None);
}

pub fn run() -> Result<(), String> {
    let seed: u32 = std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut bad = Vec::new();
    let mut fail = |msg: String| {
        println!("  FAIL {msg}");
        bad.push(msg);
    };

    // ---- 1. a standing jump at each strength (arena, nothing else around)
    println!("jumps (arena, no monster, no robots):");
    for g in [1.5, 1.0, 0.5, 0.2, 0.0] {
        let mut s = sim(|c| {
            c.foe = "none".into();
            c.gravity = g;
            c.mobs = 0;
            c.seed = seed;
        });
        for _ in 0..120 {
            hold(&mut s);
            s.step();
        }
        s.events.clear();
        s.use_skill("jump");
        let (mut top, mut t) = (0.0f64, 0.0);
        let mut landed: Option<f64> = None;
        let mut k = 0;
        while k < 120 * 12 && landed.is_none() {
            hold(&mut s);
            s.step();
            t += 1.0 / 120.0;
            top = top.max(s.f().air);
            if s.events.iter().any(|e| e.kind == "land") {
                landed = Some(t);
            }
            s.events.clear();
            k += 1;
        }
        println!(
            "  gravity {:.0}%: highest {:.2} m, {}; standing after: {}",
            g * 100.0,
            top,
            match landed {
                None => "still in the air after 12 s".to_string(),
                Some(l) => format!("down after {l:.2} s"),
            },
            s.f().up,
        );
        if g >= 0.5 && landed.is_none() {
            fail(format!("no landing at {}%", g * 100.0));
        }
        if g == 1.0 && !(0.8..=1.5).contains(&top) {
            fail("a normal jump is not about a metre".into());
        }
    }

    // ---- 1b. zero gravity: jump, float to the roof, then Space again boosts back down
    {
        let mut s = sim(|c| {
            c.foe = "none".into();
            c.gravity = 0.0;
            c.mobs = 0;
            c.seed = seed;
        });
        for _ in 0..120 {
            hold(&mut s);
            s.step();
        }
        s.use_skill("jump");
        let mut landed: Option<f64> = None;
        let mut top = 0.0f64;
        let mut k = 0;
        while k < 120 * 15 && landed.is_none() {
            if k == 120 * 3 {
                s.use_skill("jump");
            }
            hold(&mut s);
            s.step();
            top = top.max(s.f().air);
            if s.events.iter().any(|e| e.kind == "land") {
                landed = Some(k as f64 / 120.0);
            }
            s.events.clear();
            k += 1;
        }
        println!(
            "  zero gravity, Space again after 3 s: highest {top:.2} m, {}",
            match landed {
                None => "never down".to_string(),
                Some(l) => format!("down after {l:.2} s"),
            }
        );
        if landed.is_none() {
            fail("the booster does not bring the fighter down in zero gravity".into());
        }
    }

    // ---- 2. a fight going on while gravity changes: 20 s at each strength, robots and the giant in
    for g in [0.5, 0.2, 0.0, 1.5] {
        let mut s = sim(|c| {
            c.mobs = 6;
            c.gravity = 1.0;
            c.seed = seed;
        });
        for _ in 0..120 * 3 {
            hold(&mut s);
            s.step();
            s.events.clear();
        }
        s.set_gravity(g);
        let (mut high, mut debris_high) = (0.0f64, 0.0f64);
        for k in 0..120 * 20 {
            hold(&mut s);
            if k % 150 == 0 {
                s.use_skill("attack");
            }
            s.step();
            s.events.clear();
            if k % 12 == 0 {
                for z in s.mobs.alive() {
                    high = high.max(V3::from(s.world.bodies[z.root].translation()).y);
                }
                for (_, p) in s.parts.iter() {
                    if !p.attached && p.p.y > debris_high {
                        debris_high = p.p.y;
                    }
                }
            }
        }
        let gone = s
            .parts
            .iter()
            .filter(|(_, p)| p.p.y > 60.0 || p.p.x.abs() > 200.0 || p.p.z.abs() > 200.0)
            .count();
        let nan = s.parts.iter().any(|(_, p)| !(p.p.x + p.p.y + p.p.z).is_finite());
        println!(
            "gravity {:.0}% for 20 s with a fight: fighter standing {}, at height {:.2}; giant {} at {:.2} m; robots' \
             bodies highest {:.2} m; loose pieces highest {:.1} m, flown far away {gone}; NaN {nan}",
            g * 100.0,
            s.f().up,
            s.f().air,
            if s.monster.alive { "alive" } else { "down" },
            s.monster.pos.y,
            high,
            debris_high,
        );
        if nan {
            fail("a body went to NaN".into());
        }
    }

    // ---- 3. the ship: the engine throttle sets gravity, and the field follows it
    {
        let mut s = sim(|c| {
            c.map = "ship".into();
            c.mobs = 0;
            c.foe = "none".into();
            c.seed = seed;
        });
        s.set_gravity(0.0);
        let mut seen = Vec::new();
        for k in 0..120 * 6 {
            hold(&mut s);
            s.step();
            if k % 120 == 119 {
                seen.push(format!("{:.2}", s.g_now));
            }
            s.events.clear();
        }
        println!("\nship, throttle set to 0: gravity each second {}", seen.join(", "));
        if s.g_now != 0.0 {
            fail("the ship did not reach zero gravity".into());
        }
        // STAND-IN until systems.rs lands Systems::damage: the JS broke the throttle here
        // (s.systems.damage('throttle', 1e6)); the stub graph has no throttle to break.
        s.set_gravity(1.0);
        for _ in 0..120 * 2 {
            s.step();
            s.events.clear();
        }
        println!(
            "  throttle broken, set back to 100%: gravity {:.2} (a broken throttle is stuck)",
            s.g_now
        );
    }
    if bad.is_empty() {
        println!("\nall gravity checks passed");
        Ok(())
    } else {
        println!("\n{} FAILED", bad.len());
        Err(bad.join("; "))
    }
}
