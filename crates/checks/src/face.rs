//! tools/checks/face.mjs: how far is the monster pushed from each side? Then the same blow to the fighter from each side,
//! and whether a runner can get behind it. Prints only, as the JS did (no thresholds); HANDOFF's last result: slam front
//! 1.2 m, side 2.5, guarded side 1.5, back 4 to 5; behind it in 2.0 s at 3 m.
use std::collections::BTreeMap;
use std::f64::consts::PI;

use sim::math::V3;
use sim::{Cfg, Sim};

fn yd(a: f64) -> (f64, f64) {
    (a.sin(), a.cos())
}

/// JSON.stringify of a counter: {"a":1,"b":2}, in insertion order.
fn json(o: &[(&str, u32)]) -> String {
    let inner: Vec<String> = o.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
    format!("{{{}}}", inner.join(","))
}

pub fn run() -> Result<(), String> {
    // put the fighter at an angle around the monster, attack at once, see how far the monster goes
    for (skill, hold, r) in [("slam", 0.0, 5.0), ("bash", 0.0, 4.0), ("bash", 0.6, 4.0)] {
        for (name, ang, foe) in [
            ("front", 0.0, "none"),
            ("side", PI / 2.0, "none"),
            ("side guarded", PI / 2.0, "guard"),
            ("back", PI, "none"),
            ("back, beside tail", 2.6, "none"),
        ] {
            let n = 16;
            let mut o: Vec<(&str, u32)> = vec![("stagger", 0), ("topple", 0), ("fall", 0), ("guarded", 0)];
            let mut where_: BTreeMap<String, u32> = BTreeMap::new();
            let mut where_order: Vec<String> = Vec::new();
            let mut mv = 0.0;
            for i in 0..n {
                let mut s = Sim::new(Cfg {
                    foe: foe.into(),
                    arm: Some(if skill == "slam" { "mallet" } else { "sword" }.into()),
                    ..Cfg::default()
                });
                for _ in 0..i * 7 {
                    s.step();
                }
                let u = yd(s.monster.yaw + ang);
                {
                    let root = s.f().root;
                    let mp = s.monster.pos;
                    let b = &mut s.world.bodies[root];
                    let y = b.translation().y as f64;
                    b.set_translation(V3::new(mp.x + u.0 * r, y, mp.z + u.1 * r).r(), true);
                }
                {
                    let f = s.f_mut();
                    f.facing = (-u.0).atan2(-u.1);
                    f.aim_yaw = f.facing;
                }
                for _ in 0..4 {
                    let aim = s.monster.pos.set_y(0.0);
                    s.steer(V3::ZERO, aim, false, false, None, None);
                    s.step();
                }
                s.events.clear();
                s.log.shove.clear();
                let at = s.monster.pos;
                s.use_skill(skill);
                let mut far: f64 = 0.0;
                for k in 0..300 {
                    let aim = s.monster.pos.set_y(0.0);
                    s.steer(V3::ZERO, aim, false, (k as f64) / 120.0 < hold, None, None);
                    s.step();
                    let d = s.monster.pos - at;
                    far = far.max(-d.x * u.0 - d.z * u.1);
                    for e in &s.events {
                        if let Some(c) = o.iter_mut().find(|c| c.0 == e.kind) {
                            c.1 += 1;
                        }
                    }
                    s.events.clear();
                }
                mv += far;
                for x in &s.log.shove {
                    if !where_.contains_key(x) {
                        where_order.push(x.clone());
                    }
                    *where_.entry(x.clone()).or_default() += 1;
                }
            }
            let w: Vec<(&str, u32)> = where_order.iter().map(|k| (k.as_str(), where_[k])).collect();
            println!(
                "{:<12} {:<13} pushed {:.2} m {} {}",
                format!("{skill}{}", if hold > 0.0 { " loaded" } else { "" }),
                name,
                mv / n as f64,
                json(&o),
                json(&w),
            );
        }
    }
    // same blow to the fighter from each side
    for (name, ang, up) in [
        ("front", 0.0, false),
        ("side", PI / 2.0, false),
        ("back", PI, false),
        ("side, shield there", PI / 2.0, true),
    ] {
        let mut s = Sim::new(Cfg {
            foe: "none".into(),
            ..Cfg::default()
        });
        for _ in 0..60 {
            s.step();
        }
        if up {
            let f = s.f_mut();
            f.sh.up = true;
            f.sh.yaw = f.facing + ang;
        }
        let facing = s.f().facing;
        println!("fighter {name} {:.2}", s.fighter_give(facing + ang));
    }
    // can a runner get behind it?
    for rr in [3.0, 3.6, 4.5] {
        let mut s = Sim::new(Cfg {
            foe: "none".into(),
            ..Cfg::default()
        });
        let mut t = 0;
        let mut got: i64 = -1;
        let mut k = 0;
        while k < 1200 && got < 0 {
            let d = (s.f().pos - s.monster.pos).set_y(0.0);
            let r = d.length();
            let tan = V3::new(d.z, 0.0, -d.x)
                .normalize()
                .add_scaled(d.normalize(), (rr - r) * 1.2)
                .normalize();
            let near = r < rr + 0.8;
            if near && t == 0 {
                t = k;
            }
            let aim = s.monster.pos.set_y(0.0);
            s.steer(
                if near { tan } else { d.normalize() * -1.0 },
                aim,
                false,
                false,
                None,
                None,
            );
            s.step();
            let f = s.f().pos - s.monster.pos;
            let x = f.x.atan2(f.z) - s.monster.yaw;
            let rel = x.sin().atan2(x.cos());
            if t != 0 && rel.abs() > 2.5 {
                got = k as i64;
            }
            s.events.clear();
            k += 1;
        }
        println!(
            "circling at {rr} m: behind it after {}",
            if got < 0 {
                "never".to_string()
            } else {
                format!("{:.1} s", (got - t as i64) as f64 / 120.0)
            }
        );
    }
    Ok(())
}
