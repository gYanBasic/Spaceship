//! Six robots on the arena on a ring 7 m round a fighter held still (Rust only, no JS twin): woken and stepped for 20 s. Do
//! they come, and what do they do once there? Prints each robot's way in, the modes it went through and what happened,
//! and runs the whole thing twice to check the robots are deterministic.
//!
//! Fails if fewer than five robots come within reach, none swings, anything ends up not finite or under the floor, or
//! the two runs differ.
use sim::core::{MobId, Owner};
use sim::math::V3;
use sim::mobs::MobHow;
use sim::{Cfg, Sim};

struct Run {
    lines: Vec<String>,
    came: usize,
    swings: usize,
    bad: Option<String>,
    print: u64,
}

pub fn run() -> Result<(), String> {
    let a = walk();
    let b = walk();
    for l in &a.lines {
        println!("  {l}");
    }
    println!("  fingerprint {:016x}", a.print);
    if let Some(why) = &a.bad {
        return Err(why.clone());
    }
    if a.print != b.print || a.lines != b.lines {
        return Err(format!("two runs differ: {:016x} then {:016x}", a.print, b.print));
    }
    println!("  second run identical");
    if a.came < 5 {
        return Err(format!("only {} of 6 robots came within 1.6 m in 20 s", a.came));
    }
    if a.swings == 0 {
        return Err("no robot swung".into());
    }
    Ok(())
}

