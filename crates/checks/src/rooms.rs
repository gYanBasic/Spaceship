//! The ship's rooms (map: 'ship'): where everyone starts, whether the giant and the robots find their way through the
//! doors, whether anything ends up inside a wall or outside the rooms, whether bolts and mines stop at walls, locked
//! doors, guard posts, weapons on machines, the fabricator's robots, and what the rooms cost per step.
//! Ported from tools/checks/rooms.mjs, with its thresholds. SEED=n for other dice (default 1, as the JS).
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use sim::core::{MobId, PartId};
use sim::map::{Box3, Machine};
use sim::math::V3;
use sim::mobs::{Mob, MobHow};
use sim::net::{Mirror, Seen, encode_state};
use sim::{Cfg, Event, Sim};

use crate::systems::fixed;

fn f1(v: f64) -> String {
    fixed(v, 1)
}
fn f2(v: f64) -> String {
    fixed(v, 2)
}

/// fixed dice, so a run can be repeated: SEED=7 cargo run -p checks -- rooms
fn seed() -> u32 {
    std::env::var("SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|&s| s != 0)
        .unwrap_or(1)
}
fn ship(mobs: usize, players: usize, foe: &str, life: Option<f64>) -> Sim {
    let mut cfg = Cfg {
        map: "ship".into(),
        mobs,
        players,
        foe: foe.into(),
        seed: seed(),
        ..Cfg::default()
    };
    if let Some(l) = life {
        cfg.life = l;
    }
    Sim::new(cfg)
}

/// The room a point is in, the doorway, or OUTSIDE.
fn place(s: &Sim, p: V3) -> String {
    let m = s.map.as_ref().unwrap();
    if let Some(r) = m.room_at(p.x, p.z) {
        return m.rooms[r].id.clone();
    }
    if let Some(d) = m.door_at(p.x, p.z) {
        return format!("door {}", m.doors[d].id);
    }
    "OUTSIDE".into()
}
/// Every fighter stands still, looking north.
fn idle(s: &mut Sim) {
    for i in 0..s.crew.len() {
        s.bind(i);
        let at = s.crew[i].f.pos + V3::new(0.0, 0.0, -3.0);
        s.steer(V3::ZERO, at, false, false, None, None);
    }
    let me = s.me;
    s.bind(me);
}
/// Inside a wall, a machine or a shut door, or out of every room and doorway (a body may touch a wall, not be in it).
fn inside(s: &Sim, p: V3) -> bool {
    let m = s.map.as_ref().unwrap();
    m.solids
        .iter()
        .any(|b: &Box3| p.x > b.x0 + 0.05 && p.x < b.x1 - 0.05 && p.z > b.z0 + 0.05 && p.z < b.z1 - 0.05)
        || (m.room_at(p.x, p.z).is_none() && m.door_at(p.x, p.z).is_none())
}
/// The robots in the list (JS sim.mobs), living or not.
fn mobs(s: &Sim) -> Vec<&Mob> {
    s.mobs.live.iter().map(|&id| s.mobs.get(id)).collect()
}
fn mob_ids(s: &Sim) -> Vec<MobId> {
    s.mobs.live.clone()
}
/// The events so far, taken.
fn drain(s: &mut Sim) -> Vec<Event> {
    std::mem::take(&mut s.events)
}
/// Distinct values, in the order they first appear (JS [...new Set(list)]).
fn uniq(list: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in list {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

/// Where the bound fighter's beam ends (JS `F.beam.b`). None means "no beam".
fn beam_end(s: &Sim) -> Option<V3> {
    s.f().beam.as_ref().map(|b| b.b)
}
/// JS `r.killMob(z, { kind: 'blunt', at: z.pos.clone().setY(1), dir: new V3(0, 0, 1) })`.
fn kill_mob(s: &mut Sim, id: MobId) {
    let at = s.mobs.get(id).pos.set_y(1.0);
    s.kill_mob(id, MobHow::new("blunt", at, V3::new(0.0, 0.0, 1.0), 0.0));
}

pub fn run() -> Result<(), String> {
    let mut bad: Vec<String> = Vec::new();
    let mut fail = |msg: &str| {
        println!("  FAIL {msg}");
        bad.push(msg.to_string());
    };

    // ---- 1. starts, and the giant and the robots coming to the fighters
    for players in [1, 2] {
        let mut s = ship(6, players, "any", Some(99999.0));
        println!("\n{players} fighter(s): start");
        for c in &s.crew {
            println!(
                "  fighter {} at {}, {} in {}",
                c.i,
                f1(c.f.pos.x),
                f1(c.f.pos.z),
                place(&s, c.f.pos)
            );
            if place(&s, c.f.pos) != "fab_bay" {
                fail("fighter does not start in the bay");
            }
        }
        println!(
            "  giant at {}, {} in {}",
            f1(s.monster.pos.x),
            f1(s.monster.pos.z),
            place(&s, s.monster.pos)
        );
        let map = s.map.as_ref().unwrap();
        let posts: Vec<V3> = map.guards.iter().map(|g| V3::new(g.x, 0.0, g.z)).collect();
        let spots: Vec<V3> = map
            .rooms
            .iter()
            .flat_map(|r| r.robots.iter())
            .map(|p| V3::new(p.x, 0.0, p.z))
            .collect();
        let from_map =
            |p: V3| spots.iter().any(|q| q.distance_to(p) < 2.0) || posts.iter().any(|q| q.distance_to(p) < 2.2);
        let born: Vec<V3> = mobs(&s).iter().map(|z| z.pos).collect();
        println!(
            "  robots: {} ({} guards) in {}",
            mobs(&s).len(),
            mobs(&s).iter().filter(|z| z.guard.is_some()).count(),
            uniq(born.iter().map(|&p| place(&s, p)).collect()).join(", ")
        );
        if !born.iter().all(|&p| from_map(p)) {
            fail("a robot started away from the map spots");
        }
        let mut giant_at = -1.0;
        let mut first = -1.0;
        let mut ms = 0.0;
        let mut out = 0;
        let mut worst = String::new();
        let mut spawned = 0;
        let mut strays = 0;
        let mut chamber = 0;
        let mut arrived: BTreeSet<u32> = BTreeSet::new();
        let mut stay: BTreeMap<PartId, u32> = BTreeMap::new();
        let t_end = 120;
        let mut brief = 0;
        for k in 0..120 * t_end {
            idle(&mut s);
            let t0 = Instant::now();
            s.step();
            ms += t0.elapsed().as_secs_f64() * 1000.0;
            for e in drain(&mut s) {
                if e.kind == "zarrive" && k > 0 {
                    spawned += 1;
                    if !e.v3("p").is_some_and(from_map) {
                        strays += 1;
                    }
                }
            }
            let near = |s: &Sim, p: V3| {
                s.crew
                    .iter()
                    .map(|c| (c.f.pos.x - p.x).hypot(c.f.pos.z - p.z))
                    .fold(f64::INFINITY, f64::min)
            };
            if giant_at < 0.0 && near(&s, s.monster.pos) < 7.0 {
                giant_at = s.time;
            }
            for z in mobs(&s) {
                if z.alive && z.guard.is_none() && near(&s, z.pos) < 2.5 && !arrived.contains(&z.id) {
                    arrived.insert(z.id);
                    if first < 0.0 {
                        first = s.time;
                    }
                }
            }
            if k % 30 != 0 {
                continue;
            }
            // nothing standing inside a wall or outside the rooms; no robot in the locked chamber or cage
            let mut bodies: Vec<(&str, V3)> = s.crew.iter().filter(|c| c.f.up).map(|c| ("fighter", c.f.pos)).collect();
            bodies.push(("giant", s.monster.pos));
            bodies.extend(mobs(&s).iter().filter(|z| z.alive && !z.rag).map(|z| ("robot", z.pos)));
            for (n, p) in bodies {
                if inside(&s, p) {
                    out += 1;
                    worst = format!("{n} at {}, {} ({})", f1(p.x), f1(p.z), place(&s, p));
                }
                let m = s.map.as_ref().unwrap();
                if let Some(r) = m.room_at(p.x, p.z)
                    && (m.rooms[r].id == "reactor_chamber" || m.rooms[r].id == "gravity_cage")
                {
                    chamber += 1;
                }
            }
            for (id, p) in s.parts.iter() {
                let (Some(_), Some(col)) = (p.rb, p.col) else { continue };
                let g = s.world.colliders[col].collision_groups();
                if p.attached || (g.memberships.bits() == 0 && g.filter.bits() == 0) {
                    continue; // the dead sink through the floor on purpose
                }
                let c = p.world(V3::from_array(p.b.mid));
                if inside(&s, c) || c.y < -0.5 {
                    let n = stay.get(&id).copied().unwrap_or(0) + 1;
                    stay.insert(id, n);
                    brief += 1;
                    if n == 4 {
                        out += 1; // pressed in for a second: stuck, not just squeezed for a moment
                        let who = match p.owner {
                            sim::core::Owner::Z => "robot",
                            sim::core::Owner::M => "giant",
                            sim::core::Owner::F => "fighter",
                            _ => "loose",
                        };
                        worst = format!("{who} piece ({}) at {}, {}, {}", p.role, f1(c.x), f1(c.y), f1(c.z));
                    }
                } else {
                    stay.remove(&id);
                }
            }
        }
        let mobs_in: Vec<String> = mobs(&s).iter().filter(|z| z.alive).map(|z| place(&s, z.pos)).collect();
        let when = |t: f64| {
            if t < 0.0 {
                "never".to_string()
            } else {
                format!("{} s", f1(t))
            }
        };
        println!(
            "  giant within 7 m of a fighter after {} (it walks in from the reactor room)",
            when(giant_at)
        );
        println!(
            "  robots within 2.5 m of a fighter: first after {}, {} in all within {t_end} s",
            when(first),
            arrived.len()
        );
        println!(
            "  robots now in: {}; {spawned} came in later, {strays} away from the map spots",
            uniq(mobs_in).join(", ")
        );
        println!(
            "  bodies or pieces stuck inside walls or outside rooms: {out}{}; pieces squeezed into a wall for a moment: \
             {brief}; bodies in a locked room: {chamber}",
            if out > 0 {
                format!(" (last: {worst})")
            } else {
                String::new()
            }
        );
        println!("  step {} ms", f2(ms / (120 * t_end) as f64));
        if !(0.0..=30.0).contains(&giant_at) {
            fail("the giant did not reach the fighters in 30 s");
        }
        if !(0.0..=90.0).contains(&first) {
            fail("no robot reached the fighters in 90 s");
        }
        if out > 0 {
            fail("something ended up inside a wall or outside the rooms");
        }
        if strays > 0 {
            fail("a robot came in away from the map spots");
        }
        if chamber > 0 {
            fail("a robot or the giant got into a locked room");
        }
    }

    // ---- 2. bolts and mines stop at walls
    {
        let mut s = Sim::new(Cfg {
            map: "ship".into(),
            mobs: 0,
            foe: "none".into(),
            arm: Some("gun".into()),
            seed: seed(),
            ..Cfg::default()
        });
        s.equip("gun");
        let wall_x = {
            let m = s.map.as_ref().unwrap();
            m.rooms.iter().find(|r| r.id == "fab_bay").unwrap().x0 // the bay's west wall, inner face
        };
        let west = V3::new(-30.0, 1.2, 0.0);
        let mut scorch: Option<V3> = None;
        let mut far = 0.0f64;
        for k in 0..240 {
            s.steer(V3::ZERO, west, false, false, None, Some(west));
            if k % 30 == 0 {
                s.use_skill("attack");
            }
            s.step();
            for b in &s.arms.bolts {
                far = far.min(b.p.x);
            }
            for e in drain(&mut s) {
                if e.kind == "scorch"
                    && e.flag("ground") == Some(true)
                    && let Some(p) = e.v3("p")
                    && p.y.abs() > 0.2
                {
                    scorch = Some(p);
                }
            }
        }
        println!(
            "\nbolts fired west: farthest bolt x {}, wall face at {}; scorch on the wall at {}",
            f2(far),
            sim::systems::js_num(wall_x),
            scorch.map_or("none".into(), |p| format!("{}, {}", f2(p.x), f2(p.y)))
        );
        if scorch.is_none() || far < wall_x - 0.6 {
            fail("a bolt went through the wall");
        }
        // a beam
        s.reset();
        s.equip("gun");
        let mut beam: Option<V3> = None;
        for k in 0..240 {
            s.steer(V3::ZERO, west, false, k < 90, None, Some(west)); // hold E to load, then let go
            if k == 2 {
                s.use_skill("bash");
            }
            s.step();
            s.events.clear();
            if let Some(b) = beam_end(&s) {
                beam = Some(b);
            }
        }
        println!("beam west: ends at x {}", beam.map_or("no beam".into(), |b| f2(b.x)));
        if beam.is_none_or(|b| b.x < wall_x - 0.6) {
            fail("the beam went through the wall");
        }
        // lightning charges thrown at a spot behind the wall
        s.reset();
        s.equip("mines");
        let mut stuck: Vec<(String, V3)> = Vec::new();
        for k in 0..360 {
            let aim = V3::new(-16.0, 0.0, 0.0);
            s.steer(V3::ZERO, aim, false, false, None, Some(aim));
            if k % 90 == 0 {
                s.use_skill("attack");
            }
            s.step();
            for e in drain(&mut s) {
                if e.kind == "stick" {
                    stuck.push((e.text("what").unwrap_or("").to_string(), e.v3("p").unwrap_or_default()));
                }
            }
            for m in &s.charges.list {
                if m.p.x < wall_x - 1.05 {
                    fail("a charge flew through the wall");
                }
            }
        }
        let said: Vec<String> = stuck
            .iter()
            .map(|(w, p)| format!("{w} at {}, {}", f2(p.x), f2(p.y)))
            .collect();
        println!(
            "charges thrown over the west wall: {}",
            if said.is_empty() {
                "none stuck".into()
            } else {
                said.join("; ")
            }
        );
        if !stuck.iter().any(|(w, _)| w == "wall") {
            fail("no charge stuck to the wall");
        }
    }

    // ---- 3. locked doors: shut while the machine that holds them works, open when it stops or when it is forced
    {
        let mut s = ship(0, 1, "none", None);
        let a = V3::new(2.0, 0.0, -16.0);
        let b = V3::new(-9.0, 0.0, -18.0);
        let run = |s: &mut Sim, n: usize| {
            for _ in 0..n {
                s.step();
            }
            s.events.clear();
        };
        let door = |s: &Sim| s.map.as_ref().unwrap().door("chamber_door").unwrap().clone();
        let locked: Vec<String> = s
            .map
            .as_ref()
            .unwrap()
            .doors
            .iter()
            .filter_map(|d| {
                d.lock
                    .as_ref()
                    .map(|l| format!("{} ({{\"kind\":\"{}\",\"node\":\"{}\"}})", d.id, l.kind, l.node))
            })
            .collect();
        println!("\nlocked doors: {}", locked.join(", "));
        run(&mut s, 30);
        let lock_key = ["lock_chamber".to_string()];
        let (shut, keyed, ray) = {
            let m = s.map.as_ref().unwrap();
            (
                m.route(a, b, 0.45, None),
                m.route(a, b, 0.45, Some(&lock_key)),
                m.ray(V3::new(-3.0, 1.0, -18.0), V3::new(-1.0, 0.0, 0.0), 6.0),
            )
        };
        println!(
            "  to the chamber while its lock works: stuck {}, next {}, {}",
            shut.stuck,
            f1(shut.p.x),
            f1(shut.p.z)
        );
        println!(
            "  routed as if the lock were off: stuck {}, next {}, {}",
            keyed.stuck,
            f1(keyed.p.x),
            f1(keyed.p.z)
        );
        println!(
            "  a line at the shut door stops at x {}",
            ray.map_or("nothing".into(), |r| f2(r.p.x))
        );
        if !shut.stuck || keyed.stuck || ray.is_none_or(|r| r.p.x < door(&s).rect[2] - 0.01) {
            fail("a locked door does not hold");
        }
        if let Some(sy) = &mut s.systems {
            sy.set("lock_chamber", "on", 0.0); // the lock stops working (as if broken or cut off)
        }
        run(&mut s, 30);
        let (open, ray2) = {
            let m = s.map.as_ref().unwrap();
            (
                m.route(a, b, 0.45, None),
                m.ray(V3::new(-3.0, 1.0, -18.0), V3::new(-1.0, 0.0, 0.0), 6.0),
            )
        };
        println!(
            "  lock switched off: door locked {}; stuck {}, next {}, {}; the line now stops at x {}",
            door(&s).locked,
            open.stuck,
            f1(open.p.x),
            f1(open.p.z),
            ray2.map_or("nothing".into(), |r| f2(r.p.x))
        );
        if door(&s).locked || open.stuck || ray2.is_some_and(|r| r.p.x > door(&s).rect[0]) {
            fail("the door stayed shut without its lock");
        }
        // a fighter walks into the chamber through the open door, and is kept out once the lock works again
        let walk = |s: &mut Sim, to: V3, n: usize| {
            for _ in 0..n {
                let pos = s.f().pos;
                let w = (s.route(pos, to, 0.4, None) - pos).set_y(0.0);
                s.steer(
                    if w.length() > 0.3 { w.normalize() } else { V3::ZERO },
                    to,
                    false,
                    false,
                    None,
                    None,
                );
                s.step();
            }
            s.events.clear();
            place(s, s.f().pos)
        };
        println!("  fighter walks to the chamber: ends in {}", walk(&mut s, b, 120 * 25));
        if place(&s, s.f().pos) != "reactor_chamber" {
            fail("the fighter could not walk through an open door");
        }
        walk(&mut s, V3::new(2.0, 0.0, -16.0), 120 * 8);
        if let Some(sy) = &mut s.systems {
            sy.set("lock_chamber", "on", 1.0);
        }
        run(&mut s, 30);
        let was = door(&s).locked;
        println!(
            "  fighter out, lock on: door locked {was}; fighter tries: ends in {}",
            walk(&mut s, b, 120 * 10)
        );
        if !door(&s).locked || place(&s, s.f().pos) == "reactor_chamber" {
            fail("the door did not shut again, or the fighter walked through");
        }
        // forcing: the door itself has health and armour
        let at = door(&s).at;
        let mut light = Vec::new();
        for _ in 0..3 {
            s.hit_machine("chamber_door", 3.0, at, "blow");
            light.push(s.systems.as_ref().unwrap().last_hit.dealt);
        }
        let mut hits = 0;
        let broken = |s: &Sim| s.systems.as_ref().unwrap().node("chamber_door").unwrap().broken;
        while !broken(&s) && hits < 200 {
            s.hit_machine("chamber_door", 12.0, at, "blow");
            hits += 1;
        }
        run(&mut s, 30);
        println!(
            "  forcing the door: chops do {}; slams (12) break it in {hits} blows; door locked {}",
            light
                .iter()
                .map(|&d| sim::systems::js_num(d))
                .collect::<Vec<_>>()
                .join(", "),
            door(&s).locked
        );
        if light.iter().any(|&d| d > 0.0) || hits >= 200 || door(&s).locked {
            fail("the door cannot be forced, or light blows get through");
        }
    }

    // ---- 3b. weapons on machines, and the fabricator's robots
    {
        let mut s = ship(0, 1, "none", None);
        let fab = s.machines.iter().find(|m| m.id == "fabricator").unwrap().clone();
        let aim = fab.p.set_y(1.2);
        let shoot = |s: &mut Sim, arm: &str, n: usize, every: usize, fire: &str| -> Vec<Event> {
            s.reset();
            s.equip(arm);
            let mut got = Vec::new();
            for k in 0..n {
                s.steer(V3::ZERO, aim, false, false, None, Some(aim));
                if k % every == 0 {
                    s.use_skill(fire);
                }
                s.step();
                got.extend(drain(s).into_iter().filter(|e| e.kind == "machine"));
            }
            got
        };
        let bolts = shoot(&mut s, "gun", 240, 30, "attack");
        let zaps = shoot(&mut s, "mines", 480, 120, "attack");
        let dealt = |e: &Event| e.num("dealt").unwrap_or(0.0);
        println!(
            "\nfabricator (armour 2) from {}, {}: bolts {} hits, {} stopped by armour; lightning {} strikes, dealt {}",
            f1(s.f().pos.x),
            f1(s.f().pos.z),
            bolts.len(),
            bolts.iter().filter(|e| e.flag("armor") == Some(true)).count(),
            zaps.len(),
            zaps.iter().map(|e| f1(dealt(e))).collect::<Vec<_>>().join(", ")
        );
        if bolts.is_empty() || bolts.iter().any(|e| dealt(e) > 0.0) {
            fail("bolts did not reach the fabricator, or got through its armour");
        }
        if !zaps.iter().any(|e| dealt(e) > 0.0) {
            fail("lightning did no harm to the fabricator");
        }
        // melee: walk up to the fabricator and swing
        s.reset();
        s.equip("sword");
        let front = fab.p + V3::new(0.0, 0.0, fab.bx.z1 - fab.p.z + 1.1);
        for _ in 0..120 * 6 {
            let pos = s.f().pos;
            let w = (s.route(pos, front, 0.4, None) - pos).set_y(0.0);
            s.steer(
                if w.length() > 0.2 { w.normalize() } else { V3::ZERO },
                aim,
                false,
                false,
                None,
                None,
            );
            s.step();
        }
        s.events.clear();
        let mut cuts = Vec::new();
        for k in 0..120 * 6 {
            s.steer(V3::ZERO, aim, false, false, None, Some(aim));
            if k % 120 == 0 {
                s.use_skill("attack");
            }
            s.step();
            cuts.extend(drain(&mut s).into_iter().filter(|e| e.kind == "machine"));
        }
        println!(
            "sword at the fabricator from {}, {}: {} hits ({}); health {}%",
            f1(s.f().pos.x),
            f1(s.f().pos.z),
            cuts.len(),
            cuts.iter()
                .map(|e| format!("{} {}", e.text("how").unwrap_or(""), f1(dealt(e))))
                .collect::<Vec<_>>()
                .join(", "),
            f1(s.systems.as_ref().unwrap().node("fabricator").unwrap().health * 100.0)
        );
        if !cuts.iter().any(|e| dealt(e) > 0.0) {
            fail("sword swings do not hurt a machine");
        }
        // robots: in the ship they come out of the fabricator, not from thin air
        let mut r = ship(3, 1, "none", None);
        let mut out = 0;
        let mut starved = false;
        for k in 0..120 * 60 {
            if k % 240 == 0 {
                for id in mob_ids(&r) {
                    let z = r.mobs.get(id);
                    if z.alive && z.guard.is_none() {
                        kill_mob(&mut r, id);
                    }
                }
            }
            idle(&mut r);
            r.step();
            for e in drain(&mut r) {
                if e.kind == "sys" && e.text("what") == Some("robot_out") {
                    out += 1;
                }
                if e.kind == "sys" && e.text("what") == Some("starved") {
                    starved = true;
                }
            }
        }
        let sy = r.systems.as_ref().unwrap();
        println!(
            "fabricator: {out} robots walked out in 60 s while the others were killed every 2 s; ran out of scrap: \
             {starved}; scrap left {}, pile {}",
            f1(sy.node("fabricator").unwrap().scrap.unwrap_or(0.0)),
            f1(sy.node("scrap_hold").unwrap().scrap.unwrap_or(0.0))
        );
        if out < 3 {
            fail("the fabricator does not send robots out");
        }
    }

    // ---- 4. a shared game: the page's mirror builds the same rooms from the map's name, and follows which doors are
    // shut
    {
        let mut s = ship(2, 2, "any", None);
        let mut seen = Seen::new();
        let mut m = Mirror::new();
        let mut send = |s: &mut Sim, m: &mut Mirror| m.apply(&encode_state(s, 1, &mut seen, &[]));
        for _ in 0..40 {
            s.step();
        }
        send(&mut s, &mut m)?;
        let ids = |list: &[Machine]| list.iter().map(|x| x.id.clone()).collect::<Vec<_>>().join(",");
        let sm = s.map.as_ref().unwrap();
        let same = m.map.as_ref().is_some_and(|mm| {
            mm.walls.len() == sm.walls.len()
                && ids(&m.machines) == ids(&s.machines)
                && mm.doors.iter().zip(&sm.doors).all(|(a, b)| a.locked == b.locked)
        });
        // the cage door is held by the breaker's power
        s.systems.as_mut().unwrap().set("breaker", "on", 0.0);
        for _ in 0..40 {
            s.step();
        }
        send(&mut s, &mut m)?;
        let open = m
            .map
            .as_ref()
            .and_then(|mm| mm.door("cage_door"))
            .is_some_and(|d| !d.locked);
        let sys_same = m.systems.as_ref().map(|sy| sy.snapshot().to_json())
            == s.systems.as_ref().map(|sy| sy.snapshot().to_json());
        println!(
            "\nmirror: map {}, {} wall boxes, {} machines, same as the host: {same}; cage door opened on the page: \
             {open}; systems the same: {sys_same}",
            m.map.as_ref().map_or("none", |mm| mm.name.as_str()),
            m.map.as_ref().map_or(0, |mm| mm.walls.len()),
            m.machines.len()
        );
        if !same || !open || !sys_same {
            fail("the mirror does not build the same rooms or systems");
        }
    }

    // ---- 5. cost per step: the same fight in the arena and in the ship
    for map in ["arena", "ship"] {
        let mut s = Sim::new(Cfg {
            map: map.into(),
            mobs: 6,
            life: 99999.0,
            seed: seed(),
            ..Cfg::default()
        });
        let mut ms = 0.0;
        for _ in 0..120 * 30 {
            idle(&mut s);
            let t0 = Instant::now();
            s.step();
            ms += t0.elapsed().as_secs_f64() * 1000.0;
            s.events.clear();
        }
        println!("\nstep time, {map}, 6 robots, 30 s: {} ms", f2(ms / 3600.0));
    }
    println!(
        "{}",
        if bad.is_empty() {
            "\nall rooms checks passed".to_string()
        } else {
            format!("\n{} FAILED", bad.len())
        }
    );
    if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
}
