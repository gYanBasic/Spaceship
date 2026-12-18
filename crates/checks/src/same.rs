//! A fingerprint of one scripted fight with fixed dice (tools/checks/same.mjs): the same session is run twice in this
//! process and must give byte-identical results (the Rust sim deterministic with itself). Prints the same.mjs line per
//! weapon, plus the fingerprint; compare the printout with an earlier run to prove a change altered nothing.
//!
//! Besides the same.mjs script, each run drops loose blocks on the giant and sweeps a blade through them, so the cutting,
//! breaking off and new bodies of sim.rs are part of the fingerprint while the fighter is still a stub.
use sim::core::{GROUP, Owner, PartId};
use sim::math::{Q4, V3};
use sim::voxels::{Grid, MAT};
use sim::{Cfg, Sim};

pub fn run() -> Result<(), String> {
    let a = session();
    let b = session();
    for line in &a.0 {
        println!("  {line}");
    }
    println!("  fingerprint {:016x}", a.1);
    if a != b {
        return Err(format!("two runs differ: {:016x} then {:016x}", a.1, b.1));
    }
    println!("  second run identical");
    Ok(())
}

fn session() -> (Vec<String>, u64) {
    let mut lines = Vec::new();
    let mut all = 0u64;
    for arm in ["sword", "mallet", "gun", "mines"] {
        let mut s = Sim::new(Cfg {
            arm: Some(arm.into()),
            mobs: 6,
            foe: "any".into(),
            seed: 12345,
            ..Cfg::default()
        });
        s.equip(arm);
        let mut events = 0;
        let mut seen = Vec::new();
        let blocks = drop_blocks(&mut s);
        for k in 0..120 * 30 {
            let (fpos, near) = {
                let f = s.f();
                let near = s
                    .mobs
                    .alive()
                    .min_by(|a, b| a.pos.distance_to(f.pos).total_cmp(&b.pos.distance_to(f.pos)))
                    .map(|z| (z.pos, z.parts.get("torso")));
                (f.pos, near)
            };
            let robots = k % 1200 < 600 && near.is_some();
            let foe = if robots { near.unwrap().0 } else { s.monster.pos };
            let to = (foe - fpos).set_y(0.0);
            let d = to.length();
            let mark = if robots { near.unwrap().1 } else { Some(s.monster.body) };
            let point = if arm == "gun" {
                mark.map(|m| s.parts[m].mid())
            } else {
                None
            };
            s.steer(
                if d > 2.2 { to.normalize() } else { V3::ZERO },
                foe.set_y(if arm == "gun" { 1.2 } else { 0.0 }),
                k % 700 > 640,
                k % 900 > 820,
                mark,
                point,
            );
            if k % 40 == 0 {
                s.use_skill("attack");
            }
            if k % 333 == 0 {
                s.use_skill(match arm {
                    "sword" => "thrust",
                    "mallet" => "slam",
                    _ => "bash",
                });
            }
            if k % 517 == 0 {
                s.use_skill("dodge");
            }
            s.step();
            if k % 30 == 15 {
                sweep(&mut s, &blocks, k);
            }
            if k % 600 == 300 {
                split(&mut s, &blocks, k / 600);
            }
            events += s.events.len();
            seen.append(&mut s.events);
        }
        let mut sum = 0.0;
        for (_, p) in s.parts.iter() {
            sum += p.p.x * 1.3 + p.p.y * 0.7 + p.p.z + p.grid.count as f64 * 1e-3;
        }
        let print = s.fingerprint(&seen);
        all ^= print.rotate_left(lines.len() as u32 * 7);
        let f = s.f();
        lines.push(format!(
            "{arm:<7} fighter {:.3} {:.3} {} | giant {:.3} {:.3} {:.3} | robots {} | parts {} {:.3} | cut {} | events {} | {:016x}",
            f.pos.x,
            f.pos.z,
            f.mode,
            s.monster.hp,
            s.monster.pos.x,
            s.monster.pos.z,
            s.mobs.alive().count(),
            s.parts.len(),
            sum,
            s.log.cut,
            events,
            print,
        ));
    }
    (lines, all)
}

/// Five loose blocks of soft webbing dropped onto the giant from above, spinning a little: they fall, land and tumble,
/// and are soft enough for the sweeps to cut pieces off.
fn drop_blocks(s: &mut Sim) -> Vec<PartId> {
    let mut out = Vec::new();
    for i in 0..5 {
        let mut g = Grid::new(8, 8, 8, 4.0, 4.0, 4.0);
        for z in 0..8 {
            for y in 0..8 {
                for x in 0..8 {
                    g.set(x, y, z, if (x + y + z) % 5 == 0 { MAT::WIRE } else { MAT::WEB });
                }
            }
        }
        let id = s.parts.make(g, Owner::D, "chunk");
        let at = s.monster.pos + V3::new(i as f64 * 0.9 - 1.8, 3.0 + i as f64 * 0.7, 0.4 * (i % 2) as f64);
        s.parts[id].place(at, Q4::from_axis_angle(V3::new(0.0, 1.0, 0.0), i as f64));
        s.parts[id].save();
        let spin = V3::new(0.3 * i as f64, 0.0, -0.2);
        let rb = s.body_for(
            id,
            GROUP::DEBRIS,
            GROUP::GROUND | GROUP::FIGHTER | GROUP::MONSTER | GROUP::DEBRIS,
            None,
            Some(spin),
        );
        s.parts[id].rb = Some(rb);
        s.parts.add(id);
        out.push(id);
    }
    out
}

/// A blade swept down through each block still in the fight at 18 m/s, as a live cut would sweep it. The stub fighter
/// does not hold its weapon yet, so the weapon's body is put at each block with that speed, and sent back after.
fn sweep(s: &mut Sim, blocks: &[PartId], k: usize) {
    let rb = s.s().rb;
    let home = s.world.bodies[rb].translation();
    s.world.bodies[rb].set_linvel(V3::new(0.0, -18.0, 0.0).r(), true);
    for &id in blocks {
        if !s.parts.has(id) {
            continue;
        }
        let c = s.parts[id].mid();
        let side = V3::new(((k / 30) % 5) as f64 * 0.1 - 0.2, 0.0, 0.6);
        let w0 = [c + side + V3::new(0.0, 0.5, 0.0), c - side + V3::new(0.0, 0.5, 0.0)];
        let w1 = [c + side - V3::new(0.0, 0.5, 0.0), c - side - V3::new(0.0, 0.5, 0.0)];
        s.world.bodies[rb].set_translation(c.r(), true); // the weapon's body where the cut is, as in a real swing
        s.cut_part(id, w0, w1);
    }
    s.world.bodies[rb].set_translation(home, true);
    s.world.bodies[rb].set_linvel(V3::ZERO.r(), true);
    s.world.bodies[rb].set_angvel(V3::ZERO.r(), true);
}

/// A clean cut through one block: a whole layer of its cubes gone at once, then settle sorts out what still holds
/// together, so the halves become pieces of their own (break_off, new bodies).
fn split(s: &mut Sim, blocks: &[PartId], n: usize) {
    let Some(&id) = blocks.iter().filter(|&&b| s.parts.has(b)).nth(n % blocks.len()) else {
        return;
    };
    let g = &mut s.parts[id].grid;
    let z = g.nz / 2;
    for y in 0..g.ny {
        for x in 0..g.nx {
            g.set(x, y, z, 0);
        }
    }
    s.settle(id, "debris");
}
