//! Sticky mines: do they stick, does the blast throw things straight away from it, chains, E, the fighter's own safety,
//! and how fast they kill (tools/checks/mines.mjs). Prints the same lines as the JS.
//!
//! The JS has no pass mark; this fails when the chain does not set off the 2 it wants, or when a part of the check
//! could not run because what it needs is missing (no robot, no limb of that kind).
//!
//! The JS drew fresh dice in every run (Math.random); here each run gets its own seed (12345 + i).
use std::f64::consts::PI;
use std::time::Instant;

use crate::arms::{bump, json};
use sim::core::{MobId, PartId};
use sim::math::{UP, V3, yaw_dir};
use sim::mines::Mine;
use sim::{Cfg, Sim};

/// A mine already on the ground at `at`, going off after `fuse`. Thrown by no one (JS `by` undefined).
fn plant(s: &mut Sim, at: V3, fuse: f64) {
    let mut m = Mine::new(0, usize::MAX, at, V3::ZERO);
    m.fuse = fuse;
    m.n = Some(UP);
    m.ground = true;
    s.mines.push(m);
}
fn idle(s: &mut Sim, n: usize, aim: V3) {
    for _ in 0..n {
        s.steer(V3::ZERO, aim, false, false, None, None);
        s.step();
    }
}
fn mid(s: &Sim, p: PartId) -> V3 {
    s.parts[p].mid()
}
fn deg(r: f64) -> String {
    format!("{:.0}", r * 180.0 / PI)
}
/// A robot stood at (x, zz), still.
fn put(s: &mut Sim, z: MobId, x: f64, zz: f64) {
    let root = s.mobs.get(z).root;
    s.world.bodies[root].set_translation(V3::new(x, 0.88, zz).r(), true);
    s.world.bodies[root].set_linvel(V3::ZERO.r(), true);
    let m = s.mobs.get_mut(z);
    m.pos = V3::new(x, 0.0, zz);
    let (pos, yaw, width) = (m.pos, m.yaw, m.gait.legs.width);
    m.gait.place(pos, yaw, width, 0.0);
}
fn cfg(foe: &str, arm: Option<&str>, mobs: usize, life: f64, seed: u32) -> Cfg {
    Cfg {
        foe: foe.into(),
        arm: arm.map(Into::into),
        mobs,
        life,
        seed,
        ..Cfg::default()
    }
}
fn count(s: &mut Sim, kind: &str) -> u32 {
    let n = s.events.iter().filter(|e| e.kind == kind).count() as u32;
    s.events.clear();
    n
}

