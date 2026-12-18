//! The shield bash by how long it is held, and how far limp joints ever bend past their range
//! (tools/checks/hyper.mjs). Prints only.
use sim::math::{V3, clamp};
use sim::ragdoll::SKELETON;

use crate::fkit::{Tally, sim};

pub fn run() -> Result<(), String> {
    for hold in [0.0, 0.3, 0.6, 0.9, 1.3] {
        let mut n = Tally::default();
        for k in ["topple", "stagger", "fall"] {
            n.add(k, 0.0);
        }
        let mut mv = 0.0;
        for i in 0..20 {
            let mut s = sim(|c| c.foe = "none".into());
            for _ in 0..i * 7 {
                s.step();
            }
            s.events.clear();
            let mut used: i64 = -1;
            for k in 0..600i64 {
                let d = (s.monster.pos - s.f().pos).set_y(0.0);
                let far = d.length() > 4.6 && used < 0;
                if !far && used < 0 {
                    used = k;
                    s.use_skill("bash");
                    s.log.pushed = 0.0;
                }
                let aim = s.monster.pos.set_y(0.0);
                s.steer(
                    if far { d.normalize() } else { V3::ZERO },
                    aim,
                    false,
                    used >= 0 && ((k - used) as f64) / 120.0 < hold,
                    None,
                    None,
                );
                s.step();
                for e in &s.events {
                    if ["topple", "stagger", "fall"].contains(&e.kind) {
                        n.add(e.kind, 1.0);
                    }
                }
                s.events.clear();
            }
            mv += s.monster.pos.set_y(0.0).length();
        }
        println!("held {hold} s {} shoved {:.1} m", n.json(), mv / 20.0);
    }

    // how far do limp joints ever bend past their range?
    let mut worst = Tally::default();
    let (mut n, mut sum) = (0u64, 0.0);
    for i in 0..40 {
        let mut s = sim(|c| {
            c.foe = "any".into();
            c.footing = 0.2;
        });
        for k in 0..2400 {
            let d = (s.monster.pos - s.f().pos).set_y(0.0);
            let aim = s.monster.pos;
            s.steer(
                if d.length() > 2.5 { d.normalize() } else { V3::ZERO },
                aim,
                false,
                false,
                None,
                None,
            );
            if k % 100 == 0 {
                s.use_skill(if i % 2 == 1 { "thrust" } else { "attack" });
            }
            s.step();
            let f = s.f();
            let part = |k: &str| &s.parts[f.parts.get(k).expect("part")];
            if !f.up && f.t > 0.25 && part("torso").rb.is_some() {
                for j in SKELETON.iter() {
                    let mut q = part(&j.a).q.multiply(j.rest).invert().multiply(part(&j.b).q);
                    if q.w < 0.0 {
                        q = sim::math::Q4::new(-q.x, -q.y, -q.z, -q.w);
                    }
                    let g = 2.0 * clamp(q.w, -1.0, 1.0).acos();
                    let l = (q.x * q.x + q.y * q.y + q.z * q.z).sqrt();
                    let l = if l == 0.0 { 1.0 } else { l };
                    let r = [q.x, q.y, q.z].map(|x| (x / l) * g);
                    let o = (0..3)
                        .map(|a| 0f64.max(j.lo[a] - r[a]).max(r[a] - j.hi[a]))
                        .fold(f64::NEG_INFINITY, f64::max)
                        * 57.3;
                    let key = j.b.strip_suffix(['L', 'R']).unwrap_or(&j.b);
                    worst.max(key, o);
                    sum += o;
                    n += 1;
                }
            }
            s.events.clear();
        }
    }
    let w: Vec<String> = worst
        .0
        .iter()
        .map(|(k, v)| format!("\"{k}\":{}", crate::fkit::round(*v)))
        .collect();
    println!(
        "samples {n} average degrees past the range {:.2} worst {{{}}}",
        sum / n as f64,
        w.join(","),
    );
    Ok(())
}
