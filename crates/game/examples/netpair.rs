//! A host and a player in one process, over UDP on localhost, with no window: the proof that the shared game works.
//! The host runs the fight (two fighters, six robots, the arena by default) and plays crew member 0; the player joins
//! with the game's own input module and its scripted player (play::input `Script`, the `--bot` of main.rs): it takes
//! the gun, walks at the giant and shoots it (as tools/netplay.mjs's bot did). At the end the host stops and its last
//! state arrives. Then:
//! - the player's mirror must hold the same parts, places and cubes as the host's sim;
//! - what the player's view would draw (play::view::sync `from_mirror`, the `Seen` the whole view reads) must match
//!   what the host's view draws (`from_sim`), within the wire's quantisation;
//! - what the player holds down (`NetInput::intent`) must be what the host's `Game::held` has for crew member 1, and
//!   its presses and commands must have reached the host's fight (the gun, the bolts it fired, the walk).
//!   cargo run -p game --example netpair [seconds] [arena|ship|hall]
use std::collections::HashMap;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use game::net::{HostAt, NetInput, NetMode, NetPlugin, Shared};
use game::play::input::{InputPlugin, Script};
use game::play::view::sync::{Memory, Seen, from_mirror, from_sim};
use game::play::{Game, Play};
use sim::Cfg;
use sim::core::PartId;
use sim::net::by_id;

/// Whether the host's sim steps this frame (the example steps once per update, at 120 updates a second).
#[derive(Resource)]
struct Stepping(bool);

/// What the host saw of the player's fighter: the most bolts it had flying at once, how far it walked, and whether
/// the player ever asked it to walk.
#[derive(Resource, Default)]
struct Watch {
    bolts: usize,
    start: Option<sim::math::V3>,
    walked: f64,
    wished: bool,
}

/// The host's fixed step: every fighter's held input, then one step (play::step, one step per update).
fn step(mut game: ResMut<Game>, on: Res<Stepping>, mut watch: ResMut<Watch>) {
    if !on.0 {
        return;
    }
    let g = &mut *game;
    g.events.clear();
    // the host's own player walks at the giant and swings now and then
    let mpos = g.sim.monster.pos;
    let to = (mpos - g.sim.crew[g.me].f.pos).set_y(0.0);
    g.held[g.me].wish = if to.length() > 3.2 {
        to.normalize()
    } else {
        sim::math::V3::ZERO
    };
    g.held[g.me].aim = mpos.set_y(0.6);
    g.held[g.me].lmb = g.sim.tick % 90 < 4;
    for c in 0..g.sim.crew.len() {
        g.sim.bind(c);
        g.drivers[c].steer(&mut g.sim, &g.held[c]);
    }
    g.sim.bind(g.me);
    g.sim.step();
    g.events.append(&mut g.sim.events);
    let start = *watch.start.get_or_insert(g.sim.crew[1].f.pos);
    watch.walked = watch.walked.max(start.distance_to(g.sim.crew[1].f.pos));
    watch.wished |= g.held[1].wish.length() > 0.5;
    watch.bolts = watch.bolts.max(g.sim.arms.bolts.iter().filter(|b| b.by == 1).count());
}

/// The sizes of the messages as they came.
#[derive(Resource, Default)]
struct Sizes(Vec<usize>);
fn sizes(shared: Res<Shared>, mut s: ResMut<Sizes>) {
    s.0.extend_from_slice(&shared.came);
}

/// How far apart two views of the fight are: every difference past the wire's steps is a complaint.
struct Diff {
    bad: Vec<String>,
    worst_part: f32,
    worst_turn: f32,
}
impl Diff {
    fn check(&mut self, ok: bool, what: impl FnOnce() -> String) {
        if !ok {
            self.bad.push(what());
        }
    }
}

/// Positions travel at 1/400 m, so a part may be 1.25 mm off on each axis; the head's numbers at 4 decimals.
const PART: f32 = 2.5e-3;
const HEAD: f32 = 2e-4;
/// rotations travel at 1/32767 a component (the parts) or to 4 decimals (the head)
const TURN: f32 = 2e-4;

/// How far apart two rotations are, by their largest component (q and -q are the same turn). Not by angle: acos near
/// 1 in f32 is too coarse for turns this small.
fn turn_off(a: Quat, b: Quat) -> f32 {
    let (a, b) = (Vec4::from(a), Vec4::from(b));
    (a - b).abs().max_element().min((a + b).abs().max_element())
}

