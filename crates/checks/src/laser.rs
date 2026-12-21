//! The ablation laser in the fight: does a pulse land on a robot and shove it back without knocking it over, does a
//! second one while it still reels throw it off its feet, does a loaded pulse throw it outright, does a pulse into the
//! floor at your feet launch you, does the heat shut it off after a run of pulses and let it fire again once cooled,
//! and does a pulse daze and push the giant.
//!
//! Fails when: pulses at a robot 5 m off miss; a single pulse knocks it over or barely moves it; the follow-up or a
//! loaded pulse leaves it standing; a pulse at your feet lifts you less than 0.4 m (a loaded one less than 1.5 m); the
//! laser never overheats in 20 quick pulses, or never fires again after; the giant takes no daze.
use sim::ablate::ABLATE;
use sim::core::{MobId, Owner};
use sim::math::V3;
use sim::{Cfg, Sim};

fn cfg(mobs: usize, seed: u32, foe: &str) -> Cfg {
    Cfg {
        foe: foe.into(),
        arm: Some("gun".into()),
        mobs,
        life: 99999.0,
        seed,
        ..Cfg::default()
    }
}
fn put(s: &mut Sim, z: MobId, x: f64, zz: f64) {
    let root = s.mobs.get(z).root;
    s.world.bodies[root].set_translation(V3::new(x, 0.88, zz).r(), true);
    s.world.bodies[root].set_linvel(V3::ZERO.r(), true);
    let m = s.mobs.get_mut(z);
    m.pos = V3::new(x, 0.0, zz);
    let (pos, yaw, width) = (m.pos, m.yaw, m.gait.legs.width);
    m.gait.place(pos, yaw, width, 0.0);
}
/// Player 0 aims at `at` (holding the button if `hold`) and steps once.
fn aim(s: &mut Sim, at: V3, hold: bool) {
    s.bind(0);
    s.steer(V3::ZERO, at.set_y(0.0), false, hold, None, Some(at));
    s.events.clear();
    s.step();
}
fn settle(s: &mut Sim) {
    s.monster.alive = false;
    for _ in 0..30 {
        s.step();
    }
}

