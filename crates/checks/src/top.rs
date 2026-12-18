//! What knocks the monster down: eight 60 s fights of nonstop attacking, with the shove that came before each topple,
//! where the fighter stands relative to the giant, and the giant's moves (tools/checks/top.mjs). Prints only.
//!
//! The JS picked the skill with Math.random, the same dice the sim used; here that is `Sim::random`. The JS counted a
//! move as new when `M.act` became a different object; here a move is new when one starts from none, its kind or limb
//! changes, or it is back at its first phase ("cock").
use sim::math::V3;

use crate::fkit::{Tally, round, sim};

pub fn run() -> Result<(), String> {
    let mut w = Tally::default();
    let mut where_ = Tally::default();
    let mut acts = Tally::default();
    let (mut beh_n, mut beh_side, mut beh_back) = (0.0, 0.0, 0.0);
    let mut gaps: Vec<f64> = Vec::new();
    let (mut guards, mut falls) = (0, 0);
    let n = 8;
    for _ in 0..n {
        let mut s = sim(|c| {
            c.life = 99999.0;
            c.foe = "any".into();
        });
        let mut last: i64 = -1;
        let mut last_s: Option<(String, f64)> = None;
        let mut last_t: i64 = -9;
        for k in 0..7200i64 {
            let to = (s.monster.pos - s.f().pos).set_y(0.0);
            let go = to.length() > 2.6;
            let a = (-to.x).atan2(-to.z) - s.monster.yaw;
            let f = a.sin().atan2(a.cos()).abs();
            if s.monster.down <= 0.0 {
                beh_n += 1.0;
                if f > 2.2 {
                    beh_back += 1.0;
                } else if f > 1.0 {
                    beh_side += 1.0;
                }
            }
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
            let a0 = s.monster.act.as_ref().map(|a| (a.kind, a.limb, a.phase));
            s.step();
            if let Some(a) = &s.monster.act {
                let fresh = match a0 {
                    None => true,
                    Some((kind, limb, phase)) => {
                        kind != a.kind || limb != a.limb || (phase != "cock" && a.phase == "cock")
                    }
                };
                if fresh {
                    acts.add(a.kind, 1.0);
                }
            }
            for e in &s.events {
                match e.kind {
                    "guarded" => guards += 1,
                    "fall" => falls += 1,
                    "shove" => {
                        let at = e.text("where").unwrap_or("").to_string();
                        where_.add(&at, 1.0);
                        last_s = Some((at, e.num("J").unwrap_or(0.0)));
                        last_t = k;
                    }
                    "topple" => {
                        let mode = s.f().mode;
                        let key = match &last_s {
                            Some((at, j)) if k - last_t < 60 => format!("{mode} {at} {}k", round(j / 1000.0)),
                            _ => format!("{mode} no shove"),
                        };
                        w.add(&key, 1.0);
                        if last > 0 {
                            gaps.push((k - last) as f64 / 120.0);
                        }
                        last = k;
                    }
                    _ => {}
                }
            }
            s.events.clear();
        }
    }
    gaps.sort_by(f64::total_cmp);
    let median = gaps
        .get(gaps.len() >> 1)
        .map_or("undefined".to_string(), |g| g.to_string());
    println!(
        "falls/min {} topples/min {:.1} median gap {median} s {} shoves {} fighter is beside {}% behind {}% guards {guards} {}",
        falls as f64 / n as f64,
        w.sum() / n as f64,
        w.json(),
        where_.json(),
        (beh_side / beh_n * 100.0) as i64,
        (beh_back / beh_n * 100.0) as i64,
        acts.json(),
    );
    Ok(())
}
