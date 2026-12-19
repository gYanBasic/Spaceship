//! Lightning charges (they replace the sticky mines): does the lightning find a group of robots, does it seize them
//! without taking limbs, does wear build up to a permanent loss, does a vented room stop it, do thrown charges stick
//! and go off on E, does the rack run dry and print again, and how fast they kill.
//!
//! Fails when: a strike takes a limb; a group in reach is not struck; a vented room still has lightning; repeated
//! strikes never burn a robot out; the rack never runs dry or never prints again; E does not set off what was thrown.
use crate::arms::{bump, json};
use sim::charges::{CHARGE, Charge};
use sim::core::{DT, MobId, PartId};
use sim::math::{UP, V3};
use sim::{Cfg, Sim};

fn cfg(foe: &str, mobs: usize, life: f64, seed: u32) -> Cfg {
    Cfg {
        foe: foe.into(),
        arm: Some("mines".into()),
        mobs,
        life,
        seed,
        ..Cfg::default()
    }
}
/// A charge already on the floor at `at`, going off after `fuse`, thrown by fighter 0.
fn plant(s: &mut Sim, at: V3, fuse: f64) {
    let mut c = Charge::new(0, 0, at, V3::ZERO);
    c.fuse = fuse;
    c.n = Some(UP);
    c.ground = true;
    s.charges.list.push(c);
}
fn idle(s: &mut Sim, n: usize) {
    for _ in 0..n {
        s.steer(V3::ZERO, V3::ZERO, false, false, None, None);
        s.step();
    }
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
fn limbs(s: &Sim) -> usize {
    s.mobs.live.iter().map(|&z| s.mobs.get(z).parts.ids().len()).sum()
}
fn mid(s: &Sim, p: PartId) -> V3 {
    s.parts[p].mid()
}

pub fn run() -> Result<(), String> {
    let mut why: Vec<String> = Vec::new();

    // 1. a charge in the middle of a group of five robots, 1.5 to 4 m away, far from the giant
    {
        let (mut struck, mut jolted, mut died, mut lost, mut zaps) = (0, 0, 0, 0, 0);
        let n = 4;
        for i in 0..n {
            let mut s = Sim::new(cfg("none", 5, 99999.0, 12345 + i));
            idle(&mut s, 30);
            let at = V3::new(-10.0, 0.06, 8.0);
            let ids = s.mobs.live.clone();
            for (k, &z) in ids.iter().enumerate() {
                let a = k as f64 * 1.3 + i as f64;
                let r = 1.5 + k as f64 * 0.6;
                put(&mut s, z, at.x + a.cos() * r, at.z + a.sin() * r);
            }
            idle(&mut s, 5);
            let before = limbs(&s);
            plant(&mut s, at, 0.01);
            for _ in 0..4 {
                s.step();
                for e in &s.events {
                    if e.kind == "zap" && e.text("what") == Some("robot") {
                        zaps += 1;
                    }
                }
                s.events.clear();
            }
            for &z in &ids {
                let m = s.mobs.get(z);
                if m.wear > 0.0 {
                    struck += 1;
                }
                if m.mode == "jolt" {
                    jolted += 1;
                }
                if !m.alive {
                    died += 1;
                }
            }
            lost += before.saturating_sub(limbs(&s));
        }
        println!(
            "group of 5 round a charge: struck {struck}/{} | seized {jolted} | died {died} | strikes on robots {zaps} | limbs lost {lost}",
            5 * n
        );
        if lost > 0 {
            why.push(format!("lightning took {lost} limbs"));
        }
        if struck < 4 * n {
            why.push(format!("only {struck} of {} robots in reach were struck", 5 * n));
        }
    }

    // 2. one robot struck again and again: how long each strike seizes it, and when it burns out
    {
        let mut s = Sim::new(cfg("none", 1, 99999.0, 12345));
        s.monster.alive = false;
        idle(&mut s, 30);
        let z = s.mobs.live[0];
        put(&mut s, z, -10.0, 8.0);
        idle(&mut s, 5);
        let mut jams = Vec::new();
        let mut burnt_at = None;
        let mut pace = s.mobs.get(z).pace;
        for k in 1..=8 {
            let zp = s.mobs.get(z).pos;
            plant(&mut s, zp + V3::new(1.2, 0.06, 0.0), 0.01);
            idle(&mut s, 3);
            let m = s.mobs.get(z);
            if !m.alive {
                println!("  robot died after {k} strikes");
                break;
            }
            jams.push(format!("{:.1}", m.jam));
            if m.pace < pace - 1e-9 && burnt_at.is_none() {
                burnt_at = Some(k);
                pace = m.pace;
            }
            // let it come out of it before the next
            let mut t = 0;
            while s.mobs.get(z).mode == "jolt" && t < 120 * 6 {
                idle(&mut s, 1);
                t += 1;
            }
            s.mobs.get_mut(z).hp = 9.0;
        }
        println!(
            "one robot, strike after strike: seized {} s | actuators burnt at strike {}",
            jams.join(", "),
            burnt_at.map_or("never".into(), |k| k.to_string())
        );
        if burnt_at.is_none() {
            why.push("repeated strikes never burnt a robot out".into());
        }
    }

    // 3. vented: the same group, no air
    {
        let mut s = Sim::new(cfg("none", 3, 99999.0, 12345));
        idle(&mut s, 30);
        let at = V3::new(-10.0, 0.06, 8.0);
        s.vent(at);
        let ids = s.mobs.live.clone();
        for (k, &z) in ids.iter().enumerate() {
            put(&mut s, z, at.x + 1.5 + k as f64, at.z);
        }
        idle(&mut s, 5);
        plant(&mut s, at, 0.01);
        let (mut zaps, mut fizzles) = (0, 0);
        for _ in 0..4 {
            s.step();
            zaps += s.events.iter().filter(|e| e.kind == "zap").count();
            fizzles += s.events.iter().filter(|e| e.kind == "fizzle").count();
            s.events.clear();
        }
        let struck = ids.iter().filter(|&&z| s.mobs.get(z).wear > 0.0).count();
        println!("vented: fizzled {fizzles} | strikes {zaps} | robots struck {struck}");
        if zaps > 0 || struck > 0 {
            why.push("lightning in a vented room".into());
        }
    }

    // 4. the rack: throw until it is dry, then wait for it to print
    {
        let mut s = Sim::new(cfg("none", 0, 99999.0, 12345));
        idle(&mut s, 10);
        let (mut thrown, mut dry) = (0, 0);
        for k in 0..120 * 3 {
            let aim = V3::new(-4.0, 0.0, 3.0);
            s.steer(V3::ZERO, aim, false, false, None, Some(aim));
            if k % 30 == 0 {
                s.use_skill("attack");
            }
            s.step();
            thrown += s.events.iter().filter(|e| e.kind == "lob").count();
            dry += s.events.iter().filter(|e| e.kind == "dry").count();
            s.events.clear();
        }
        let low = s.charges.held(0);
        let mut t = 0;
        while s.charges.held(0) < 1.0 && t < 120 * 10 {
            idle(&mut s, 1);
            t += 1;
        }
        println!(
            "rack of {}: thrown {thrown} in 3 s, clicked dry {dry} | left {low:.2} | next ready after {:.1} s (prints one every {} s)",
            CHARGE::RACK,
            t as f64 * DT,
            CHARGE::PRINT
        );
        if dry == 0 || s.charges.held(0) < 1.0 {
            why.push("the rack never ran dry, or never printed again".into());
        }
    }

    // 5. E: three thrown, set off together
    {
        let mut s = Sim::new(cfg("none", 0, 99999.0, 12345));
        idle(&mut s, 10);
        let (mut stuck, mut thrown, mut k) = (0, 0, 0);
        while thrown < 3 && k < 120 * 3 {
            let aim = V3::new(-3.0 + thrown as f64 * 3.0, 0.0, 2.0);
            s.steer(V3::ZERO, aim, false, false, None, Some(aim));
            if s.f().mode == "guard" && s.f().queued.is_none() {
                s.use_skill("attack");
            }
            s.step();
            thrown += s.events.iter().filter(|e| e.kind == "lob").count();
            stuck += s.events.iter().filter(|e| e.kind == "stick").count();
            s.events.clear();
            k += 1;
        }
        let before = s.charges.list.len();
        s.use_skill("bash");
        let mut n = 0;
        for _ in 0..40 {
            s.step();
            n += s.events.iter().filter(|e| e.kind == "discharge").count();
            s.events.clear();
        }
        println!("E: 3 thrown, stuck {stuck} | waiting {before} | E set off {n} within 0.33 s");
        if n < before {
            why.push(format!("E set off {n} of {before}"));
        }
    }

    // 6. six robots for 45 s, throwing at the nearest from about 5 m
    {
        let n = 2;
        let secs = 45;
        let (mut kills, mut falls, mut seized, mut lost) = (0, 0, 0u64, 0);
        let mut ends: Vec<(String, u32)> = Vec::new();
        for i in 0..n {
            let mut s = Sim::new(cfg("none", 6, 99999.0, 12345 + i));
            let mut cut = 0;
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
                        if (d - 5.0).abs() < 0.6 { V3::ZERO } else { to.normalize().scale((d - 5.0).signum()) },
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
                        "zsever" => cut += 1,
                        _ => {}
                    }
                }
                s.events.clear();
                seized += s.mobs.alive().filter(|z| z.mode == "jolt").count() as u64;
            }
            lost += cut;
            kills += s.log.robots;
            for (k, v) in &s.log.robot_ends {
                for _ in 0..*v {
                    bump(&mut ends, k);
                }
            }
        }
        println!(
            "six robots, {secs} s, from 5 m: killed {:.1} a run {} | robot-seconds seized {:.0} a run | fighter fell {:.1} | limbs cut off {lost}",
            kills as f64 / n as f64,
            json(&ends),
            seized as f64 * DT / n as f64,
            falls as f64 / n as f64,
        );
        if lost > 0 {
            why.push(format!("charges cut off {lost} limbs"));
        }
    }

    // 7. the giant from about 7 m, throwing at its body as fast as the rack allows
    {
        let n = 2;
        let (mut kills, mut secs, mut harm) = (0, 0.0, 0.0);
        for i in 0..n {
            let mut s = Sim::new(cfg("none", 0, 1.0, 12345 + i));
            let mut k = 0;
            while k < 120 * 90 && s.monster.alive {
                let fpos = s.f().pos;
                let to = (s.monster.pos - fpos).set_y(0.0);
                let d = to.length();
                let body = s.monster.body;
                let c = mid(&s, body);
                s.steer(
                    if (d - 7.0).abs() < 1.0 { V3::ZERO } else { to.normalize().scale((d - 7.0).signum()) },
                    c.set_y(0.0),
                    false,
                    false,
                    Some(body),
                    Some(c),
                );
                if s.f().mode == "guard" && s.f().queued.is_none() {
                    s.use_skill("attack");
                }
                s.step();
                s.events.clear();
                k += 1;
            }
            harm += s.log.harm;
            if !s.monster.alive {
                kills += 1;
                secs += k as f64 * DT;
            }
        }
        println!(
            "giant (standing still) from 7 m: killed {kills}/{n}{} | harm dealt {:.0} a run (of 200)",
            if kills > 0 { format!(" in {:.0} s", secs / kills as f64) } else { String::new() },
            harm / n as f64
        );
    }

    if why.is_empty() { Ok(()) } else { Err(why.join("; ")) }
}
