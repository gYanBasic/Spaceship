//! The giant on its own (new with the Rust port, no JS file): a fresh giant against a fighter standing still 12 m in
//! front of it (held on its spot every step, as the fighter is not ported yet to keep its own feet), 20 s. Does it stay up, walk over, turn to face and attack? And with foe 'none', does it stand quietly
//! where it was? Prints what it does every 2 s, the moves it made and its events.
//!
//! The same set-up run on the JS (pinned fighter, three games): 6 to 8 moves (tail, wing, claw), 25 to 28 stomps,
//! nearest 2.4 to 2.5 m, 9.3 to 9.5 m walked, most tilt 0.74 rad (leaning into the tail spin), never toppled. A topple
//! needs a tilt near 1 rad (up.y under 0.55), so more than 0.9 counts as falling over.
use std::collections::BTreeMap;

use sim::math::{V3, wrap, yaw_of};
use sim::{Cfg, Sim};

pub fn run() -> Result<(), String> {
    let mut bad = Vec::new();
    for foe in ["any", "none"] {
        let mut s = Sim::new(Cfg {
            foe: foe.into(),
            life: 99999.0,
            ..Cfg::default()
        });
        // the target: the fighter set down 12 m in front of the giant, and left there
        let m0 = s.monster.pos;
        let spot = m0.set_y(0.0) + V3::new(0.0, 0.0, 12.0);
        let pin = |s: &mut Sim| {
            let root = s.f().root;
            let b = &mut s.world.bodies[root];
            let y = b.translation().y;
            b.set_translation(V3::new(spot.x, y as f64, spot.z).r(), true);
            b.set_linvel(V3::ZERO.r(), true);
        };
        pin(&mut s);
        for _ in 0..40 {
            pin(&mut s);
            s.step();
        }
        s.events.clear();
        let mut acts: BTreeMap<&str, u32> = BTreeMap::new();
        let mut events: BTreeMap<&str, u32> = BTreeMap::new();
        let mut last: Option<(&str, &str)> = None;
        let mut nearest = f64::INFINITY;
        let mut low = f64::INFINITY;
        let mut bad_num = false;
        println!("  foe {foe}: fighter at {:.1} m", (s.f().pos - m0.set_y(0.0)).length());
        for k in 1..=120 * 20 {
            let fpos = s.f().pos;
            s.steer(V3::ZERO, s.monster.pos.set_y(0.0), false, false, None, None);
            pin(&mut s); // still: whatever hits it, it is back on its spot for the next step
            s.step();
            for e in &s.events {
                *events.entry(e.kind).or_default() += 1;
            }
            s.events.clear();
            let m = &s.monster;
            let now = m.act.as_ref().map(|a| (a.kind, a.phase));
            if let Some((kind, "cock")) = now
                && last.is_none_or(|l| l.0 != kind || l.1 != "cock")
            {
                *acts.entry(kind).or_default() += 1;
            }
            last = now;
            let dist = (fpos - m.pos.set_y(0.0)).length();
            nearest = nearest.min(dist);
            low = low.min(m.pos.y);
            if !(m.pos.x.is_finite() && m.pos.y.is_finite() && m.pos.z.is_finite()) {
                bad_num = true;
                break;
            }
            if k % 240 == 0 {
                let face = wrap(yaw_of(fpos - m.pos) - m.yaw);
                println!(
                    "    {:>4.1} s  at {:6.2} {:5.2} {:6.2}  dist {:5.2}  face {:+5.2}  speed {:4.2}  act {:<12} legs {} soft {:.2}",
                    k as f64 / 120.0,
                    m.pos.x,
                    m.pos.y,
                    m.pos.z,
                    dist,
                    face,
                    m.speed,
                    now.map_or("-".to_string(), |(k, p)| format!("{k}/{p}")),
                    m.legs,
                    m.soft,
                );
            }
        }
        let m = &s.monster;
        let from = (m.pos - m0).set_y(0.0).length();
        println!(
            "    moves {acts:?} | events {events:?} | nearest {nearest:.2} m | lowest hull {low:.2} | most tilt {:.2} rad | moved {from:.2} m from its start | alive {}",
            s.log.tilt, m.alive
        );
        if bad_num {
            bad.push(format!("{foe}: position not finite"));
            continue;
        }
        if !m.alive {
            bad.push(format!("{foe}: died"));
        }
        if s.log.toppled > 0 || s.log.tilt > 0.9 {
            bad.push(format!(
                "{foe}: fell over against a still target (toppled {}, tilt {:.2})",
                s.log.toppled, s.log.tilt
            ));
        }
        if foe == "any" {
            if nearest > 5.0 {
                bad.push(format!("any: never came within 5 m (nearest {nearest:.2})"));
            }
            if acts.values().sum::<u32>() < 2 {
                bad.push(format!("any: fewer than 2 attacks ({acts:?})"));
            }
        } else if from > 1.0 || !acts.is_empty() {
            bad.push(format!("none: moved {from:.2} m or attacked ({acts:?})"));
        }
    }
    if let Err(why) = down_and_up() {
        bad.push(why);
    }
    if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
}