pub fn run() -> Result<(), String> {
    let mut why: Vec<String> = Vec::new();

    // 1. a pulse at a robot 5 m off: shoved back, still standing; a second one while it reels: off its feet
    {
        let (mut landed, mut shoved, mut stood, mut thrown, tries) = (0, 0, 0, 0, 5usize);
        for i in 0..tries {
            let mut s = Sim::new(cfg(1, 300 + i as u32, "none"));
            settle(&mut s);
            let me = s.crew[0].f.pos;
            let z = s.mobs.live[0];
            put(&mut s, z, me.x + 0.6 * (i as f64 - 2.0), me.z + 5.0);
            s.mobs.get_mut(z).hp = 1000.0;
            let at = s.mobs.get(z).pos.set_y(1.2);
            for _ in 0..60 {
                aim(&mut s, at, false); // turn to it first
            }
            let p0 = s.mobs.get(z).pos;
            s.use_skill("attack");
            let (mut hit, mut down_after_one) = (false, false);
            for _ in 0..60 {
                aim(&mut s, at, false);
                hit |= s.events.iter().any(|e| e.kind == "ablate");
                down_after_one |= s.mobs.get(z).rag;
            }
            let moved = s.mobs.get(z).pos.distance_to(p0);
            // the second, quickly
            let at = s.mobs.get(z).pos.set_y(1.2);
            s.bind(0);
            s.use_skill("attack");
            let mut down = false;
            for _ in 0..50 {
                aim(&mut s, at, false);
                down |= s.mobs.get(z).rag;
            }
            landed += hit as usize;
            shoved += (moved > 0.25) as usize;
            stood += (!down_after_one) as usize;
            thrown += down as usize;
            println!("  try {i}: hit {hit} | shoved {moved:.2} m | down after one {down_after_one} | off its feet after two {down}");
        }
        println!("pulses: landed {landed}/{tries} | shoved {shoved} | stood after one {stood} | thrown by the second {thrown}");
        if landed < tries {
            why.push(format!("only {landed} of {tries} pulses landed"));
        }
        if shoved < landed {
            why.push(format!("only {shoved} of {landed} robots were shoved back"));
        }
        if stood < landed {
            why.push(format!("{} robots went down to a single pulse", landed - stood));
        }
        if thrown < landed {
            why.push(format!("the second pulse threw only {thrown} of {landed}"));
        }
    }

    // 2. a loaded pulse (held a full second and a half) throws a robot outright
    {
        let (mut thrown, tries) = (0, 4usize);
        for i in 0..tries {
            let mut s = Sim::new(cfg(1, 400 + i as u32, "none"));
            settle(&mut s);
            let me = s.crew[0].f.pos;
            let z = s.mobs.live[0];
            put(&mut s, z, me.x + 0.5 * (i as f64 - 1.5), me.z + 6.0);
            s.mobs.get_mut(z).hp = 1000.0;
            let at = s.mobs.get(z).pos.set_y(1.2);
            for _ in 0..60 {
                aim(&mut s, at, false);
            }
            s.use_skill("bash");
            let mut down = false;
            for k in 0..240 {
                let at = if s.mobs.get(z).rag { at } else { s.mobs.get(z).pos.set_y(1.2) }; // it walks meanwhile
                aim(&mut s, at, k < 180);
                down |= s.mobs.get(z).rag;
                if std::env::var("LASER_DEBUG").is_ok() {
                    for e in s.events.iter().filter(|e| ["pulse", "ablate", "zhurt", "dud", "zfall"].contains(&e.kind)) {
                        println!("    k {k} {} power {:.2} mode {} load {:.2} hit {:?}", e.kind, e.num("power").unwrap_or(0.0), s.crew[0].f.mode, s.crew[0].f.load, e.flag("hit"));
                    }
                }
            }
            thrown += down as usize;
        }
        println!("loaded pulses: threw {thrown}/{tries}");
        if thrown < tries {
            why.push(format!("a loaded pulse threw only {thrown} of {tries}"));
        }
    }

    // 3. into the floor at your feet: launched; loaded, much higher
    for loaded in [false, true] {
        let mut s = Sim::new(cfg(0, 500, "none"));
        settle(&mut s);
        let me = s.crew[0].f.pos;
        let at = me.add_scaled(sim::math::yaw_dir(s.crew[0].f.facing), 1.2).set_y(0.0);
        for _ in 0..40 {
            aim(&mut s, at, false);
        }
        let y0 = s.crew[0].f.air;
        s.use_skill(if loaded { "bash" } else { "attack" });
        let (mut top, mut launched) = (y0, false);
        for k in 0..300 {
            aim(&mut s, at, loaded && k < 170);
            launched |= s.events.iter().any(|e| e.kind == "launch");
            top = top.max(s.crew[0].f.air);
        }
        let rise = top - y0;
        let up = s.crew[0].f.up;
        println!("floor at your feet{}: launched {launched} | rose {rise:.2} m | on your feet after {up}", if loaded { ", loaded" } else { "" });
        let least = if loaded { 1.5 } else { 0.4 };
        if rise < least {
            why.push(format!("a{} pulse at your feet lifted you only {rise:.2} m", if loaded { " loaded" } else { "" }));
        }
        if !up {
            why.push("the launch left the fighter down".into());
        }
    }

    // 4. heat: quick pulses until it shuts off; then it cools and fires again
    {
        let mut s = Sim::new(cfg(0, 600, "none"));
        settle(&mut s);
        let me = s.crew[0].f.pos;
        let at = me.add_scaled(sim::math::yaw_dir(s.crew[0].f.facing), 12.0).set_y(1.2);
        let (mut pulses, mut duds, mut shut_after) = (0, 0, None);
        for k in 0..120 * 6 {
            if k % 30 == 0 && k < 120 * 3 {
                s.bind(0);
                s.use_skill("attack");
            }
            aim(&mut s, at, false);
            pulses += s.events.iter().filter(|e| e.kind == "pulse").count();
            duds += s.events.iter().filter(|e| e.kind == "dud").count();
            if shut_after.is_none() && s.events.iter().any(|e| e.kind == "overheat") {
                shut_after = Some(pulses);
            }
        }
        let cooled = !s.ablate.hot(0) && s.ablate.heat(0) < ABLATE::READY;
        s.bind(0);
        s.use_skill("attack");
        let mut again = false;
        for _ in 0..60 {
            aim(&mut s, at, false);
            again |= s.events.iter().any(|e| e.kind == "pulse");
        }
        println!("heat: shut off after {shut_after:?} pulses | dry clicks {duds} | cooled {cooled} | fires again {again}");
        if shut_after.is_none() {
            why.push("the laser never overheated".into());
        }
        if duds == 0 {
            why.push("an overheated laser still fired".into());
        }
        if !again {
            why.push("the laser did not fire again after cooling".into());
        }
    }

    // 4b. a pulse that kills goes on through: three weak robots in a line, one pulse
    {
        let (mut tries, mut all_through, mut most) = (0, 0, 0usize);
        for i in 0..4u32 {
            let mut s = Sim::new(cfg(3, 800 + i, "none"));
            settle(&mut s);
            let me = s.crew[0].f.pos;
            let ids: Vec<MobId> = s.mobs.live.clone();
            for (k, &z) in ids.iter().enumerate() {
                put(&mut s, z, me.x + 0.05 * i as f64, me.z + 4.0 + 1.6 * k as f64);
                s.mobs.get_mut(z).hp = 1.0;
            }
            let at = V3::new(me.x, 1.2, me.z + 10.0);
            for _ in 0..40 {
                aim(&mut s, at, false);
            }
            for &z in &ids {
                let x = s.mobs.get(z).pos;
                put(&mut s, z, me.x + 0.05 * i as f64, x.z);
            }
            s.bind(0);
            s.use_skill("attack");
            let mut punches = 0;
            for _ in 0..40 {
                aim(&mut s, at, false);
                punches += s.events.iter().filter(|e| e.kind == "punch").count();
                if std::env::var("LASER_DEBUG").is_ok() {
                    for e in s.events.iter().filter(|e| ["pulse", "ablate", "punch", "zdie", "zhurt", "zfall"].contains(&e.kind)) {
                        println!("    {} {:?} {:?}", e.kind, e.v3("p"), e.num("through"));
                    }
                }
            }
            let dead = ids.iter().filter(|&&z| !s.mobs.get(z).alive).count();
            println!("  line {i}: one pulse killed {dead} of 3 | went through {punches}");
            tries += 1;
            all_through += (dead >= 2 && punches >= 1) as usize;
            most = most.max(dead);
        }
        println!("through: one pulse killed two or more in {all_through}/{tries} lines, most {most}");
        if all_through * 2 < tries {
            why.push(format!("a killing pulse went on through in only {all_through} of {tries} lines"));
        }
    }

    // 5. the giant: a pulse dazes and pushes it
    {
        let mut s = Sim::new(cfg(0, 700, "monster"));
        for _ in 0..30 {
            s.step();
        }
        // the middle of the giant's body: its parts that are not limbs
        let body: Vec<V3> = s.parts.iter().filter(|(_, p)| p.owner == Owner::M && p.limb.is_none() && !p.gone).map(|(_, p)| p.mid()).collect();
        let mp = body.iter().fold(V3::ZERO, |a, &b| a + b).scale(1.0 / body.len().max(1) as f64);
        let daze0 = s.monster.daze;
        let (mut hits, mut most) = (0, 0.0f64);
        for k in 0..120 * 3 {
            if k % 40 == 0 {
                s.bind(0);
                s.use_skill("attack");
            }
            aim(&mut s, mp, false);
            hits += s.events.iter().filter(|e| e.kind == "ablate").count();
            most = most.max(s.monster.daze - daze0);
        }
        println!("giant: pulses landed {hits} | most daze added {most:.2}");
        if hits == 0 || most <= 0.0 {
            why.push(format!("pulses at the giant: {hits} landed, daze {most:.2}"));
        }
    }

    if why.is_empty() { Ok(()) } else { Err(why.join("; ")) }
}
