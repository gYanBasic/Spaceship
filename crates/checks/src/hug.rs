//! tools/checks/hug.mjs: stand pressed against the monster and hold left click: does each attack stay one clean sweep?
//! Then one dodge. Prints only, as the JS did (no thresholds); HANDOFF's last result: 1.2 swings per second, full
//! sweeps, no disarms.
use sim::core::Owner;
use sim::math::{V3, Z, clamp, wrap, yaw_dir, yaw_of};
use sim::{Cfg, Sim};

/// STAND-IN until fighter.rs lands `room_ahead` (fighter.js roomAhead); then call `s.room_ahead()` instead. Clear
/// distance from the fighter's middle to the nearest piece of monster in front or beside. Ported here as the JS has it,
/// with robots left out (this check has none).
fn room_ahead(s: &Sim) -> f64 {
    let f = s.f();
    let u = yaw_dir(f.aim_yaw);
    let mut best: f64 = 9.0;
    for (_, p) in s.parts.iter() {
        if p.z.is_some() || p.owner != Owner::M || (p.limb.is_some() && !p.attached) {
            continue;
        }
        if p.p.distance_to(f.pos) > p.rad + 4.0 {
            continue;
        }
        let inv = p.q.invert();
        for h in [0.7, 1.4] {
            let at = f.pos.set_y(f.air + h);
            let l = (at - p.p).apply_quaternion(inv);
            let (half, mid) = (p.b.half, p.b.mid);
            let near = V3::new(
                clamp(l.x, mid[0] - half[0], mid[0] + half[0]),
                clamp(l.y, mid[1] - half[1], mid[1] + half[1]),
                clamp(l.z, mid[2] - half[2], mid[2] + half[2]),
            );
            let d = p.world(near) - at;
            let high = d.y.abs();
            let dist = d.set_y(0.0).length();
            if high < 0.5 && (dist < 0.2 || d.dot(u) > dist * -0.05) {
                best = best.min(dist);
            }
        }
    }
    best
}

pub fn run() -> Result<(), String> {
    for (name, push) in [("standing close", false), ("walking into it", true)] {
        let mut swings = 0;
        let mut arcs: Vec<f64> = Vec::new();
        let mut flips = 0;
        let mut secs = 0.0;
        let mut dis = 0;
        let mut gaps: Vec<(f64, f64)> = Vec::new();
        for i in 0..12 {
            let mut s = Sim::new(Cfg {
                foe: "none".into(),
                ..Cfg::default()
            });
            let mut k = 0;
            while k < 600 && s.f().pos.distance_to(s.monster.pos.set_y(0.0)) > 1.35 {
                let m = s.monster.pos.set_y(0.0);
                let wish = (s.monster.pos - s.f().pos).set_y(0.0).normalize();
                s.steer(wish, m, false, false, None, None);
                s.step();
                k += 1;
            }
            for _ in 0..i * 5 {
                s.step();
            }
            let d0 = room_ahead(&s);
            let mut first = false;
            let mut mode = "";
            let mut prev: Option<f64> = None;
            let mut lw: f64 = 0.0;
            let mut arc = 0.0;
            s.events.clear();
            for _ in 0..600 {
                let to = (s.monster.pos - s.f().pos).set_y(0.0);
                let aim = s.monster.pos.set_y(0.0);
                s.steer(
                    if push { to.normalize() } else { V3::ZERO },
                    aim,
                    false,
                    false,
                    None,
                    None,
                );
                if s.f().queued.is_none() && ["guard", "recover"].contains(&s.f().mode) {
                    s.use_skill("attack");
                }
                s.step();
                let w_idx = s.who;
                let y = yaw_of(Z.apply_quaternion(s.crew[w_idx].s.q));
                let w = match prev {
                    None => 0.0,
                    Some(p) => wrap(y - p) * 120.0,
                };
                prev = Some(y);
                // (JS Math.sign: 0 for 0)
                let sg = |x: f64| {
                    if x > 0.0 {
                        1
                    } else if x < 0.0 {
                        -1
                    } else {
                        0
                    }
                };
                if sg(w) != sg(lw) && (w - lw).abs() > 1.5 {
                    flips += 1;
                }
                lw = w;
                if s.f().mode == "swing" {
                    arc += w / 120.0;
                }
                if mode == "swing" && s.f().mode != "swing" {
                    arcs.push(f64::abs(arc) * 57.3);
                    if !first {
                        first = true;
                        gaps.push((d0, room_ahead(&s)));
                    }
                    swings += 1;
                    arc = 0.0;
                }
                mode = s.f().mode;
                for e in &s.events {
                    if e.kind == "disarm" {
                        dis += 1;
                    }
                }
                s.events.clear();
            }
            secs += 5.0;
        }
        arcs.sort_by(f64::total_cmp);
        let at = |i: usize| arcs.get(i).map_or("undefined".to_string(), |a| format!("{a:.0}"));
        println!(
            "{:<16} swings per second {:.2} | sweep: typical {} deg, worst tenth {} | blade reversals per swing {} | disarms {} | room before and after the first swing {}",
            name,
            swings as f64 / secs,
            at(arcs.len() >> 1),
            at(arcs.len() / 10),
            if swings == 0 {
                "NaN".to_string()
            } else {
                format!("{:.1}", flips as f64 / swings as f64)
            },
            dis,
            gaps.iter()
                .take(4)
                .map(|g| format!("{:.1}>{:.1}", g.0, g.1))
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    {
        let mut s = Sim::new(Cfg {
            foe: "none".into(),
            ..Cfg::default()
        });
        s.f_mut().wish = V3::new(1.0, 0.0, 0.0);
        let a = s.f().pos;
        s.steer(V3::new(1.0, 0.0, 0.0), V3::ZERO, false, false, None, None);
        s.use_skill("dodge");
        let mut t = 0;
        let mut top: f64 = 0.0;
        loop {
            s.steer(
                V3::new(if t > 0 { 0.0 } else { 1.0 }, 0.0, 0.0),
                V3::ZERO,
                false,
                false,
                None,
                None,
            );
            s.step();
            t += 1;
            let v = s.world.bodies[s.f().root].linvel();
            top = top.max((v.x as f64).hypot(v.z as f64));
            // (a cap the JS does not have: a dodge that never ends must not hang the check)
            if s.f().mode != "dodge" || t >= 1200 {
                break;
            }
        }
        println!(
            "dodge {:.1} m in {:.2} s, top speed {:.1}",
            s.f().pos.distance_to(a),
            t as f64 / 120.0,
            top
        );
    }
    Ok(())
}
