//! Do the arms move like arms? The fastest any piece turns or any elbow and hand travels, in one stroke of each kind
//! (tools/checks/hands.mjs). Prints only.
use sim::math::{V3, wrap};

use crate::fkit::{Tally, sim};

const ARMP: [&str; 5] = ["uarmL", "uarmR", "farmL", "farmR", "torso"];

pub fn run() -> Result<(), String> {
    for arm in ["sword", "mallet"] {
        for (name, stroke, skill, hold) in [
            ("sideways", "across", "attack", false),
            ("downward", "down", "attack", false),
            ("loaded down", "down", "bash", true),
            ("leap", "auto", "slam", false),
            ("thrust", "auto", "thrust", false),
        ] {
            if (arm == "sword") == (name == "loaded down" || name == "leap") || (arm == "mallet" && name == "thrust") {
                continue;
            }
            let mut top = Tally::default();
            let mut when: Vec<(String, String)> = Vec::new();
            let (mut spin, mut swing) = (0.0f64, 0.0f64);
            for i in 0..6 {
                let mut s = sim(|c| {
                    c.foe = "none".into();
                    c.arm = Some(arm.into());
                    c.stroke = stroke.into();
                });
                for _ in 0..60 + i * 13 {
                    s.steer(V3::ZERO, V3::ZERO, false, false, None, None);
                    s.step();
                    s.events.clear();
                }
                s.use_skill(skill);
                let mut phi = s.f().phi;
                let mut turned = 0.0;
                let mut last: Option<[V3; 2]> = None;
                for k in 0..200 {
                    s.steer(V3::ZERO, V3::ZERO, false, hold && k < 130, None, None);
                    s.step();
                    s.events.clear();
                    let f = s.f();
                    if !f.up || f.rise < 1.0 {
                        break;
                    }
                    turned += wrap(f.phi - phi).abs();
                    phi = f.phi;
                    for n in ARMP {
                        let p = &s.parts[f.parts.get(n).expect("part")];
                        let a = 2.0 * p.q.dot(p.pq).abs().min(1.0).acos() * 57.3;
                        if a > top.get(n) {
                            top.max(n, a);
                            let at = format!("{} {:.2}", f.mode, f.t);
                            match when.iter_mut().find(|(k, _)| k == n) {
                                Some(e) => e.1 = at,
                                None => when.push((n.to_string(), at)),
                            }
                        }
                    }
                    let e = s.parts[f.parts.get("farmL").expect("part")].p - f.pos;
                    let r = s.parts[f.parts.get("farmR").expect("part")].p - f.pos;
                    if let Some([l0, l1]) = last {
                        swing = swing.max(e.distance_to(l0)).max(r.distance_to(l1));
                    }
                    last = Some([e, r]);
                }
                spin = spin.max(turned);
            }
            let each: Vec<String> = ARMP
                .iter()
                .map(|&n| {
                    let w = when.iter().find(|(k, _)| k == n).map_or("undefined", |e| e.1.as_str());
                    format!("{n} {:.0} ({w})", top.get(n))
                })
                .collect();
            println!(
                "{:<20} aim turned {:>5} deg | fastest elbow {:>3} m/s | degrees in one step: {}",
                format!("{arm} {name}"),
                format!("{:.0}", spin * 57.3),
                format!("{:.0}", swing * 120.0),
                each.join(", "),
            );
        }
    }
    Ok(())
}
