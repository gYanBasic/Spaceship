//! The magnetic pinch in the fight: does a swing with the bank full fire the coil and jam a robot tough enough to
//! live through the blow (and not knock it flying), does a blow still smash a small robot in one and carry on
//! through it, do repeated pinches on one part lengthen the
//! jam, crush it for good and then drop it off whole, and does a pinch numb the giant's limb.
//!
//! Fails when: swings at a robot in reach never fire the coil; a pinched robot is not seized for at least 3.5 s or is
//! knocked over; the jam does not lengthen; the part is not crushed on the BREAK-th pinch or does not drop off on the
//! next; a pinch on the giant's limb leaves it able.
use sim::core::{MobId, Owner};
use sim::math::V3;
use sim::pinch::PINCH;
use sim::{Cfg, Sim};

fn cfg(mobs: usize, seed: u32, foe: &str) -> Cfg {
    Cfg {
        foe: foe.into(),
        arm: Some("mallet".into()),
        mobs,
        life: 99999.0,
        seed,
        ..Cfg::default()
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
/// Player 0 faces `at` and steps once.
fn face(s: &mut Sim, at: V3) {
    s.bind(0);
    s.steer(V3::ZERO, at.set_y(0.0), false, false, None, Some(at));
    s.events.clear();
    s.step();
}

/// One swing's timeline, step by step: the mode, the arm's yaw from the facing, and the head's speed (PINCH_SWING=1).
fn swing_timeline() {
    let mut s = Sim::new(cfg(1, 700, "none"));
    s.monster.alive = false;
    for _ in 0..30 {
        s.step();
    }
    let me = s.crew[0].f.pos;
    let z = s.mobs.live[0];
    put(&mut s, z, me.x, me.z + 1.8);
    s.mobs.get_mut(z).hp = 1000.0;
    let at = s.mobs.get(z).pos.set_y(1.1);
    s.bind(0);
    s.f_mut().point = Some(at);
    s.use_skill("attack");
    let mut last: Option<V3> = None;
    for k in 0..90 {
        face(&mut s, at);
        let w = &s.crew[0].s;
        let head = w.p.add_scaled(sim::math::Z.apply_quaternion(w.q), 0.72);
        let v = last.map_or(0.0, |l| head.distance_to(l) * 120.0);
        last = Some(head);
        let f = &s.crew[0].f;
        if k % 3 == 0 {
            println!(
                "  t {:.3} mode {:8} t_in {:.3} phi-facing {:+.2} pitch {:.2} head {:.1} m/s",
                k as f64 / 120.0,
                f.mode,
                f.t,
                sim::math::wrap(f.phi - f.facing),
                f.pitch,
                v
            );
        }
    }
}

pub fn run() -> Result<(), String> {
    let mut why: Vec<String> = Vec::new();
    if std::env::var("PINCH_SWING").is_ok() {
        swing_timeline();
    }

    // 1. a swing at a tough robot 1.7 m off (one that lives through the blow), bank full: the coil fires and seizes
    // it, and it stays seized
    {
        let (mut fired, mut seized_well, mut knocked_by_pinch, mut tries) = (0, 0, 0, 0);
        for i in 0..5 {
            let mut s = Sim::new(cfg(1, 300 + i, "none"));
            s.monster.alive = false;
            for _ in 0..30 {
                s.step();
            }
            let me = s.crew[0].f.pos;
            let z = s.mobs.live[0];
            put(&mut s, z, me.x + 0.3 * (i as f64 - 2.0), me.z + 1.7);
            s.mobs.get_mut(z).hp = 1000.0;
            for _ in 0..3 {
                s.step();
            }
            tries += 1;
            let (mut pinched_at, mut seized, mut knocked) = (None, 0.0, false);
            for k in 0..120 * 7 {
                let at = s.mobs.get(z).pos.set_y(1.1);
                // one swing a second until the coil has fired; then only watching the jam
                if k % 120 == 0 && pinched_at.is_none() {
                    s.bind(0);
                    s.f_mut().point = Some(at);
                    s.use_skill("attack");
                }
                face(&mut s, at);
                let fire = s.events.iter().any(|e| e.kind == "pinch");
                if std::env::var("PINCH_DEBUG").is_ok() {
                    for e in s.events.iter().filter(|e| ["pound", "swing", "meet", "zhurt", "pinch"].contains(&e.kind)) {
                        println!("    k {k} {} {:?} mode {} rag {}", e.kind, e.text("what"), s.crew[0].f.mode, s.mobs.get(z).rag);
                    }
                }
                if fire && pinched_at.is_none() {
                    pinched_at = Some(k);
                }
                let m = s.mobs.get(z);
                if pinched_at.is_some() && m.mode == "pinched" {
                    seized += 1.0 / 120.0;
                }
                if pinched_at.is_some() && m.rag {
                    knocked = true;
                }
            }
            if pinched_at.is_some() {
                fired += 1;
            }
            if seized >= 3.5 {
                seized_well += 1;
            }
            knocked_by_pinch += knocked as usize;
            println!("  try {i}: coil fired {} | seized {seized:.1} s | knocked over while pinched {knocked}", pinched_at.is_some());
        }
        println!(
            "swings: coil fired {fired}/{tries} | seized 3.5 s or more {seized_well} | knocked over by a pinch {knocked_by_pinch}"
        );
        if fired * 2 < tries {
            why.push(format!("the coil fired in {fired} of {tries} fights"));
        }
        if seized_well < fired {
            why.push(format!("only {seized_well} of {fired} pinched robots were seized 3.5 s"));
        }
        if knocked_by_pinch > 0 {
            why.push(format!("{knocked_by_pinch} pinched robots were knocked over"));
        }
    }

    // 1b. the hammer smashes a small robot in one blow, bank full or not, and carries on through it
    {
        let (mut killed, mut through, mut tries) = (0, 0, 0);
        for i in 0..5 {
            let mut s = Sim::new(cfg(1, 600 + i, "none"));
            s.monster.alive = false;
            for _ in 0..30 {
                s.step();
            }
            let me = s.crew[0].f.pos;
            let z = s.mobs.live[0];
            put(&mut s, z, me.x + 0.3 * (i as f64 - 2.0), me.z + 1.7);
            for _ in 0..3 {
                s.step();
            }
            tries += 1;
            // half of them with the bank full: the blow kills before the coil has anything to jam
            s.pinch.bank[0] = if i % 2 == 0 { 1.0 } else { 0.0 };
            let at = s.mobs.get(z).pos.set_y(1.1);
            s.bind(0);
            s.f_mut().point = Some(at);
            s.use_skill("attack");
            let (mut dead_at, mut travel, mut last) = (None, 0.0f64, None::<V3>);
            for k in 0..120 {
                face(&mut s, at);
                if dead_at.is_none() && !s.mobs.get(z).alive {
                    dead_at = Some(k);
                }
                // how far the head travels in the 0.15 s after the kill: stopped dead it barely moves
                if let Some(d) = dead_at
                    && k <= d + 18
                {
                    let w = &s.crew[0].s;
                    let head = w.p.add_scaled(sim::math::Z.apply_quaternion(w.q), 0.72);
                    if let Some(l) = last {
                        travel += head.distance_to(l);
                    }
                    last = Some(head);
                }
            }
            if dead_at.is_some() {
                killed += 1;
                if travel > 0.8 {
                    through += 1;
                }
            }
            println!("  smash {i}: killed {} | head travelled {travel:.2} m in the 0.15 s after", dead_at.is_some());
        }
        println!("smashes: killed in one blow {killed}/{tries} | carried on through {through}");
        if killed < tries {
            why.push(format!("only {killed} of {tries} small robots died to one blow"));
        }
        if through < killed {
            why.push(format!("the hammer stopped on {} of {killed} robots it smashed", killed - through));
        }
    }

    // 2. one part pinched again and again: the jam lengthens, it is crushed for good, then it drops off whole
    {
        let mut s = Sim::new(cfg(1, 400, "none"));
        s.monster.alive = false;
        for _ in 0..30 {
            s.step();
        }
        let z = s.mobs.live[0];
        let arm = s.mobs.get(z).parts.get("uarmR");
        let mut jams = Vec::new();
        let (mut crushed, mut dropped, mut pace) = (false, false, 0.0);
        if let Some(arm) = arm {
            let pace0 = s.mobs.get(z).pace;
            for k in 1..=PINCH::BREAK + 1 {
                s.bind(0);
                s.pinch.bank[0] = 1.0;
                s.events.clear();
                let at = s.parts[arm].mid();
                s.pinch_mob(z, Some(arm), at, V3::new(0.0, 0.0, 1.0));
                crushed |= s.events.iter().any(|e| e.kind == "crushed");
                dropped |= s.events.iter().any(|e| e.kind == "unlocked");
                if k <= PINCH::BREAK {
                    jams.push(s.mobs.get(z).jam);
                }
                for _ in 0..12 {
                    s.step();
                }
            }
            pace = s.mobs.get(z).pace / pace0;
            let gone = s.mobs.get(z).parts.get("uarmR").is_none();
            dropped &= gone;
            let loose = s.parts.iter().filter(|(_, p)| p.owner != Owner::F && p.role == "uarmR" && !p.attached).count();
            println!(
                "one arm: jams {} s | crushed for good {crushed} (pace now {pace:.2}) | dropped off whole {dropped} | loose upper arms {loose} | robot alive {}",
                jams.iter().map(|j| format!("{j:.1}")).collect::<Vec<_>>().join(", "),
                s.mobs.get(z).alive
            );
        }
        if jams.windows(2).any(|w| w[1] <= w[0]) {
            why.push(format!("the jam did not lengthen: {jams:?}"));
        }
        if !crushed || pace > 0.95 {
            why.push("the arm was not crushed for good".into());
        }
        if !dropped {
            why.push("the crushed arm did not drop off".into());
        }
    }

    // 3. the giant: a pinch on a limb numbs it
    {
        let mut s = Sim::new(cfg(0, 500, "monster"));
        for _ in 0..30 {
            s.step();
        }
        let leg = s.parts.iter().find(|(_, p)| p.limb.is_some() && p.attached).map(|(id, _)| id);
        if let Some(leg) = leg {
            s.bind(0);
            let at = s.parts[leg].mid();
            let l = s.parts[leg].limb.unwrap_or(0);
            let before = s.monster.limbs[l].numb;
            s.pinch_giant(leg, at, V3::new(0.0, 0.0, 1.0));
            let numb = s.monster.limbs[l].numb;
            println!("giant: limb numb {before:.1} -> {numb:.1} s");
            if numb < 2.5 {
                why.push(format!("a pinch numbed the giant's limb for only {numb:.1} s"));
            }
        }
    }

    if why.is_empty() { Ok(()) } else { Err(why.join("; ")) }
}
