//! Each weapon: how long to kill, what it does on the way, and what the killing blow leaves behind
//! (tools/checks/arms.mjs). Prints one line per weapon and skill, as the JS does; fails only where the JS prints BROKEN
//! (a body thrown out of the world or a fighter whose place is not a number).
//!
//! The JS drew fresh dice in every run (Math.random); here each of the N runs gets its own seed (12345 + i), so the
//! runs differ the same way and the whole check is still the same every time.
use std::time::Instant;

use sim::core::Owner;
use sim::math::V3;
use sim::{Cfg, Sim};

/// JSON.stringify of a count per name, in the order the names first came.
pub fn json(m: &[(String, u32)]) -> String {
    let inner: Vec<String> = m.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
    format!("{{{}}}", inner.join(","))
}
pub fn bump(m: &mut Vec<(String, u32)>, k: &str) {
    match m.iter_mut().find(|(n, _)| n == k) {
        Some(e) => e.1 += 1,
        None => m.push((k.to_string(), 1)),
    }
}

/// Something has left the world: a body far out of it, or not a number.
fn bad(s: &Sim) -> bool {
    for (_, p) in s.parts.iter() {
        if let Some(rb) = p.rb {
            let t = V3::from(s.world.bodies[rb].center_of_mass());
            if !(t.x + t.y + t.z).is_finite() || t.y.abs() > 30.0 {
                println!(
                    "stray {} {} {} {} {} {:?} {} {} {}",
                    p.role,
                    p.limb.map_or("undefined", |l| s.monster.limbs[l].name),
                    p.grid.count,
                    p.attached,
                    p.joint.is_some(),
                    s.log.finish,
                    t.x,
                    t.y,
                    t.z
                );
                return true;
            }
        }
    }
    !s.f().pos.x.is_finite()
}

pub fn run() -> Result<(), String> {
    let mut broken = Vec::new();
    let plan: [(&str, &[&str]); 3] = [
        ("sword", &["attack", "bash", "thrust"]),
        ("mallet", &["attack", "bash", "slam"]),
        ("gun", &["attack", "bash"]),
    ];
    for (arm, skills) in plan {
        for &skill in skills {
            let n = 8;
            let (mut killed, mut topple, mut stagger, mut fall, mut nbad) = (0u32, 0u32, 0u32, 0u32, 0u32);
            let mut kinds: Vec<(String, u32)> = Vec::new();
            let (mut secs, mut pieces, mut big, mut worst, mut gone) = (0.0, 0usize, 0usize, 0.0f64, 0.0);
            for i in 0..n {
                let mut s = Sim::new(Cfg {
                    foe: "any".into(),
                    arm: Some(arm.into()),
                    seed: 12345 + i,
                    ..Cfg::default()
                });
                let mut t = 0u32;
                let mut dead: i64 = -1;
                let start: usize = s
                    .parts
                    .iter()
                    .filter(|(_, p)| p.owner == Owner::M)
                    .map(|(_, p)| p.grid.count)
                    .sum();
                let mut k: i64 = 0;
                while k < 120 * 150 && (dead < 0 || k < dead + 360) {
                    let m = s.monster.pos;
                    let fpos = s.f().pos;
                    let to = (m - fpos).set_y(0.0);
                    let want = if skill == "slam" {
                        5.0
                    } else if arm == "gun" {
                        7.0
                    } else {
                        2.7
                    };
                    let far = to.length() - want;
                    let wish = if dead >= 0 {
                        V3::ZERO
                    } else if fpos.length() > 17.0 {
                        (-fpos).normalize()
                    } else if far.abs() < 0.3 {
                        V3::ZERO
                    } else {
                        to.normalize().scale(far.signum())
                    };
                    let hold = skill == "bash" && s.f().mode != "guard" && s.f().load < 0.95;
                    let body = s.monster.body;
                    s.steer(wish, m.set_y(0.0), false, hold, Some(body), Some(m.set_y(m.y + 0.6)));
                    if dead < 0
                        && s.f().queued.is_none()
                        && (!["slam", "thrust"].contains(&skill) || k % 150 == 0)
                        && ((arm == "gun" && skill == "attack") || far.abs() < 0.8 || skill == "slam")
                    {
                        s.use_skill(skill);
                    }
                    let a = Instant::now();
                    s.step();
                    worst = worst.max(a.elapsed().as_secs_f64() * 1000.0);
                    t += 1;
                    for e in &s.events {
                        match e.kind {
                            "killed" => killed += 1,
                            "topple" => topple += 1,
                            "stagger" => stagger += 1,
                            "fall" => fall += 1,
                            "bad" => nbad += 1,
                            _ => {}
                        }
                    }
                    s.events.clear();
                    if !s.monster.alive && dead < 0 {
                        dead = k;
                        killed += 1;
                        secs += t as f64 / 120.0;
                        bump(&mut kinds, s.log.finish.as_deref().unwrap_or("other"));
                    }
                    k += 1;
                }
                if bad(&s) {
                    nbad += 1;
                }
                if dead >= 0 {
                    let d: Vec<_> = s
                        .parts
                        .iter()
                        .filter(|(_, p)| p.owner != Owner::F)
                        .map(|(_, p)| p)
                        .collect();
                    pieces += d.len();
                    big += d.iter().filter(|p| p.grid.count > 300).count();
                    gone += 1.0 - d.iter().map(|p| p.grid.count).sum::<usize>() as f64 / start as f64;
                }
            }
            let per = |x: f64| x / killed.max(1) as f64;
            let name = format!("{arm} {skill}");
            println!(
                "{name:<15} kills {killed}/{n} in {:>3} s | ends by {} | pieces after {:.0} (big {:.0}) burned away {:.0}% | staggers {:.1} topples {:.1} falls {:.1} {} | worst step {:.0} ms",
                format!("{:.0}", per(secs)),
                json(&kinds),
                per(pieces as f64),
                per(big as f64),
                per(100.0 * gone),
                stagger as f64 / n as f64,
                topple as f64 / n as f64,
                fall as f64 / n as f64,
                if nbad > 0 {
                    format!("BROKEN {nbad}")
                } else {
                    String::new()
                },
                worst,
            );
            if nbad > 0 {
                broken.push(format!("{name}: BROKEN {nbad}"));
            }
        }
    }
    if broken.is_empty() {
        Ok(())
    } else {
        Err(broken.join("; "))
    }
}
