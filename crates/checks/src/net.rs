//! A shared game without the network: two players' fight is encoded every 4 steps and read back into a mirror, which
//! must then hold the same parts, cubes and places as the real simulation. Also: how many bytes that takes.
//! Ported from tools/checks/net.mjs. Then (Rust only) the same in the great hall, whose parts stand far past the 81.9 m
//! the old wire format could carry: they must arrive where they are.
use sim::drive::Driver;
use sim::net::{Intent, Mirror, Seen, by_id, encode_state, read_intent};
use sim::{Cfg, Event, Sim};

use crate::systems::fixed;

struct View {
    i: usize,
    seen: Seen,
    mirror: Mirror,
    drive: Driver,
    events: Vec<Event>,
    bytes: usize,
    big: usize,
}

pub fn run() -> Result<(), String> {
    let mut sim = Sim::new(Cfg {
        players: 2,
        mobs: 6,
        ..Cfg::default()
    });
    let mut views: Vec<View> = (0..2)
        .map(|i| View {
            i,
            seen: Seen::new(),
            mirror: Mirror::new(),
            drive: Driver::new(),
            events: Vec::new(),
            bytes: 0,
            big: 0,
        })
        .collect();
    sim.bind(1);
    sim.equip("gun");
    sim.bind(0);
    let mut bad = 0;
    const T: usize = 40;
    for k in 0..T * 120 {
        let ids = by_id(&sim);
        for v in &mut views {
            // each one walks at the giant, aims at it and attacks now and then, as a page would send it
            let mpos = sim.monster.pos;
            let to = (mpos - sim.crew[v.i].f.pos).set_y(0.0);
            let far = to.length() > 3.2;
            let body = if sim.monster.alive {
                sim.parts[sim.monster.body].id
            } else {
                0
            };
            let o = read_intent(
                &Intent {
                    wish: Some(if far { to.normalize().to_array() } else { [0.0; 3] }),
                    aim: Some([mpos.x, 0.6, mpos.z]),
                    on: body,
                    at: Some([mpos.x, 1.5, mpos.z]),
                    mark: body,
                    hover: 0,
                    rmb: false,
                    lmb: k % 90 < 4,
                    held: false,
                    q: false,
                },
                &ids,
            );
            sim.bind(v.i);
            v.drive.steer(&mut sim, &o);
            if k % 90 == 0 {
                v.drive.press(&mut sim, "attack", Some(false));
            }
        }
        sim.bind(0);
        sim.step();
        for v in &mut views {
            v.events.extend(sim.events.iter().cloned());
        }
        sim.events.clear();
        if k % 4 != 0 {
            continue;
        }
        for v in &mut views {
            let buf = encode_state(&mut sim, v.i, &mut v.seen, &v.events);
            v.events.clear();
            v.bytes += buf.len();
            v.big = v.big.max(buf.len());
            v.mirror.apply(&buf)?;
            v.mirror.events.clear();
        }
        // compare one mirror against the truth
        let m = &views[0].mirror;
        if m.parts.len() != sim.parts.len() {
            bad += 1;
            println!("parts {} {}", m.parts.len(), sim.parts.len());
        }
        for (_, p) in sim.parts.iter() {
            let Some(q) = m.by_id.get(&p.id) else {
                bad += 1;
                continue;
            };
            let off = q.p.distance_to(p.p);
            if off > 3e-3 {
                bad += 1;
                if bad < 5 {
                    println!("place {} {:?} {} {off}", p.id, p.owner, p.role);
                }
            }
            if q.grid.count != p.grid.count {
                bad += 1;
                if bad < 5 {
                    let z = p.z.map_or(String::new(), |z| {
                        let z = sim.mobs.get(z);
                        format!("robot {}{}", z.id, if z.alive { " alive" } else { " dead" })
                    });
                    println!(
                        "cubes {} {:?} {} {z} {} {} {} {}",
                        p.id, p.owner, p.role, p.attached, q.grid.count, p.grid.count, p.version
                    );
                }
            }
        }
        if m.crew[1].f.arm != "gun" || m.f().i != 0 {
            bad += 1;
        }
    }
    let m = &views[1].mirror;
    println!(
        "{T} s, mismatches {bad}, parts {}, robots alive {}, giant {} {}",
        sim.parts.len(),
        sim.mobs.alive().count(),
        if sim.monster.alive { "standing" } else { "down" },
        fixed(sim.monster.hp, 0)
    );
    for v in &views {
        println!(
            "player {}: {} KB/s, biggest message {} KB",
            v.i + 1,
            fixed(v.bytes as f64 / T as f64 / 1024.0, 1),
            fixed(v.big as f64 / 1024.0, 1)
        );
    }
    println!(
        "player 2 mirror: me {} arm {} bolts {} charges {} time {}",
        m.me,
        m.arm,
        m.bolts.len(),
        m.charges.len(),
        fixed(m.time, 2)
    );
    if bad > 0 {
        return Err(format!("{bad} mismatches between the mirror and the simulation"));
    }
    hall()
}

/// The great hall: 240 m across, the giant's pen 420 m out. Every part must arrive within the wire's step, far ones
/// too, and only the far ones pay for the wide form.
fn hall() -> Result<(), String> {
    let mut sim = Sim::new(Cfg {
        players: 2,
        map: "hall".into(),
        ..Cfg::default()
    });
    let (mut seen, mut m) = (Seen::new(), Mirror::new());
    const T: usize = 4;
    let (mut bytes, mut msgs, mut worst, mut bad) = (0usize, 0usize, 0.0f64, 0);
    for k in 0..T * 120 {
        sim.step();
        let ev: Vec<Event> = sim.events.drain(..).collect();
        if k % 4 != 0 {
            continue;
        }
        let buf = encode_state(&mut sim, 1, &mut seen, &ev);
        bytes += buf.len();
        msgs += 1;
        m.apply(&buf)?;
        m.events.clear();
        for (_, p) in sim.parts.iter() {
            let d = m.by_id.get(&p.id).map_or(f64::INFINITY, |q| q.p.distance_to(p.p));
            worst = worst.max(d);
            if d > 3e-3 {
                bad += 1;
            }
        }
    }
    let far = sim
        .parts
        .iter()
        .filter(|(_, p)| [p.p.x, p.p.y, p.p.z].iter().any(|v| v.abs() > 32767.0 / sim::net::POS))
        .count();
    let reach = sim.parts.iter().map(|(_, p)| p.p.length()).fold(0.0, f64::max);
    println!(
        "hall: {T} s, parts {} ({far} past 81.9 m, the farthest {} m out), worst {} mm, {} KB a message on average",
        sim.parts.len(),
        fixed(reach, 0),
        fixed(worst * 1000.0, 2),
        fixed(bytes as f64 / msgs as f64 / 1024.0, 2)
    );
    if far == 0 {
        return Err("no part past 81.9 m: the hall check tests nothing".into());
    }
    if bad > 0 {
        return Err(format!("{bad} far parts arrived in the wrong place"));
    }
    Ok(())
}