fn walk() -> Run {
    let mut s = Sim::new(Cfg {
        mobs: 6,
        foe: "none".into(),
        life: 99999.0,
        ..Cfg::default()
    });
    // awake and walking on a ring 7 m round the fighter, the giant out of the way (as pack does)
    let fpos = s.f().pos;
    let ids = s.mobs.live.clone();
    for (i, &id) in ids.iter().enumerate() {
        let a = (i as f64 + 0.25) * std::f64::consts::PI / 3.0;
        let at = fpos + V3::new(a.sin() * 7.0, 0.0, a.cos() * 7.0);
        let z = s.mobs.get_mut(id);
        z.mode = "walk";
        z.t = 0.0;
        z.pos = at;
        z.gait.place(at, z.yaw, 0.22, 0.0);
        let root = z.root;
        s.world.bodies[root].set_translation(at.set_y(0.88).r(), true);
    }
    giant_aside(&mut s);
    let froot = s.f().root;
    let n = ids.len();
    let start: Vec<f64> = ids.iter().map(|&id| s.mobs.get(id).pos.distance_to(fpos)).collect();
    let mut closest = start.clone();
    let mut first: Vec<Option<f64>> = vec![None; n];
    let mut modes: Vec<Vec<&'static str>> = vec![Vec::new(); n];
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    let mut events = Vec::new();
    let mut bad = None;
    for k in 0..120 * 20 {
        // still: the stub fighter does not hold its ground yet, so it is held in place here
        s.world.bodies[froot].set_translation(fpos.set_y(1.05).r(), true);
        s.world.bodies[froot].set_linvel(V3::ZERO.r(), true);
        s.steer(V3::ZERO, V3::ZERO, false, false, None, None);
        s.step();
        let f = s.f().pos;
        for (i, &id) in ids.iter().enumerate() {
            let z = s.mobs.get(id);
            if !z.alive {
                continue;
            }
            let d = z.pos.distance_to(f);
            closest[i] = closest[i].min(d);
            if d < 1.6 && first[i].is_none() {
                first[i] = Some(k as f64 / 120.0);
            }
            if modes[i].last() != Some(&z.mode) && !modes[i].contains(&z.mode) {
                modes[i].push(z.mode);
            }
        }
        for e in &s.events {
            let what = match e.kind {
                "block" if e.text("what") == Some("robot") => "blocked",
                "zswing" | "zhit" | "zfall" | "zdie" | "dragged" | "fall" | "zsever" => e.kind,
                _ => continue,
            };
            match counts.iter_mut().find(|c| c.0 == what) {
                Some(c) => c.1 += 1,
                None => counts.push((what, 1)),
            }
        }
        events.append(&mut s.events);
        if bad.is_none() {
            for (_, p) in s.parts.iter() {
                if !(p.p.x.is_finite() && p.p.y.is_finite() && p.p.z.is_finite()) || p.p.y < -1.0 {
                    bad = Some(format!("part {} ({}) at {:?} after {:.2} s", p.id, p.role, p.p, s.time));
                    break;
                }
            }
        }
    }
    let mut lines = Vec::new();
    let mut came = 0;
    for (i, &id) in ids.iter().enumerate() {
        let z = s.mobs.get(id);
        if first[i].is_some() {
            came += 1;
        }
        lines.push(format!(
            "robot {}: {:5.1} m away, closest {:4.2} m{}, now {:4.2} m, {} | {}",
            z.id,
            start[i],
            closest[i],
            first[i].map_or(String::from(", never within 1.6 m"), |t| format!(
                " (within 1.6 m at {t:4.1} s)"
            )),
            z.pos.distance_to(s.f().pos),
            if z.alive { z.mode } else { "dead" },
            modes[i].join(" > "),
        ));
    }
    let swings = counts.iter().find(|c| c.0 == "zswing").map_or(0, |c| c.1);
    lines.push(format!(
        "{came}/6 came within 1.6 m | in 20 s: {} | fighter up {}, at {:.2}, {:.2}",
        if counts.is_empty() {
            "nothing happened".to_string()
        } else {
            counts
                .iter()
                .map(|(k, v)| format!("{k} {v}"))
                .collect::<Vec<_>>()
                .join(", ")
        },
        s.f().up,
        s.f().pos.x,
        s.f().pos.z,
    ));
    // then each way a robot can end or be hurt, called directly (the fighter is still a stub, so its blows cannot
    // reach them yet): a cut, a smash, a hole, an arm and a leg off, knocked over, a slam's quake and a bolt
    let side = V3::new(1.0, 0.0, 0.0);
    let mid = |s: &Sim, id: MobId| s.mobs.get(id).pos.set_y(1.1);
    let (at0, at1, at2) = (mid(&s, ids[0]), mid(&s, ids[1]), mid(&s, ids[2]));
    s.kill_mob(ids[0], MobHow::new("cut", at0, side, 0.0));
    s.kill_mob(ids[1], MobHow::new("blunt", at1, side, 0.6));
    s.kill_mob(ids[2], MobHow::new("pierce", at2, side, 0.0));
    s.sever_mob(ids[3], "uarmL", side);
    s.sever_mob(ids[3], "shinR", side);
    s.knock_mob(ids[4], V3::new(2.0, 2.0, 0.0));
    let q = s.mobs.get(ids[5]).pos;
    s.quake_mobs(q.add_scaled(side, 1.5), 0.5);
    let torso = s.mobs.get(ids[5]).parts.get("torso").unwrap();
    let tm = s.parts[torso].mid();
    s.shot_mob(torso, tm, side, 1.7, 0.11);
    let ends = |s: &Sim| {
        s.log
            .robot_ends
            .iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    lines.push(format!(
        "after the blows: ended {} ({}) | robot 4 crawling {} | robot 5 down {} | robot 6 hp {:.1} down {} | {} corpses, {} parts",
        s.log.robots,
        ends(&s),
        s.mobs.get(ids[3]).crawl,
        s.mobs.get(ids[4]).rag,
        s.mobs.get(ids[5]).hp,
        s.mobs.get(ids[5]).rag,
        s.mobs.corpses.len(),
        s.parts.len(),
    ));
    let mut trouble = Vec::new();
    if s.log.robots != 3 {
        trouble.push(format!("{} robots ended by three killing blows", s.log.robots));
    }
    if !s.mobs.get(ids[3]).crawl {
        trouble.push("robot 4 kept its feet without a leg".to_string());
    }
    for k in 0..120 * 20 {
        s.world.bodies[froot].set_translation(fpos.set_y(1.05).r(), true);
        s.world.bodies[froot].set_linvel(V3::ZERO.r(), true);
        s.steer(V3::ZERO, V3::ZERO, false, false, None, None);
        s.step();
        events.append(&mut s.events);
        if k == 120 * 4 {
            let z = s.mobs.get(ids[4]);
            lines.push(format!(
                "4 s later: robot 5 {} ({}) | robot 4 {} | {} corpses",
                if z.rag { "still down" } else { "up again" },
                z.mode,
                s.mobs.get(ids[3]).mode,
                s.mobs.corpses.len(),
            ));
            if z.rag {
                trouble.push("robot 5 did not get up within 4 s".to_string());
            }
        }
        // (corpses that are sinking fall through the floor on purpose)
        let sinking: Vec<_> = s
            .mobs
            .corpses
            .iter()
            .filter(|c| c.sink.is_some())
            .flat_map(|c| c.parts.clone())
            .collect();
        for (id, p) in s.parts.iter() {
            if bad.is_none()
                && !sinking.contains(&id)
                && (!(p.p.x.is_finite() && p.p.y.is_finite() && p.p.z.is_finite()) || p.p.y < -3.0)
            {
                bad = Some(format!("part {} ({}) at {:?} after {:.2} s", p.id, p.role, p.p, s.time));
            }
        }
    }
    let (alive, robots) = (s.mobs.alive().count(), s.mobs.all.len());
    lines.push(format!(
        "20 s later: {} corpses, {} parts, {alive} alive of {robots} made (the fallen are replaced)",
        s.mobs.corpses.len(),
        s.parts.len(),
    ));
    if !s.mobs.corpses.is_empty() {
        trouble.push(format!("{} corpses still there after 20 s", s.mobs.corpses.len()));
    }
    if bad.is_none() && !trouble.is_empty() {
        bad = Some(trouble.join("; "));
    }
    let print = s.fingerprint(&events);
    Run {
        lines,
        came,
        swings,
        bad,
        print,
    }
}

/// Puts the giant at 0, 3.44, -14, out of the way of the robots (as pack.mjs did). The whole giant: its root and every
/// body of its limbs. Moving only the root (as the JS does) leaves the limbs behind, and the joints then fling it
/// hundreds of metres.
pub fn giant_aside(s: &mut Sim) {
    let root = s.monster.root;
    let off = V3::new(0.0, 3.44, -14.0) - V3::from(s.world.bodies[root].translation());
    let mut rbs: Vec<_> = s.parts.iter().filter(|(_, p)| p.owner == Owner::M).filter_map(|(_, p)| p.rb).collect();
    rbs.push(root);
    rbs.sort_by_key(|h| h.into_raw_parts());
    rbs.dedup();
    for rb in rbs {
        let at = V3::from(s.world.bodies[rb].translation()) + off;
        s.world.bodies[rb].set_translation(at.r(), true);
    }
}
