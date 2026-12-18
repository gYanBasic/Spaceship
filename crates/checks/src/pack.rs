//! Six awake robots and a fighter who does not fight back (tools/checks/pack.mjs): do they come, swipe, hang on and
//! drag the fighter down? Does a block hold them off? Prints, per weapon and stance, when the first swing came and what
//! happened per minute. It measures and never fails, like the JS.
//!
//! The JS drew from an unseeded Math.random, so its three runs differed; here each run gets its own seed.
use sim::math::{V3, yaw_dir};
use sim::{Cfg, Sim};

pub fn run() -> Result<(), String> {
    for arm in ["sword", "mallet", "gun"] {
        for how in ["stand", "block", "circle"] {
            if how == "block" && arm == "gun" {
                continue;
            }
            let n = 3;
            let secs = 40;
            let mut counts: Vec<(&'static str, u32)> = Vec::new();
            let mut first = 0.0;
            for i in 0..n {
                let mut s = Sim::new(Cfg {
                    foe: "none".into(),
                    arm: Some(arm.into()),
                    mobs: 6,
                    life: 99999.0,
                    seed: 12345 + i * 7919,
                    ..Cfg::default()
                });
                for id in s.mobs.live.clone() {
                    let z = s.mobs.get_mut(id);
                    z.mode = "walk";
                    z.t = 0.0;
                }
                let root = s.monster.root;
                s.world.bodies[root].set_translation(V3::new(0.0, 3.44, -14.0).r(), true);
                for k in 0..120 * secs {
                    let fpos = s.f().pos;
                    let at = s
                        .mobs
                        .alive()
                        .min_by(|a, b| a.pos.distance_to(fpos).total_cmp(&b.pos.distance_to(fpos)))
                        .map_or(V3::ZERO, |z| z.pos);
                    s.steer(
                        if how == "circle" {
                            yaw_dir((k as f64 / 120.0) * 0.9)
                        } else {
                            V3::ZERO
                        },
                        at,
                        how == "block",
                        false,
                        None,
                        None,
                    );
                    s.step();
                    for e in &s.events {
                        let t = match e.kind {
                            "block" => {
                                if e.text("what") == Some("robot") {
                                    "blocked"
                                } else {
                                    continue;
                                }
                            }
                            "zhit" | "fall" | "dragged" | "zfall" | "zswing" => e.kind,
                            _ => continue,
                        };
                        match counts.iter_mut().find(|c| c.0 == t) {
                            Some(c) => c.1 += 1,
                            None => counts.push((t, 1)),
                        }
                        if e.kind == "zswing" && first == 0.0 {
                            first = k as f64 / 120.0;
                        }
                    }
                    s.events.clear();
                }
            }
            let name = |k: &str| match k {
                "zswing" => "swings",
                "zhit" => "landed",
                "blocked" => "blocked",
                "fall" => "fighter falls",
                "dragged" => "dragged down",
                _ => "robots knocked over",
            };
            let per = counts
                .iter()
                .map(|(k, v)| format!("{} {:.1}", name(k), *v as f64 / n as f64 / secs as f64 * 60.0))
                .collect::<Vec<_>>()
                .join(", ");
            let head = format!("{arm} {how}");
            println!("  {head:<14} first swing at {first:.1} s | per minute: {per}");
        }
    }
    Ok(())
}
