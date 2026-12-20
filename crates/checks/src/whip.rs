//! The monofilament whip in the fight: does a lash land on the robot aimed at and cut it without taking a limb, does a
//! second cut on the same part take it, does a grab yank a robot off its feet and a let-go throw it, does a grab on
//! the giant only strain it, and what a step costs with robots round the line.
//!
//! Fails when: lashes aimed at robots in reach mostly miss; a first cut takes a limb; a grab never yanks a robot or
//! the let-go never throws it; a grab moves the giant; a step with the line out among robots takes over 2 ms.
use std::time::Instant;

use sim::core::{MobId, PartId};
use sim::math::V3;
use sim::{Cfg, Sim};

fn cfg(foe: &str, mobs: usize, seed: u32) -> Cfg {
    Cfg {
        foe: foe.into(),
        arm: Some("whip".into()),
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
/// Player 0 aims at `at` (and holds Q or not) for one step.
fn aim(s: &mut Sim, at: V3, q: bool) {
    s.bind(0);
    s.steer(V3::ZERO, at.set_y(0.0), false, false, None, Some(at));
    s.whip_hold(q);
    s.events.clear();
    s.step();
}
fn part(s: &Sim, z: MobId, role: &str) -> Option<PartId> {
    s.mobs.get(z).parts.get(role)
}
fn limbs(s: &Sim, z: MobId) -> usize {
    s.mobs.get(z).parts.ids().len()
}
/// A fresh fight with one robot `far` metres in front of player 0, still; and that robot.
fn one(seed: u32, far: f64, side: f64) -> (Sim, MobId) {
    let mut s = Sim::new(cfg("none", 1, seed));
    s.monster.alive = false;
    for _ in 0..30 {
        s.step();
    }
    let me = s.crew[0].f.pos;
    let z = s.mobs.live[0];
    put(&mut s, z, me.x + side, me.z + far);
    for _ in 0..3 {
        s.step();
    }
    (s, z)
}

/// Walking and running about with a weapon, striking now and then: how often both feet are off the deck at once
/// (a hop), and how high the body goes. For looking into hops (WHIP_WALK=1).
fn walk_about(arm: &str) {
    for (pace, name) in [(0.5, "walk"), (1.0, "run"), (0.0, "turn"), (-0.5, "strafe"), (-1.0, "back")] {
        let mut c = cfg("none", 0, 900);
        c.arm = Some(arm.into());
        let mut s = Sim::new(c);
        s.monster.alive = false;
        for _ in 0..30 {
            s.step();
        }
        let (mut both, mut lifted, mut most, mut hops) = (0, 0, 0.0f64, 0);
        let mut was_both = false;
        let (mut together, mut was_down) = (0, [true, true]);
        for k in 0..1200 {
            let t = k as f64 / 120.0;
            let wish = match name {
                // facing a fixed point north, stepping sideways (left and right) or back and forth
                "strafe" => V3::new(if (t * 0.5).sin() > 0.0 { 1.0 } else { -1.0 }, 0.0, 0.0),
                "back" => V3::new(0.0, 0.0, if (t * 0.5).sin() > 0.0 { 1.0 } else { -1.0 }),
                _ => V3::new((t * 0.7).cos(), 0.0, (t * 0.7).sin()).scale(pace),
            };
            let me = s.crew[0].f.pos;
            // turning on the spot: the aim jumps round a quarter or more each lash
            let a = if pace == 0.0 { (k / 84) as f64 * 2.1 } else { t * 0.7 + 0.6 };
            let at = if pace < 0.0 {
                me + V3::new(0.0, 1.1, -3.5)
            } else {
                me + V3::new(a.cos() * 3.5, 1.1, a.sin() * 3.5)
            };
            s.bind(0);
            s.steer(wish, at.set_y(0.0), false, false, None, Some(at));
            if k % 84 == 40 {
                s.use_skill("attack");
            }
            s.events.clear();
            s.step();
            let f = &s.crew[0].f;
            let off = f.gait.feet.iter().all(|ft| !ft.down);
            let down = [f.gait.feet[0].down, f.gait.feet[1].down];
            // both feet leaving the deck in the same step: a two-footed hop
            if was_down[0] && was_down[1] && !down[0] && !down[1] {
                together += 1;
            }
            was_down = down;
            both += off as usize;
            if off && !was_both {
                hops += 1;
            }
            was_both = off;
            lifted += (f.lift > 0.06) as usize;
            most = most.max(f.lift);
        }
        println!(
            "  {arm} {name}: both feet up {both} of 1200 steps in {hops} spells | both lifting at once {together} | off the ground {lifted} | highest {most:.3} m"
        );
    }
}

pub fn run() -> Result<(), String> {
    let mut why: Vec<String> = Vec::new();
    if std::env::var("WHIP_WALK").is_ok() {
        for arm in ["whip", "gun", "sword"] {
            walk_about(arm);
        }
    }

    // 1. a lash at a robot's torso from 3 to 4.4 m: it lands, it harms, it takes nothing off
    {
        let (mut landed, mut tries, mut lost, mut snaps, mut flinched, mut fastest) = (0, 0, 0, 0, 0, 0.0f64);
        for i in 0..6 {
            let far = 3.0 + i as f64 * 0.28;
            let (mut s, z) = one(100 + i, far, if i % 2 == 0 { 0.6 } else { -0.6 });
            let Some(t) = part(&s, z, "torso") else { continue };
            let before = limbs(&s, z);
            let hp = s.mobs.get(z).hp;
            tries += 1;
            let at = s.parts[t].mid();
            s.bind(0);
            s.f_mut().point = Some(at);
            s.use_skill("attack");
            let mut cracked = false;
            let mut flinch = false;
            let mut lifted = (0.0f64, 0usize);
            let (mut zboth, mut zwas) = (0usize, [true, true]);
            for _ in 0..90 {
                {
                    let g = &s.mobs.get(z).gait;
                    let d = [g.feet[0].down, g.feet[1].down];
                    if zwas[0] && zwas[1] && !d[0] && !d[1] {
                        zboth += 1;
                    }
                    zwas = d;
                }
                lifted.0 = lifted.0.max(s.crew[0].f.lift);
                lifted.1 += (s.crew[0].f.lift > 0.06) as usize;
                let at = s.parts[t].mid();
                aim(&mut s, at, false);
                cracked |= s.events.iter().any(|e| e.kind == "crack" && e.text("what") == Some("robot"));
                snaps += s.events.iter().filter(|e| e.kind == "snap").count();
                flinch |= cracked && s.mobs.get(z).mode == "recoil";
                if let Some(w) = s.whips.lines[0].as_ref() {
                    fastest = fastest.max(w.tip_speed);
                }
            }
            flinched += flinch as usize;
            if std::env::var("WHIP_DEBUG").is_ok() {
                let me = s.crew[0].f.pos;
                println!(
                    "  try {i}: far {far:.2} cracked {cracked} robot at {:.2} m | fighter lift up to {:.3} m, {} steps off the ground | robot: both feet lifting at once {zboth}, mode {}",
                    s.mobs.get(z).pos.distance_to(me),
                    lifted.0,
                    lifted.1,
                    s.mobs.get(z).mode
                );
            }
            if cracked && s.mobs.get(z).hp < hp {
                landed += 1;
            }
            if s.mobs.get(z).alive && limbs(&s, z) < before {
                lost += 1;
            }
        }
        println!(
            "lash: landed {landed}/{tries} | limbs lost to one cut {lost} | robots flinched {flinched} | snaps {snaps} | tip up to {fastest:.0} m/s"
        );
        if flinched * 3 < landed * 2 {
            why.push(format!("cracks made {flinched} of {landed} robots flinch"));
        }
        if landed * 3 < tries * 2 {
            why.push(format!("lashes at robots in reach landed {landed}/{tries}"));
        }
        if lost > 0 {
            why.push(format!("a single cut took {lost} limbs"));
        }
    }

    // 2. lashes at the same arm, one after another: the first only marks it, a second takes it
    {
        let (mut first, mut later, mut tries) = (0, 0, 0);
        for i in 0..4 {
            let (mut s, z) = one(200 + i, 3.6, 0.3);
            let Some(arm) = part(&s, z, "uarmR") else { continue };
            tries += 1;
            let before = limbs(&s, z);
            for k in 0..4 {
                if !s.mobs.get(z).alive || s.mobs.get(z).parts.get("uarmR") != Some(arm) {
                    break;
                }
                let at = s.parts[arm].mid();
                s.bind(0);
                s.f_mut().point = Some(at);
                s.use_skill("attack");
                for _ in 0..80 {
                    if s.mobs.get(z).parts.get("uarmR") != Some(arm) {
                        break;
                    }
                    let at = s.parts[arm].mid();
                    aim(&mut s, at, false);
                }
                if limbs(&s, z) < before {
                    if k == 0 {
                        first += 1;
                    } else {
                        later += 1;
                    }
                    break;
                }
            }
        }
        println!("the same arm lashed again: taken by the first lash {first}, by a later one {later}, of {tries}");
        if first > 0 {
            why.push(format!("a first lash took an arm {first} times"));
        }
    }

    // 3. a grab on a robot's torso, dragged to the side for 0.6 s, let go: yanked off its feet, thrown
    {
        let (mut yanked, mut thrown, mut tries) = (0, 0, 0);
        let mut farthest: f64 = 0.0;
        for i in 0..4 {
            let (mut s, z) = one(300 + i, 3.4, 0.4);
            let Some(t) = part(&s, z, "torso") else { continue };
            tries += 1;
            let start = s.mobs.get(z).pos;
            let at = s.parts[t].mid();
            s.bind(0);
            s.f_mut().point = Some(at);
            s.use_skill("grab");
            let me = s.crew[0].f.pos;
            let side = me + V3::new(4.0, 1.0, 1.5);
            let mut was_yanked = false;
            for k in 0..200 {
                let held = k < 95;
                let to = if k < 40 { s.parts[t].mid() } else { side };
                aim(&mut s, to, held);
                was_yanked |= s.events.iter().any(|e| e.kind == "yank");
            }
            let end = s.parts[t].mid().set_y(0.0);
            let moved = end.distance_to(start.set_y(0.0));
            farthest = farthest.max(moved);
            if was_yanked {
                yanked += 1;
            }
            if was_yanked && moved > 1.5 {
                thrown += 1;
            }
        }
        println!("grab: yanked {yanked}/{tries} | thrown over 1.5 m {thrown} | farthest {farthest:.1} m");
        if yanked * 2 < tries || thrown == 0 {
            why.push(format!("grabs yanked {yanked}/{tries} and threw {thrown}"));
        }
    }

    // 4. a grab on the giant's lowest limb, held 2 s: it only strains (dazed, hardly moved)
    {
        let mut s = Sim::new(cfg("none", 0, 400));
        for _ in 0..30 {
            s.step();
        }
        let me = s.crew[0].f.pos;
        let low = s
            .parts
            .iter()
            .filter(|(_, p)| p.limb.is_some() && p.attached)
            .min_by(|a, b| a.1.mid().distance_to(me).total_cmp(&b.1.mid().distance_to(me)))
            .map(|(id, _)| id);
        let pos0 = s.monster.pos;
        let (mut wrapped, mut daze) = (false, 0.0f64);
        if let Some(leg) = low {
            // stand the fighter 3 m from the limb, on the side it was on
            let at = s.parts[leg].mid();
            let mut away = V3::new(me.x - at.x, 0.0, me.z - at.z);
            away = away * (3.0 / away.length().max(1e-6));
            let spot = V3::new(at.x + away.x, 0.0, at.z + away.z);
            s.bind(0);
            let root = s.f().root;
            let b = &mut s.world.bodies[root];
            b.set_translation(V3::new(spot.x, sim::fighter::STAND, spot.z).r(), true);
            b.set_linvel(V3::ZERO.r(), true);
            let f = s.f_mut();
            f.pos = spot;
            f.gait.place(f.pos, f.facing, 0.27, 0.0);
            for _ in 0..10 {
                s.step();
            }
            let far = s.parts[leg].mid().distance_to(s.crew[0].f.pos);
            println!("giant: the nearest limb is {far:.1} m away");
            s.bind(0);
            s.f_mut().point = Some(s.parts[leg].mid());
            s.use_skill("grab");
            for _ in 0..240 {
                let at = s.parts[leg].mid();
                aim(&mut s, at + V3::new(3.0, 0.0, 0.0), true);
                wrapped |= s.events.iter().any(|e| e.kind == "wrap" && e.text("what") == Some("giant"));
                daze = daze.max(s.monster.daze);
            }
        }
        let moved = s.monster.pos.distance_to(pos0);
        println!("giant: wrapped {wrapped} | daze up to {daze:.2} | moved {moved:.2} m");
        if wrapped && moved > 2.0 {
            why.push(format!("a grab dragged the giant {moved:.1} m"));
        }
    }

    // 5. what a step costs with the line out among six robots
    {
        let mut s = Sim::new(cfg("none", 6, 500));
        s.monster.alive = false;
        for _ in 0..30 {
            s.step();
        }
        let me = s.crew[0].f.pos;
        let ids = s.mobs.live.clone();
        for (k, &z) in ids.iter().enumerate() {
            let a = k as f64 * 0.5 - 1.2;
            put(&mut s, z, me.x + a.sin() * 3.5, me.z + a.cos() * 3.5);
        }
        let mut worst: f64 = 0.0;
        let mut all = 0.0;
        for k in 0..240 {
            if k % 40 == 0 {
                s.bind(0);
                s.f_mut().point = Some(me + V3::new(0.0, 1.1, 3.5));
                s.use_skill("attack");
            }
            let t0 = Instant::now();
            aim(&mut s, me + V3::new(0.0, 1.1, 3.5), false);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            worst = worst.max(ms);
            all += ms;
        }
        println!("cost: {:.2} ms a step on average, worst {worst:.2} ms (six robots round the line)", all / 240.0);
        if all / 240.0 > 2.0 {
            why.push(format!("a step with the line out takes {:.2} ms", all / 240.0));
        }
    }

    if why.is_empty() { Ok(()) } else { Err(why.join("; ")) }
}