pub fn run() -> Result<(), String> {
    let mut why: Vec<String> = Vec::new();
    let one = |s: &Sim| s.mobs.live.first().copied();

    // 1. one robot, a mine on the ground beside it at 8 angles and 3 distances: which way does it go, and how fast?
    for d in [0.5, 1.2, 2.2, 3.0] {
        let (mut err, mut sp, mut down, mut dead, mut n) = (0.0, 0.0, 0, 0, 0);
        let mut missing = false;
        for i in 0..8 {
            let mut s = Sim::new(cfg("none", None, 1, 99999.0, 12345 + i));
            let Some(z) = one(&s) else {
                missing = true;
                break;
            };
            let c = V3::new(-6.0, 0.0, -4.0);
            put(&mut s, z, c.x, c.z);
            idle(&mut s, 30, V3::ZERO);
            let u = yaw_dir((i as f64 / 8.0) * PI * 2.0);
            plant(&mut s, c.add_scaled(u, -d).set_y(0.06), 0.01);
            let mut v = V3::ZERO;
            for k in 0..40 {
                s.steer(V3::ZERO, V3::ZERO, false, false, None, None);
                s.step();
                let zz = s.mobs.get(z);
                let pp = zz.parts.get("pelvis").or(zz.parts.get("torso"));
                if k == 20
                    && let Some(pp) = pp
                {
                    let rb = s.parts[pp].rb.unwrap_or(zz.root);
                    v = V3::from(s.world.bodies[rb].linvel());
                }
            }
            let flat = v.set_y(0.0);
            if flat.length() > 0.3 {
                err += flat.normalize().angle_to(u);
                n += 1;
            }
            sp += v.length();
            let zz = s.mobs.get(z);
            down += (zz.rag || !zz.alive) as u32;
            dead += (!zz.alive) as u32;
        }
        let name = format!("robot, mine {d} m away");
        if missing {
            println!("{name:<26} no robot to throw (mobs.rs)");
            why.push(name);
            continue;
        }
        println!(
            "{name:<26} thrown {n}/8 | off the line {} | speed {:.1} m/s | knocked over {down} | destroyed {dead}",
            if n > 0 {
                deg(err / n as f64) + " deg"
            } else {
                "-".into()
            },
            sp / 8.0,
        );
    }

    // 2. the giant, a mine on the ground 2 m from it, in front, at the side and behind: which way it is pushed, and
    // does it go down?
    for (name, a) in [("front", 0.0), ("side", PI / 2.0), ("back", PI)] {
        let (mut err, mut moved, mut top, mut harm, mut daze) = (0.0, 0.0, 0, 0.0, 0.0);
        let n = 4;
        for i in 0..n {
            let mut s = Sim::new(cfg("none", None, 0, 99999.0, 12345 + i));
            idle(&mut s, 60, V3::ZERO);
            let u = yaw_dir(s.monster.yaw + a);
            let at = s.monster.pos.set_y(0.0).add_scaled(u, 2.4).set_y(0.06);
            let p0 = s.monster.pos;
            plant(&mut s, at, 0.01);
            s.log.harm = 0.0;
            let mut dz: f64 = 0.0;
            for _ in 0..90 {
                s.steer(V3::ZERO, V3::ZERO, false, false, None, None);
                s.step();
                dz = dz.max(s.monster.daze);
                top += count(&mut s, "topple");
            }
            let dm = (s.monster.pos - p0).set_y(0.0);
            moved += dm.length();
            err += if dm.length() > 0.05 {
                dm.normalize().angle_to(-u)
            } else {
                PI
            };
            harm += s.log.harm;
            daze += dz;
        }
        let nf = n as f64;
        println!(
            "{:<26} pushed {:.2} m | off the line {} deg | most daze {:.2} | went down {top}/{n} | harm {:.1}",
            format!("giant, mine at its {name}"),
            moved / nf,
            deg(err / nf),
            daze / nf,
            harm / nf,
        );
    }

    // 2b. a mine stuck right on a limb: the limb is kicked, the body only as much as the blast came near it
    for kind in ["tail", "leg", "arm"] {
        let (mut moved, mut top, mut harm, mut kick) = (0.0, 0, 0.0, 0.0);
        let n = 4;
        let mut missing = false;
        for i in 0..n {
            let mut s = Sim::new(cfg("none", None, 0, 99999.0, 12345 + i));
            idle(&mut s, 60, V3::ZERO);
            let Some(p) = s
                .monster
                .limbs
                .iter()
                .find(|l| l.kind == kind)
                .and_then(|l| l.segs.last().copied())
            else {
                missing = true;
                break;
            };
            let at = mid(&s, p);
            let mut m = Mine::new(0, usize::MAX, at, V3::ZERO);
            m.fuse = 0.01;
            m.n = Some(UP);
            m.part = Some(p);
            m.l = Some((at - s.parts[p].p).apply_quaternion(s.parts[p].q.invert()));
            m.ln = Some(UP);
            s.mines.push(m);
            let p0 = s.monster.pos;
            s.log.harm = 0.0;
            let mut v = 0.0;
            for k in 0..90 {
                s.steer(V3::ZERO, V3::ZERO, false, false, None, None);
                s.step();
                if k == 3
                    && let Some(rb) = s.parts[p].rb
                {
                    v = V3::from(s.world.bodies[rb].linvel()).length();
                }
                top += count(&mut s, "topple");
            }
            moved += s.monster.pos.distance_to(p0);
            harm += s.log.harm;
            kick += v;
        }
        let name = format!("giant, mine on its {kind} tip");
        if missing {
            println!("{name:<30} no {kind} on the giant (monster.rs)");
            why.push(name);
            continue;
        }
        let nf = n as f64;
        println!(
            "{name:<30} body pushed {:.2} m | limb kicked to {:.1} m/s | went down {top}/{n} | harm {:.1}",
            moved / nf,
            kick / nf,
            harm / nf,
        );
    }

    // 3. the fighter's own mine at its feet
    for d in [0.4, 1.0, 1.8, 2.8] {
        let (mut fell, mut moved) = (0, 0.0);
        let n = 4;
        for i in 0..n {
            let mut s = Sim::new(cfg("none", Some("mines"), 0, 99999.0, 12345 + i));
            idle(&mut s, 30, V3::ZERO);
            let p0 = s.f().pos;
            plant(&mut s, p0.add_scaled(yaw_dir(i as f64 * 1.6), d).set_y(0.06), 0.01);
            for _ in 0..60 {
                s.steer(V3::ZERO, V3::ZERO, false, false, None, None);
                s.step();
                fell += count(&mut s, "fall");
            }
            moved += s.f().pos.distance_to(p0);
        }
        println!(
            "{:<30} thrown off its feet {fell}/{n} | moved {:.2} m",
            format!("fighter, own mine {d} m away"),
            moved / n as f64,
        );
    }

    // 4. chains and E
    {
        let mut s = Sim::new(cfg("none", Some("mines"), 0, 1.0, 12345));
        idle(&mut s, 10, V3::ZERO);
        plant(&mut s, V3::new(-8.0, 0.06, 4.0), 0.01);
        plant(&mut s, V3::new(-8.0, 0.06, 5.8), 9.0);
        plant(&mut s, V3::new(-8.0, 0.06, 12.0), 9.0);
        let mut n = 0;
        for _ in 0..60 {
            s.step();
            n += count(&mut s, "blast");
        }
        println!(
            "chain: 3 mines, 1.8 m and 8 m apart: went off {n} (want 2) | left {}",
            s.mines.list.len()
        );
        if n != 2 {
            why.push(format!("chain went off {n}, wants 2"));
        }
    }
    {
        let mut s = Sim::new(cfg("none", Some("mines"), 0, 1.0, 12345));
        idle(&mut s, 10, V3::ZERO);
        let mut stuck = 0;
        for i in 0..3 {
            let aim = V3::new(-3.0 + i as f64 * 3.0, 0.0, 2.0);
            s.steer(V3::ZERO, aim, false, false, None, None);
            s.use_skill("attack");
            for _ in 0..60 {
                s.steer(V3::ZERO, aim, false, false, None, None);
                s.step();
                stuck += count(&mut s, "stick");
            }
        }
        let before = s.mines.list.len();
        s.use_skill("bash");
        let mut n = 0;
        for _ in 0..40 {
            s.step();
            n += count(&mut s, "blast");
        }
        println!("E: 3 lobbed, stuck {stuck} | waiting {before} | E set off {n} within 0.33 s");
    }

    // 5. lobbing at real targets: the giant's body, a leg, and a robot
    for what in ["body", "leg", "robot"] {
        let mut stuck = 0;
        let mut on: Vec<(String, u32)> = Vec::new();
        let n = 6;
        let mut missing = None;
        for i in 0..n {
            let mut s = Sim::new(cfg(
                "none",
                Some("mines"),
                if what == "robot" { 1 } else { 0 },
                99999.0,
                12345 + i,
            ));
            let tgt = |s: &Sim| -> Option<V3> {
                match what {
                    "robot" => {
                        let z = s.mobs.live.first()?;
                        Some(mid(s, s.mobs.get(*z).parts.get("torso")?))
                    }
                    "leg" => {
                        let l = s.monster.limbs.iter().find(|l| l.kind == "leg")?;
                        Some(mid(s, *l.segs.get(1)?))
                    }
                    _ => Some(mid(s, s.monster.body)),
                }
            };
            if what == "robot"
                && let Some(z) = one(&s)
            {
                let fp = s.f().pos;
                put(&mut s, z, fp.x + 2.0 + i as f64, fp.z - 4.0);
            }
            idle(&mut s, 40, V3::ZERO);
            let Some(t) = tgt(&s) else {
                missing = Some(if what == "robot" {
                    "no robot (mobs.rs)"
                } else {
                    "no leg (monster.rs)"
                });
                break;
            };
            s.steer(V3::ZERO, t.set_y(0.0), false, false, None, Some(t));
            s.use_skill("attack");
            for _ in 0..120 {
                let t = tgt(&s).unwrap_or(t);
                s.steer(V3::ZERO, t.set_y(0.0), false, false, None, Some(t));
                s.step();
                for e in &s.events {
                    if e.kind == "stick" {
                        stuck += 1;
                        bump(&mut on, e.text("what").unwrap_or("undefined"));
                    }
                }
                s.events.clear();
            }
        }
        let name = format!("lob at the {what}");
        if let Some(m) = missing {
            println!("{name:<18} {m}");
            why.push(name);
            continue;
        }
        println!("{name:<18} stuck {stuck}/{n} {}", json(&on));
    }

    // 6. killing the giant from about 7 m, lobbing at its body as fast as the launcher allows
    for foe in ["none", "any"] {
        let n = 3;
        let (mut secs, mut falls, mut top, mut kills, mut ms, mut steps, mut worst) = (0.0, 0, 0, 0, 0.0, 0u64, 0.0f64);
        let mut ends: Vec<(String, u32)> = Vec::new();
        for i in 0..n {
            let mut s = Sim::new(cfg(foe, Some("mines"), 0, 1.0, 12345 + i));
            let mut k = 0;
            while k < 120 * 120 && s.monster.alive {
                let fpos = s.f().pos;
                let to = (s.monster.pos - fpos).set_y(0.0);
                let d = to.length();
                let c = mid(&s, s.monster.body);
                let body = s.monster.body;
                s.steer(
                    if (d - 7.0).abs() < 1.0 {
                        V3::ZERO
                    } else {
                        to.normalize().scale((d - 7.0).signum())
                    },
                    c.set_y(0.0),
                    false,
                    false,
                    Some(body),
                    Some(c),
                );
                if s.f().mode == "guard" && s.f().queued.is_none() {
                    s.use_skill("attack");
                }
                let a = Instant::now();
                s.step();
                let t = a.elapsed().as_secs_f64() * 1000.0;
                ms += t;
                steps += 1;
                worst = worst.max(t);
                for e in &s.events {
                    match e.kind {
                        "fall" => falls += 1,
                        "topple" => top += 1,
                        _ => {}
                    }
                }
                s.events.clear();
                k += 1;
            }
            if !s.monster.alive {
                kills += 1;
                secs += k as f64 / 120.0;
                bump(&mut ends, s.log.finish.as_deref().unwrap_or("undefined"));
            }
        }
        let nf = n as f64;
        println!(
            "{:<14} killed {kills}/{n} in {} s {} | it went down {:.1} | fighter fell {:.1} | {:.2} ms/step, worst {:.0}",
            format!("giant ({foe})"),
            if kills > 0 {
                format!("{:.0}", secs / kills as f64)
            } else {
                "-".into()
            },
            json(&ends),
            top as f64 / nf,
            falls as f64 / nf,
            ms / steps as f64,
            worst,
        );
    }

    // 7. six robots for 45 s, lobbing at the nearest from about 5 m
    {
        let n = 2;
        let secs = 45;
        let (mut kills, mut falls, mut down) = (0, 0, 0);
        let mut ends: Vec<(String, u32)> = Vec::new();
        for i in 0..n {
            let mut s = Sim::new(cfg("none", Some("mines"), 6, 99999.0, 12345 + i));
            for _ in 0..120 * secs {
                let fpos = s.f().pos;
                let near = s
                    .mobs
                    .alive()
                    .min_by(|a, b| a.pos.distance_to(fpos).total_cmp(&b.pos.distance_to(fpos)))
                    .map(|z| (z.pos, z.parts.get("torso")));
                if let Some((zpos, torso)) = near {
                    let to = (zpos - fpos).set_y(0.0);
                    let d = to.length();
                    let c = torso.map_or(zpos.set_y(0.9), |t| mid(&s, t));
                    s.steer(
                        if (d - 5.0).abs() < 0.6 {
                            V3::ZERO
                        } else {
                            to.normalize().scale((d - 5.0).signum())
                        },
                        c.set_y(0.0),
                        false,
                        false,
                        torso,
                        Some(c),
                    );
                    if (d - 5.0).abs() < 1.5 && s.f().mode == "guard" && s.f().queued.is_none() {
                        s.use_skill("attack");
                    }
                } else {
                    s.steer(V3::ZERO, V3::ZERO, false, false, None, None);
                }
                s.step();
                for e in &s.events {
                    match e.kind {
                        "fall" => falls += 1,
                        "zfall" => down += 1,
                        _ => {}
                    }
                }
                s.events.clear();
            }
            kills += s.log.robots;
            for (k, v) in &s.log.robot_ends {
                match ends.iter_mut().find(|(n, _)| n == k) {
                    Some(e) => e.1 += v,
                    None => ends.push((k.clone(), *v)),
                }
            }
        }
        let nf = n as f64;
        println!(
            "{:<14} ended per min {:.1} {} | knocked over {:.0} | fighter fell {:.1}",
            "six robots",
            kills as f64 / nf / secs as f64 * 60.0,
            json(&ends),
            down as f64 / nf,
            falls as f64 / nf,
        );
    }

    if why.is_empty() {
        Ok(())
    } else {
        Err(format!("could not run or wrong: {}", why.join("; ")))
    }
}
