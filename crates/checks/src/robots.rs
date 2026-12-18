//! A minute against six small robots (tools/checks/robots.mjs), the giant passive or fighting: how fast each weapon
//! clears them, how they end, and what they do to the fighter. Fails if anything ends up broken (a body more than 40 m
//! from the floor, or the fighter not finite), as the JS printed BROKEN.
//!
//! The JS drew from an unseeded Math.random, so its three runs per line differed; here each run gets its own seed.
use std::collections::BTreeMap;
use std::time::Instant;

use sim::math::V3;
use sim::{Cfg, Sim};

fn bad(s: &Sim) -> bool {
    s.parts.iter().any(|(_, p)| {
        p.rb.is_some_and(|rb| {
            let y = s.world.bodies.get(rb).map_or(0.0, |b| b.translation().y);
            y.is_nan() || y.abs() >= 40.0 // JS !(Math.abs(y) < 40)
        })
    }) || !s.f().pos.x.is_finite()
}

pub fn run() -> Result<(), String> {
    let mut broken_all = Vec::new();
    for foe in ["none", "any"] {
        for arm in ["sword", "mallet", "gun"] {
            let skills: &[&str] = match arm {
                "gun" => &["attack", "bash"],
                "sword" => &["attack", "thrust", "bash"],
                _ => &["attack", "slam", "bash"],
            };
            for &skill in skills {
                let n = 3;
                let secs = 45;
                let mut worst = 0.0f64;
                let mut ms = 0.0;
                let mut steps = 0;
                let mut kills = 0;
                let mut ends: BTreeMap<String, u32> = BTreeMap::new();
                let (mut falls, mut dragged, mut swipes, mut blocked, mut down, mut broken) = (0, 0, 0, 0, 0, 0);
                for i in 0..n {
                    let mut s = Sim::new(Cfg {
                        foe: foe.into(),
                        arm: Some(arm.into()),
                        mobs: 6,
                        life: 99999.0,
                        seed: 12345 + i * 7919,
                        ..Cfg::default()
                    });
                    for k in 0..120 * secs {
                        let (fpos, fmode, fload, queued) = {
                            let f = s.f();
                            (f.pos, f.mode, f.load, f.queued.is_some())
                        };
                        let near = s
                            .mobs
                            .alive()
                            .min_by(|a, b| a.pos.distance_to(fpos).total_cmp(&b.pos.distance_to(fpos)))
                            .map(|z| (z.pos, z.parts.get("torso")));
                        if let Some((npos, torso)) = near {
                            let to = (npos - fpos).set_y(0.0);
                            let d = to.length();
                            let want = if arm == "gun" {
                                5.0
                            } else if skill == "slam" {
                                3.5
                            } else if skill == "thrust" {
                                2.8
                            } else {
                                1.7
                            };
                            let point = if arm == "gun" {
                                torso.map(|t| s.parts[t].mid())
                            } else {
                                None
                            };
                            s.steer(
                                if (d - want).abs() < 0.4 {
                                    V3::ZERO
                                } else {
                                    to.normalize().scale((d - want).signum())
                                },
                                npos.set_y(if arm == "gun" { 1.2 } else { 0.0 }),
                                false,
                                skill == "bash" && fmode != "guard" && fload < 0.6,
                                torso,
                                point,
                            );
                            if (d - want).abs() < 1.0 && !queued && k % 30 == 0 {
                                s.use_skill(skill);
                            }
                        } else {
                            s.steer(V3::ZERO, V3::ZERO, false, false, None, None);
                        }
                        let a = Instant::now();
                        s.step();
                        let t = a.elapsed().as_secs_f64() * 1000.0;
                        ms += t;
                        steps += 1;
                        worst = worst.max(t);
                        for e in &s.events {
                            match e.kind {
                                "fall" => falls += 1,
                                "dragged" => dragged += 1,
                                "zhit" => swipes += 1,
                                "block" if e.text("what") == Some("robot") => blocked += 1,
                                "zfall" => down += 1,
                                _ => {}
                            }
                        }
                        s.events.clear();
                    }
                    kills += s.log.robots;
                    for (k, v) in &s.log.robot_ends {
                        *ends.entry(k.clone()).or_insert(0) += v;
                    }
                    broken += bad(&s) as u32;
                }
                let nf = n as f64;
                let json = format!(
                    "{{{}}}",
                    ends.iter()
                        .map(|(k, v)| format!("\"{k}\":{v}"))
                        .collect::<Vec<_>>()
                        .join(",")
                );
                let head = format!("{foe:<4} {arm} {skill}");
                println!(
                    "  {head:<20} robots ended per min {:>5.1} {json:<34} | knocked over {:>3.0} | robot hits {:>3.0} \
                     blocked {:>3.0} | fighter falls {:.1} dragged {:.1} | {:.2} ms/step, worst {:.0} {}",
                    kills as f64 / nf / secs as f64 * 60.0,
                    down as f64 / nf,
                    swipes as f64 / nf,
                    blocked as f64 / nf,
                    falls as f64 / nf,
                    dragged as f64 / nf,
                    ms / steps as f64,
                    worst,
                    if broken > 0 {
                        format!("BROKEN {broken}")
                    } else {
                        String::new()
                    },
                );
                if broken > 0 {
                    broken_all.push(format!("{head}: {broken}"));
                }
            }
        }
    }
    if broken_all.is_empty() {
        Ok(())
    } else {
        Err(format!("BROKEN: {}", broken_all.join("; ")))
    }
}
