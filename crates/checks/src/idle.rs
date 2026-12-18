//! tools/checks/idle.mjs: the player never attacks: the monster must never be marked. Then: player attacks: it must be.
//! The JS only printed; HANDOFF's last result is zero cubes for standing, running, blocking, dodging and bashing. Here
//! the rule in the file's first line is also checked: any cube destroyed or marked without an attack is a failure.
use sim::core::Owner;
use sim::math::V3;
use sim::{Cfg, Sim};

pub fn run() -> Result<(), String> {
    let mut bad = Vec::new();
    for mode in [
        "stand close",
        "run through",
        "block",
        "dodge",
        "bash only",
        "attack",
        "slam",
    ] {
        let mut cut = 0;
        let mut marks = 0;
        let mut brush = 0;
        let mut steps = 0;
        let mut falls = 0;
        let mut chop = 0;
        for _ in 0..6 {
            let mut s = Sim::new(Cfg {
                life: 99999.0,
                foe: "any".into(),
                arm: Some(if mode == "slam" { "mallet" } else { "sword" }.into()),
                ..Cfg::default()
            });
            for k in 0..2400 {
                let mut to = (s.monster.pos - s.f().pos).set_y(0.0);
                let go = if mode == "run through" { true } else { to.length() > 1.9 };
                if mode == "run through" && k % 360 > 180 {
                    to = to.negate();
                }
                let aim = s.monster.pos.set_y(0.0);
                s.steer(
                    if go { to.normalize() } else { V3::ZERO },
                    aim,
                    mode == "block",
                    false,
                    None,
                    None,
                );
                if k % 60 == 0 {
                    if mode == "dodge" {
                        s.use_skill("dodge");
                    }
                    if mode == "bash only" {
                        s.use_skill("bash");
                    }
                    if mode == "attack" || mode == "slam" {
                        s.use_skill(mode);
                    }
                }
                s.step();
                steps += 1;
                if s.f().mode == "chop" {
                    chop += 1;
                }
                for e in &s.events {
                    if e.kind == "fall" {
                        falls += 1;
                    }
                }
                s.events.clear();
                if k % 40 == 0 {
                    for (_, p) in s.parts.iter() {
                        if p.owner == Owner::M {
                            marks += p.grid.parted.iter().filter(|&&q| q != 0).count();
                        }
                    }
                }
            }
            cut += s.log.cut;
            brush += s.f().brushed;
        }
        println!(
            "{:<12} cubes destroyed {} cubes marked {} chops {} time blade is against the monster {:.1}% falls/min {:.1}",
            mode,
            cut,
            marks,
            chop,
            (100.0 * brush as f64) / steps as f64,
            falls as f64 / 2.0,
        );
        if !["attack", "slam"].contains(&mode) && (cut > 0 || marks > 0) {
            bad.push(format!(
                "{mode}: {cut} cubes destroyed, {marks} marked without an attack"
            ));
        }
    }
    if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
}
