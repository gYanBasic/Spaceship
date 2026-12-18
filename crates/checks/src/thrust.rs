//! The sword thrust from a few distances: does it reach, hit, run through, and come back cleanly? And Q does nothing
//! with the gun (tools/checks/thrust.mjs). Prints only.
use sim::math::V3;

use crate::fkit::{Tally, sim, steer};

pub fn run() -> Result<(), String> {
    for (foe, start) in [("none", 4.5), ("none", 3.0), ("none", 6.0), ("any", 4.5)] {
        let n = 12;
        let (mut hits, mut fell) = (0, 0);
        let mut how = Tally::default();
        let (mut moved, mut harm, mut dur) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let mut s = sim(|c| {
                c.foe = foe.into();
                c.life = 99999.0;
            });
            let mut k = 0;
            while k < 400 && s.f().pos.distance_to(s.monster.pos.set_y(0.0)) > start {
                let wish = (s.monster.pos - s.f().pos).set_y(0.0).normalize();
                let aim = s.monster.pos.set_y(0.0);
                steer(&mut s, wish, aim);
                s.step();
                s.events.clear();
                k += 1;
            }
            for _ in 0..i * 4 {
                let aim = s.monster.pos.set_y(0.0);
                steer(&mut s, V3::ZERO, aim);
                s.step();
                s.events.clear();
            }
            let a = s.f().pos;
            s.log.harm = 0.0;
            s.use_skill("thrust");
            let mut t = 0;
            for k in 0..150 {
                let aim = s.monster.pos.set_y(0.0);
                let body = s.monster.body;
                s.steer(V3::ZERO, aim, false, false, Some(body), None);
                s.step();
                for e in &s.events {
                    if e.kind == "meet" {
                        hits += 1;
                    }
                    if e.kind == "fall" {
                        fell += 1;
                    }
                }
                s.events.clear();
                if ["draw", "thrust"].contains(&s.f().mode) {
                    t = k;
                }
            }
            moved += s.f().pos.distance_to(a);
            harm += s.log.harm;
            dur += t as f64 / 120.0;
            for c in &s.log.contest {
                how.add(c, 1.0);
            }
        }
        println!(
            "{:<16} hit {hits}/{n} fell {fell} | moved {:.1} m in {:.2} s | harm {:.1} {}",
            format!("{foe} from {start} m"),
            moved / n as f64,
            dur / n as f64,
            harm / n as f64,
            how.json(),
        );
    }
    {
        let mut s = sim(|c| {
            c.arm = Some("gun".into());
            c.foe = "none".into();
        });
        s.use_skill("thrust");
        s.use_skill("slam");
        s.use_skill("block");
        s.step();
        let q = s.f().queued.is_some();
        s.steer(V3::ZERO, V3::ZERO, true, false, None, None);
        println!("gun takes Q: {q} | gun blocks: {}", s.f().block);
    }
    {
        let mut s = sim(|c| {
            c.arm = Some("sword".into());
            c.foe = "none".into();
        });
        s.use_skill("slam");
        println!("sword takes leap slam: {}", s.f().queued.is_some());
    }
    Ok(())
}
