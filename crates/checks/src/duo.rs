//! Two fighters in one arena, each with its own weapon and its own target. Does everything still work, and who do the
//! enemies go for? (tools/checks/duo.mjs). Prints only.
use std::time::Instant;

use sim::math::V3;

use crate::fkit::sim;

#[derive(Default)]
struct Stat {
    falls: u32,
    hunted: f64,
    held: f64,
}

pub fn run() -> Result<(), String> {
    for (a0, a1) in [("sword", "gun"), ("mallet", "mines")] {
        let mut s = sim(|c| {
            c.players = 2;
            c.mobs = 6;
            c.foe = "any".into();
            c.life = 3.0;
        });
        let arms = [a0, a1];
        for (i, arm) in arms.iter().enumerate().take(s.crew.len()) {
            s.bind(i);
            s.equip(arm);
        }
        let mut stat: Vec<Stat> = s.crew.iter().map(|_| Stat::default()).collect();
        let mut giant_on = [0.0f64; 2];
        let (mut kills, mut bad, mut ms) = (0, 0, 0.0);
        let mut giant_down: Option<f64> = None;
        let steps = 120 * 60;
        for k in 0..steps {
            for (i, &arm) in arms.iter().enumerate().take(s.crew.len()) {
                s.bind(i);
                let fpos = s.f().pos;
                let near = s
                    .mobs
                    .alive()
                    .min_by(|a, b| a.pos.distance_to(fpos).total_cmp(&b.pos.distance_to(fpos)))
                    .map(|z| (z.pos, z.parts.get("torso")));
                let on_giant = i == 1 || near.is_none();
                let foe = if on_giant && s.monster.alive {
                    s.monster.pos
                } else if let Some((p, _)) = near {
                    p
                } else {
                    s.monster.pos
                };
                let mark = if on_giant {
                    Some(s.monster.body)
                } else {
                    near.and_then(|n| n.1)
                };
                let to = (foe - fpos).set_y(0.0);
                let d = to.length();
                let hip = arm == "gun" || arm == "mines";
                let want = if hip { 6.0 } else { 1.8 };
                let point = if hip { mark.map(|m| s.parts[m].mid()) } else { None };
                s.steer(
                    if (d - want).abs() < 0.5 {
                        V3::ZERO
                    } else {
                        to.normalize().scale((d - want).signum())
                    },
                    foe.set_y(if arm == "gun" { 1.2 } else { 0.0 }),
                    false,
                    false,
                    mark,
                    point,
                );
                if k % 45 == i * 20 {
                    s.use_skill("attack");
                }
                if arm == "mines" && k % 200 == 199 {
                    s.use_skill("bash");
                }
            }
            let t0 = Instant::now();
            s.step();
            ms += t0.elapsed().as_secs_f64() * 1000.0;
            for e in &s.events {
                if e.kind == "fall" || e.kind == "dragged" {
                    stat[e.who].falls += 1;
                }
                if e.kind == "zdie" {
                    kills += 1;
                }
                if e.kind == "down" && giant_down.is_none() {
                    giant_down = Some(s.time);
                }
            }
            s.events.clear();
            if let Some(f) = s.monster.foe {
                giant_on[f] += 1.0;
            }
            for z in s.mobs.alive() {
                if let Some(f) = z.foe {
                    stat[f].hunted += 1.0;
                }
            }
            for (i, c) in s.crew.iter().enumerate() {
                stat[i].held += c.f.held;
            }
            if s.crew.iter().any(|c| !c.f.pos.x.is_finite())
                || s.parts
                    .iter()
                    .any(|(_, p)| p.p.y.abs().partial_cmp(&40.0) != Some(std::cmp::Ordering::Less))
            {
                bad += 1;
            }
        }
        let steps = steps as f64;
        println!(
            "{a0} + {a1}: robots killed {kills}, giant {}, broken states {bad}, {:.2} ms a step",
            match giant_down {
                None => format!("standing, hp {:.0}", s.monster.hp),
                Some(t) => format!("killed at {t:.1} s"),
            },
            ms / steps,
        );
        for (i, t) in stat.iter().enumerate() {
            println!(
                "  player {} ({}): falls {}, robots after it on average {:.1}, holding on {:.2}, giant's target {:.0}% \
                 of the time",
                i + 1,
                arms[i],
                t.falls,
                t.hunted / steps,
                t.held / steps,
                giant_on[i] / steps * 100.0,
            );
        }
    }
    Ok(())
}