fn compare(host: &Seen, player: &Seen, wire: &HashMap<u32, u32>, robot: &HashMap<u32, u32>) -> Diff {
    let mut d = Diff {
        bad: Vec::new(),
        worst_part: 0.0,
        worst_turn: 0.0,
    };
    d.check(host.map == player.map, || format!("map {} vs {}", host.map, player.map));
    d.check((host.heat - player.heat).abs() < 1e-4, || "heat".into());
    d.check(player.me == 1, || format!("player plays {}", player.me));
    // the parts, by their id on the wire
    let theirs: HashMap<u32, _> = player.parts.iter().map(|p| (p.key, p)).collect();
    d.check(host.parts.len() == player.parts.len(), || {
        format!("parts {} vs {}", host.parts.len(), player.parts.len())
    });
    for p in &host.parts {
        let id = wire[&p.key];
        let Some(q) = theirs.get(&id) else {
            d.bad.push(format!("part {id} missing"));
            continue;
        };
        let off = p.p.distance(q.p);
        let turn = turn_off(p.q, q.q);
        d.worst_part = d.worst_part.max(off);
        d.worst_turn = d.worst_turn.max(turn);
        d.check(off < PART, || format!("part {id} {off} m off"));
        d.check(turn < TURN, || format!("part {id} turned {turn} rad off"));
        d.check(p.owner == q.owner && p.whole == q.whole, || {
            format!("part {id} owner or whole")
        });
        d.check(p.mob.map(|z| robot[&z]) == q.mob, || format!("part {id} robot"));
    }
    let fresh: HashMap<u32, usize> = player.fresh.iter().map(|f| (f.key, f.grid.count)).collect();
    for f in &host.fresh {
        let id = wire[&f.key];
        d.check(fresh.get(&id) == Some(&f.grid.count), || format!("cubes of part {id}"));
    }
    // the fighters
    d.check(host.crew.len() == player.crew.len(), || "crew".into());
    let frame = |f: &game::play::view::sync::Frame| {
        [f.head, f.torso, f.uarm[0], f.uarm[1], f.farm[0], f.farm[1]].map(|k| k.map(|k| wire[&k]))
    };
    for (a, b) in host.crew.iter().zip(&player.crew) {
        let i = a.i;
        d.check(a.i == b.i && a.arm == b.arm && a.mode == b.mode, || {
            format!("fighter {i} arm or mode")
        });
        d.check(a.pos.distance(b.pos) < HEAD, || {
            format!("fighter {i} at {} vs {}", a.pos, b.pos)
        });
        d.check((a.gy - b.gy).abs() < 1e-4 && (a.air - b.air).abs() < 1e-4, || {
            format!("fighter {i} ground")
        });
        d.check(a.wp.distance(b.wp) < HEAD && turn_off(a.wq, b.wq) < TURN, || {
            format!("fighter {i} weapon at {} {} vs {} {}", a.wp, a.wq, b.wp, b.wq)
        });
        d.check(
            a.blade[0].distance(b.blade[0]) < 1e-3 && a.blade[1].distance(b.blade[1]) < 1e-3,
            || format!("fighter {i} blade"),
        );
        d.check(a.striking == b.striking && a.alert == b.alert && a.up == b.up, || {
            format!("fighter {i} flags")
        });
        d.check(
            a.shield.p.distance(b.shield.p) < HEAD && a.shield.up == b.shield.up,
            || format!("fighter {i} shield"),
        );
        d.check(a.beam.is_some() == b.beam.is_some(), || format!("fighter {i} beam"));
        d.check(frame(&a.frame) == frame_ids(&b.frame), || format!("fighter {i} frame"));
    }
    d.check(host.giant.alive == player.giant.alive, || "giant alive".into());
    d.check(host.giant.at.distance(player.giant.at) < PART, || {
        format!("giant at {} vs {}", host.giant.at, player.giant.at)
    });
    d.check(host.see_giant == player.see_giant, || "giant seen".into());
    d.check(host.mobs.len() == player.mobs.len(), || {
        format!("robots {} vs {}", host.mobs.len(), player.mobs.len())
    });
    for (a, b) in host.mobs.iter().zip(&player.mobs) {
        d.check(a.alive == b.alive && (a.eye - b.eye).abs() < 1e-3, || "robot".into());
        d.check(frame(&a.frame) == frame_ids(&b.frame), || "robot frame".into());
    }
    d.check(host.bolts.len() == player.bolts.len(), || "bolts".into());
    for (a, b) in host.bolts.iter().zip(&player.bolts) {
        d.check(a.p.distance(b.p) < HEAD && a.by == b.by, || "bolt".into());
    }
    d.check(host.charges.len() == player.charges.len(), || "charges".into());
    for (a, b) in host.charges.iter().zip(&player.charges) {
        d.check(a.p.distance(b.p) < HEAD && a.stuck == b.stuck, || "charge".into());
    }
    d.check(
        host.rack.len() == player.rack.len()
            && host.rack.iter().zip(&player.rack).all(|(a, b)| (a.0 - b.0).abs() < 0.1 && a.1 == b.1),
        || "rack".into(),
    );
    d
}
fn frame_ids(f: &game::play::view::sync::Frame) -> [Option<u32>; 6] {
    [f.head, f.torso, f.uarm[0], f.uarm[1], f.farm[0], f.farm[1]]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let secs: f64 = args.first().and_then(|s| s.parse().ok()).unwrap_or(15.0);
    let map = args.get(1).cloned().unwrap_or_else(|| "arena".into());
    let cfg = Cfg {
        players: 2,
        // the robots still assume ground at y = 0, so none in the places (as main.rs)
        mobs: if map == "hall" || map == "deep" { 0 } else { 6 },
        map: map.clone(),
        ..Cfg::default()
    };

    // ---- the host
    let mut host = App::new();
    host.add_plugins(MinimalPlugins)
        .insert_resource(NetMode::Host { port: 0 })
        .insert_resource(Game::new(cfg))
        .insert_resource(Stepping(true))
        .init_resource::<Watch>()
        .configure_sets(Update, (Play::Input, Play::Step, Play::Sync, Play::Draw).chain())
        .add_systems(Update, step.in_set(Play::Step))
        .add_plugins(NetPlugin);
    host.finish();
    host.cleanup();
    let at = host.world().resource::<HostAt>().0;
    println!("host on {at}, map {map}, {secs} s");

    // ---- the player: its own (paused) game, the input module and its scripted player, as main.rs --join --bot
    let mut player = App::new();
    player
        .add_plugins((MinimalPlugins, bevy::input::InputPlugin))
        .insert_resource(NetMode::Join {
            addr: format!("127.0.0.1:{}", at.port()),
        })
        .insert_resource(Game::new(Cfg::default()))
        .insert_resource(Script::new(Some("gun".into())))
        .init_resource::<Sizes>()
        .configure_sets(Update, (Play::Input, Play::Step, Play::Sync, Play::Draw).chain())
        .add_plugins(NetPlugin)
        .add_plugins(InputPlugin)
        .add_systems(Update, sizes.run_if(resource_exists::<Shared>).in_set(Play::Sync));
    player.finish();
    player.cleanup();

    // ---- play: 120 updates a second, one host step each
    let tick = Duration::from_secs_f64(sim::core::DT);
    let t0 = Instant::now();
    let mut next = t0;
    let mut steps = 0u64;
    let mut wait_until: Option<Instant> = None;
    loop {
        let now = Instant::now();
        let playing = now.duration_since(t0).as_secs_f64() < secs;
        if !playing {
            // stop at a step that sends, then let the last message arrive
            let tick_now = host.world().resource::<Game>().sim.tick;
            let stop = tick_now % game::net::EVERY == 0 && steps > 0;
            if stop && wait_until.is_none() {
                wait_until = Some(now + Duration::from_millis(600));
            }
            host.world_mut().resource_mut::<Stepping>().0 = wait_until.is_none();
            if wait_until.is_some_and(|w| now >= w) {
                break;
            }
        }
        if host.world().resource::<Stepping>().0 {
            steps += 1;
        }
        host.update();
        player.update();
        next += tick;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
    }
    let wall = t0.elapsed().as_secs_f64();
    // what the player holds now, sent in this update, reaches the host in its next
    player.update();
    std::thread::sleep(Duration::from_millis(30));
    host.update();

    // ---- the mirror against the host's sim
    let shared = player.world().resource::<Shared>();
    let b = &player.world().resource::<Sizes>().0;
    let m = &shared.mirror;
    let game = host.world().resource::<Game>();
    let sim = &game.sim;
    let (mut missing, mut off, mut cubes, mut worst) = (0, 0, 0, 0.0f64);
    for (_, p) in sim.parts.iter() {
        let Some(q) = m.part(p.id) else {
            missing += 1;
            continue;
        };
        let d = q.p.distance_to(p.p);
        worst = worst.max(d);
        if d > 3e-3 {
            off += 1;
        }
        if q.grid.count != p.grid.count {
            cubes += 1;
        }
    }
    let crew_ok = m.crew.len() == sim.crew.len()
        && m.crew
            .iter()
            .zip(&sim.crew)
            .all(|(a, c)| a.f.arm == c.f.arm && a.f.pos.distance_to(c.f.pos) < 1e-3);
    println!(
        "host: {steps} steps in {wall:.1} s, sim time {:.2}, parts {}, giant {} {:.0}, player 2's arm {}",
        sim.time,
        sim.parts.len(),
        if sim.monster.alive { "standing" } else { "down" },
        sim.monster.hp,
        sim.crew[1].f.arm
    );
    let first: Vec<String> = b.iter().take(6).map(|s| format!("{s}")).collect();
    let rest = &b[b.len().min(1)..];
    println!(
        "player: me {}, {} messages, {:.1} KB/s, first {:.1} KB, then {:.2} KB on average (biggest {:.1} KB); first sizes \
         [{}]",
        m.me,
        shared.msgs,
        shared.bytes as f64 / wall / 1024.0,
        b.first().copied().unwrap_or(0) as f64 / 1024.0,
        rest.iter().sum::<usize>() as f64 / rest.len().max(1) as f64 / 1024.0,
        rest.iter().copied().max().unwrap_or(0) as f64 / 1024.0,
        first.join(", ")
    );
    println!(
        "mirror: time {:.2}, parts {} (host {}), missing {missing}, off by more than 3 mm {off} (worst {:.2} mm), \
         cubes differ {cubes}, crew the same {crew_ok}, bolts {}, robots listed {}",
        m.t1,
        m.parts.len(),
        sim.parts.len(),
        worst * 1000.0,
        m.bolts.len(),
        m.mobs.len(),
    );
    let mirror_ok = shared.msgs > 0
        && m.parts.len() == sim.parts.len()
        && missing == 0
        && off == 0
        && cubes == 0
        && crew_ok
        && (m.t1 - sim.time).abs() < 1e-4
        && m.me == 1;

    // ---- what each view would draw: the host's at the end of its last step, the player's at the last message
    let mut seen_h = Seen::default();
    from_sim(game, 1.0, 0.0, &mut seen_h, &mut Memory::default());
    let mut mirror = m.clone();
    mirror.at(1.0);
    let mut seen_p = Seen::default();
    from_mirror(&mirror, &[], 0.0, &mut seen_p, &mut Memory::default());
    let wire: HashMap<u32, u32> = sim.parts.iter().map(|(id, p)| (id.0, p.id)).collect();
    let robot: HashMap<u32, u32> = (0..sim.mobs.all.len() as u32)
        .map(|z| (z, sim.mobs.get(sim::core::MobId(z)).id))
        .collect();
    let d = compare(&seen_h, &seen_p, &wire, &robot);
    println!(
        "seen: parts {} (host {}), worst part {:.2} mm and {:.5} a rotation component, fighters {}, robots {}, bolts {}, charges {}, \
         giant {}; differences {}",
        seen_p.parts.len(),
        seen_h.parts.len(),
        d.worst_part * 1000.0,
        d.worst_turn,
        seen_p.crew.len(),
        seen_p.mobs.len(),
        seen_p.bolts.len(),
        seen_p.charges.len(),
        if seen_p.giant.alive { "standing" } else { "down" },
        d.bad.len()
    );
    for b in d.bad.iter().take(8) {
        println!("  {b}");
    }

    // ---- the player's input on the host
    let intent = player.world().resource::<NetInput>().intent.clone();
    let held = &game.held[1];
    let ids = by_id(sim);
    let part = |id: u32| (id != 0).then(|| ids.get(&id).copied()).flatten();
    let v = |a: Option<[f64; 3]>| a.map(sim::math::V3::from_array);
    let close = |a: Option<sim::math::V3>, b: Option<sim::math::V3>| match (a, b) {
        (Some(a), Some(b)) => a.distance_to(b) < 1e-9,
        (None, None) => true,
        _ => false,
    };
    let held_ok = close(v(intent.wish), Some(held.wish))
        && close(v(intent.aim), Some(held.aim))
        && close(v(intent.at), held.at)
        && part(intent.on) == held.on
        && part(intent.mark) == held.mark
        && held.on.is_some()
        && intent.lmb == held.lmb
        && intent.rmb == held.rmb;
    let watch = host.world().resource::<Watch>();
    let walked = watch.walked;
    println!(
        "input: the host holds for player 2 what it sent: {held_ok} (wish {:?}, aim {:?}, on {:?} = part {}); player 2 \
         was asked to walk: {}, walked up to {walked:.1} m, had up to {} bolts flying, holds the {}",
        intent.wish,
        intent.aim,
        held.on.map(|p: PartId| p.0),
        intent.on,
        watch.wished,
        watch.bolts,
        sim.crew[1].f.arm
    );
    let input_ok = held_ok && sim.crew[1].f.arm == "gun" && watch.bolts > 0 && (!watch.wished || walked > 0.5);

    let good = mirror_ok && d.bad.is_empty() && input_ok;
    println!(
        "{}",
        if good {
            "netpair: the mirror, the view and the input match the host"
        } else {
            "netpair: FAILED"
        }
    );
    if !good {
        std::process::exit(1);
    }
}
