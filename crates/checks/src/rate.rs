//! Nonstop attacking, twelve one-minute fights: what comes off, how often the fighter falls and the giant topples, and
//! disarms (tools/checks/rate.mjs). Prints only. The JS picked the skill with Math.random, the same dice the sim used;
//! here that is `Sim::random`.
use sim::math::V3;

use crate::fkit::{Tally, sim};

pub fn run() -> Result<(), String> {
    let m = 12;
    let mut sev = Tally::default();
    let (mut falls, mut top, mut cut, mut dead, mut dis) = (0.0, 0.0, 0, 0, 0.0);
    for _ in 0..m {
        let mut s = sim(|c| {
            c.life = 99999.0;
            c.foe = "any".into();
        });
        for k in 0..7200 {
            let to = (s.monster.pos - s.f().pos).set_y(0.0);
            let go = to.length() > 2.6;
            let aim = s.monster.pos.set_y(0.0);
            s.steer(
                if go { to.normalize() } else { V3::ZERO },
                aim,
                false,
                false,
                None,
                None,
            );
            if k % 45 == 0 {
                let i = (s.random() * 5.0) as usize;
                s.use_skill(["attack", "attack", "attack", "thrust", "bash"][i]);
            }
            s.step();
            for e in &s.events {
                match e.kind {
                    "sever" => sev.add(e.text("what").unwrap_or(""), 1.0),
                    "fall" => falls += 1.0,
                    "disarm" => dis += 1.0,
                    _ => {}
                }
            }
            s.events.clear();
        }
        cut += s.log.cut;
        top += s.log.toppled as f64;
        dead += (!s.monster.alive) as i32;
    }
    let m = m as f64;
    println!(
        "per minute of nonstop attacking: cut off {:.2} {} cubes {} falls {} topples {} disarms {} killed {dead} of {m}",
        sev.sum() / m,
        sev.json(),
        (cut as f64 / m) as i64,
        falls / m,
        top / m,
        dis / m,
    );
    Ok(())
}
