//! A host and a player in one process, over UDP on localhost, with no window: the proof that the shared game works.
//! The host runs the fight (two fighters, six robots, the arena by default) and plays crew member 0; the player joins,
//! takes the gun, walks at the giant and shoots it (as tools/netplay.mjs's bot did). At the end the host stops, its
//! last state arrives, and the player's mirror must hold the same parts, places and cubes as the host's sim.
//!   cargo run -p game --example netpair [seconds] [map]
use std::time::{Duration, Instant};

use bevy::prelude::*;
use game::net::{HostAt, NetInput, NetMode, NetPlugin, Shared};
use game::play::{Game, Play};
use sim::Cfg;
use sim::net::Intent;

/// Whether the host's sim steps this frame (the example steps once per update, at 120 updates a second).
#[derive(Resource)]
struct Stepping(bool);

/// The host's fixed step: every fighter's held input, then one step (play::step, one step per update).
fn step(mut game: ResMut<Game>, on: Res<Stepping>) {
    if !on.0 {
        return;
    }
    let g = &mut *game;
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
}
/// What a view would do with the events: take them.
fn drain(mut game: ResMut<Game>) {
    game.sim.events.clear();
}

/// The player: carries the gun, walks toward the giant and shoots it (tools/netplay-run.mjs's bot).
#[derive(Resource, Default)]
struct Bot {
    armed: bool,
    next_fire: f64,
    sizes: Vec<usize>,
}
fn bot(mut input: ResMut<NetInput>, shared: Res<Shared>, mut b: ResMut<Bot>, time: Res<Time<Real>>) {
    let s = &*shared;
    b.sizes.extend_from_slice(&s.came);
    input.own = true;
    let m = &s.mirror;
    if !m.ready {
        return;
    }
    if !b.armed {
        input.cmds.push(("equip".into(), serde_json::json!("gun")));
        b.armed = true;
    }
    let (f, giant) = (m.f(), &m.monster);
    let d = [giant.pos.x - f.pos.x, 0.0, giant.pos.z - f.pos.z];
    let l = d[0].hypot(d[2]);
    let body = if giant.alive { giant.body.unwrap_or(0) } else { 0 };
    input.intent = Intent {
        wish: Some(if l > 7.0 { [d[0] / l, 0.0, d[2] / l] } else { [0.0; 3] }),
        aim: Some([giant.pos.x, 0.6, giant.pos.z]),
        at: Some([giant.pos.x, 1.6, giant.pos.z]),
        on: body,
        mark: body,
        hover: body,
        rmb: false,
        lmb: true,
        held: false,
    };
    let now = time.elapsed_secs_f64();
    if now >= b.next_fire {
        input.presses.push(("attack".into(), false));
        b.next_fire = now + 0.7;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let secs: f64 = args.first().and_then(|s| s.parse().ok()).unwrap_or(15.0);
    let map = args.get(1).cloned().unwrap_or_else(|| "arena".into());
    let cfg = Cfg {
        players: 2,
        mobs: 6,
        map: map.clone(),
        ..Cfg::default()
    };

    // ---- the host
    let mut host = App::new();
    host.add_plugins(MinimalPlugins)
        .insert_resource(NetMode::Host { port: 0 })
        .insert_resource(Game::new(cfg))
        .insert_resource(Stepping(true))
        .configure_sets(Update, (Play::Input, Play::Step, Play::Sync, Play::Draw).chain())
        .add_systems(Update, (step.in_set(Play::Step), drain.in_set(Play::Draw)))
        .add_plugins(NetPlugin);
    host.finish();
    host.cleanup();
    let at = host.world().resource::<HostAt>().0;
    println!("host on {at}, map {map}, {secs} s");

    // ---- the player
    let mut player = App::new();
    player
        .add_plugins(MinimalPlugins)
        .insert_resource(NetMode::Join {
            addr: format!("127.0.0.1:{}", at.port()),
        })
        .init_resource::<Bot>()
        .add_plugins(NetPlugin)
        .add_systems(Update, bot.run_if(resource_exists::<Shared>).before(Play::Step));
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

    // ---- the comparison
    let game = host.world().resource::<Game>();
    let shared = player.world().resource::<Shared>();
    let b = player.world().resource::<Bot>();
    let m = &shared.mirror;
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
    let first: Vec<String> = b.sizes.iter().take(6).map(|s| format!("{s}")).collect();
    let rest = &b.sizes[b.sizes.len().min(1)..];
    println!(
        "player: me {}, {} messages, {:.1} KB/s, first {:.1} KB, then {:.2} KB on average (biggest {:.1} KB); first sizes \
         [{}]",
        m.me,
        shared.msgs,
        shared.bytes as f64 / wall / 1024.0,
        b.sizes.first().copied().unwrap_or(0) as f64 / 1024.0,
        rest.iter().sum::<usize>() as f64 / rest.len().max(1) as f64 / 1024.0,
        rest.iter().copied().max().unwrap_or(0) as f64 / 1024.0,
        first.join(", ")
    );
    println!(
        "mirror: time {:.2}, parts {} (host {}), missing {missing}, off by more than 3 mm {off} (worst {:.2} mm), \
         cubes differ {cubes}, crew the same {crew_ok}, bolts {}, robots listed {}, events left {}",
        m.t1,
        m.parts.len(),
        sim.parts.len(),
        worst * 1000.0,
        m.bolts.len(),
        m.mobs.len(),
        m.events.len()
    );
    let good = shared.msgs > 0
        && m.parts.len() == sim.parts.len()
        && missing == 0
        && off == 0
        && cubes == 0
        && crew_ok
        && (m.t1 - sim.time).abs() < 1e-4
        && m.me == 1;
    println!(
        "{}",
        if good {
            "netpair: the mirror matches the host"
        } else {
            "netpair: FAILED"
        }
    );
    if !good {
        std::process::exit(1);
    }
}