/// Knocked over (daze past 1.9 x poise): does it get up again? Then killed: does it fall apart without blowing up? Then
/// a new one (respawn_monster): does it stand up where it should, with the same parts as a fresh one?
fn down_and_up() -> Result<(), String> {
    let mut s = Sim::new(Cfg {
        foe: "none".into(),
        ..Cfg::default()
    });
    let fresh = s.parts.len();
    for _ in 0..120 {
        s.step();
    }
    s.monster.daze = 2.0 * s.cfg.poise;
    let mut downed = 0.0;
    let mut low: f64 = f64::INFINITY;
    let mut up_again = None;
    for k in 1..=120 * 8 {
        s.step();
        let m = &s.monster;
        if m.down > 0.0 {
            downed += 1.0 / 120.0;
        }
        low = low.min(m.pos.y);
        if up_again.is_none() && downed > 0.0 && m.down <= 0.0 && m.pos.y > 3.0 {
            up_again = Some(k as f64 / 120.0);
        }
    }
    let m = &s.monster;
    println!(
        "  knocked down: toppled {} | down for {downed:.2} s | hull as low as {low:.2} m | standing again after {} | hull now {:.2} m, soft {:.2}",
        s.log.toppled,
        up_again.map_or("never".to_string(), |t| format!("{t:.2} s")),
        m.pos.y,
        m.soft,
    );
    if s.log.toppled != 1 || up_again.is_none() {
        return Err(format!(
            "knocked down {} times, standing again: {up_again:?}",
            s.log.toppled
        ));
    }
    s.kill_monster();
    for _ in 0..120 * 3 {
        s.step();
    }
    let mut worst: f64 = 0.0;
    for (_, p) in s.parts.iter() {
        if !(p.p.x.is_finite() && p.p.y.is_finite() && p.p.z.is_finite()) {
            return Err(format!("killed: part {} not finite", p.id));
        }
        worst = worst.max(p.p.length());
    }
    println!(
        "  killed: alive {} | events down {} | farthest part {worst:.1} m from the middle",
        s.monster.alive, s.log.down
    );
    s.events.clear();
    s.respawn_monster();
    let arrived = s.events.iter().filter(|e| e.kind == "arrive").count();
    for _ in 0..120 * 3 {
        s.step();
    }
    let m = &s.monster;
    let fpos = s.f().pos;
    println!(
        "  respawned: alive {} | arrive events {arrived} | at {:.2} {:.2} {:.2}, {:.1} m from the fighter | parts {} (fresh {fresh})",
        m.alive,
        m.pos.x,
        m.pos.y,
        m.pos.z,
        (fpos - m.pos.set_y(0.0)).length(),
        s.parts.len(),
    );
    if !m.alive || arrived != 1 || m.pos.y < 3.0 || s.parts.len() != fresh {
        return Err("respawn: not standing, or not the parts of a fresh giant".into());
    }
    Ok(())
}
