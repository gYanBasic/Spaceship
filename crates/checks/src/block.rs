//! The same blow against: no block, a reflex block, a held block aimed badly, a held block aimed right at it
//! (tools/checks/block.mjs). Prints only.
use sim::math::{V3, yaw_dir, yaw_of};

use crate::fkit::{Tally, sim, steer};

pub fn run() -> Result<(), String> {
    for arm in ["sword", "mallet", "gun"] {
        for foe in ["claw", "wing", "tail"] {
            for (name, hold, off) in [
                ("reflex", false, 0.0),
                ("reflex, 70 deg off", false, 1.2),
                ("held, 70 deg off", true, 1.2),
                ("held, at it", true, 0.0),
            ] {
                let n = 24;
                let mut seen = Tally::default();
                let (mut falls, mut mv, mut shock, mut _hits) = (0, 0.0, 0.0, 0);
                for i in 0..n {
                    let mut s = sim(|c| {
                        c.foe = foe.into();
                        c.arm = Some(arm.into());
                    });
                    let mut k = 0;
                    while k < 360 + i * 9 && s.f().pos.distance_to(s.monster.pos.set_y(0.0)) > 3.6 {
                        let wish = (s.monster.pos - s.f().pos).set_y(0.0).normalize();
                        let aim = s.monster.pos.set_y(0.0);
                        steer(&mut s, wish, aim);
                        s.step();
                        s.events.clear();
                        k += 1;
                    }
                    s.log.shield.clear();
                    s.log.shock = 0.0;
                    let a = s.f().pos;
                    let (mut far, mut hit, mut fell) = (0.0f64, false, false);
                    for _ in 0..480 {
                        let yaw = match s.f().coming {
                            Some(t) => t.yaw,
                            None => yaw_of(s.monster.pos - s.f().pos),
                        } + off;
                        let aim = s.f().pos.add_scaled(yaw_dir(yaw), 4.0);
                        s.steer(V3::ZERO, aim, hold, false, None, None);
                        s.step();
                        for e in &s.events {
                            if e.kind == "fall" {
                                fell = true;
                            }
                            if ["block", "thud"].contains(&e.kind) {
                                hit = true;
                            }
                        }
                        s.events.clear();
                        far = far.max(s.f().pos.distance_to(a));
                        if fell {
                            break;
                        }
                    }
                    falls += fell as i32;
                    mv += far;
                    shock += s.log.shock;
                    _hits += hit as i32;
                    // each kind of block once per fight, in first-seen order (a JS Set)
                    let mut order: Vec<&str> = Vec::new();
                    for x in s.log.shield.iter().filter_map(|x| x.split(' ').next()) {
                        if !order.contains(&x) {
                            order.push(x);
                        }
                    }
                    for x in order {
                        seen.add(x, 1.0);
                    }
                }
                println!(
                    "{:<7} {:<5} {:<19} falls {falls:>2}/{n}  jolt {:.1}  pushed {:.1} m  {}",
                    arm,
                    foe,
                    name,
                    shock / n as f64,
                    mv / n as f64,
                    seen.json(),
                );
            }
        }
    }
    Ok(())
}
