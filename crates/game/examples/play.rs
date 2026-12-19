//! The game as played, with a scripted player instead of the keyboard and mouse: the fighter walks toward the giant,
//! attacks, blocks, loads its blow (with the gun: loads the beam), and with mines lobs them and sets them off, so the
//! view's effects show.
//!
//!   cargo run -p game --example play -- [--map arena|ship|deep|hall] [--arm sword|mallet|gun|mines] [--shots <dir>]
//!
//! `--shots <dir>` mutes the sound, lets the pipelines settle with the fight paused, then saves a PNG at fixed moments
//! of the fight (<map>-<arm>-<n>-<moment>.png) and a line of frame times (<map>-<arm>-fps.txt), and exits. With the
//! lightning charges (`mines`) the moments are instead just after each charge goes off (at most one a second), so the
//! lightning is in the picture.
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::PresentMode;
use game::play::input::{Marked, Pointer};
use game::play::view::Seen;
use game::play::{Game, Play, PlayPlugin, Start};
use game::sound::SoundBank;
use sim::Cfg;
use sim::math::V3;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Resource, Clone)]
struct Args {
    map: String,
    arm: String,
    shots: Option<PathBuf>,
}

fn parse() -> Args {
    let mut a = Args {
        map: "arena".into(),
        arm: "sword".into(),
        shots: None,
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let next = args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--map" => a.map = next,
            "--arm" => a.arm = next,
            "--shots" => a.shots = Some(PathBuf::from(next)),
            other => {
                eprintln!("unknown argument {other}");
                i += 1;
                continue;
            }
        }
        i += 2;
    }
    a
}

fn main() -> AppExit {
    let args = parse();
    if let Some(dir) = &args.shots {
        std::fs::create_dir_all(dir).expect("make the shots folder");
    }
    let shooting = args.shots.is_some();
    let place = args.map == "deep" || args.map == "hall";
    let cfg = Cfg {
        map: args.map.clone(),
        arm: Some(args.arm.clone()),
        // the page starts with six robots; robots and the giant still assume ground at y = 0, so none in the places
        mobs: if place { 0 } else { 6 },
        ..Cfg::default()
    };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: format!("VoxelClash: play ({} with {})", args.map, args.arm),
            resolution: bevy::window::WindowResolution::new(1600, 900).with_scale_factor_override(1.0),
            // free-running when taking shots, so the frame times are real
            present_mode: if shooting {
                PresentMode::AutoNoVsync
            } else {
                PresentMode::AutoVsync
            },
            ..default()
        }),
        ..default()
    }))
    .insert_resource(Start(cfg))
    .add_plugins(PlayPlugin)
    .insert_resource(args.clone())
    .add_systems(Update, script.after(Play::Input).before(Play::Step));
    if shooting {
        app.add_systems(Startup, mute)
            .add_systems(Update, shots.after(Play::Draw));
    }
    app.run()
}

fn mute(mut bank: ResMut<SoundBank>) {
    bank.muted = true;
}

/// What the scripted player does, by the fight's clock: walk in, attack, block, load, and the weapon's own moves.
fn script(args: Res<Args>, mut game: ResMut<Game>, mut pointer: ResMut<Pointer>) {
    let g = &mut *game;
    let me = g.me;
    let t = g.sim.time;
    let f = &g.sim.crew[me].f;
    let pos = f.pos;
    let place = args.map == "deep" || args.map == "hall";
    // the target: the giant, or in a place (where the giant waits in a pen far off) a point ahead toward the middle
    let (target, on) = if place {
        // (from the very middle: one way, any way, rather than at its own feet)
        let to = if pos.x.hypot(pos.z) > 0.5 {
            V3::new(-pos.x, 0.0, -pos.z).normalize()
        } else {
            V3::new(0.0, 0.0, -1.0)
        };
        // on the fighter's own ground (pos.y stays 0; gy is the floor it stands on)
        let at = pos.add_scaled(to, 6.0);
        (V3::new(at.x, f.gy, at.z), None)
    } else {
        let body = g.sim.monster.body;
        let at = if g.sim.parts.has(body) {
            g.sim.parts[body].mid()
        } else {
            g.sim.monster.pos
        };
        (at, g.sim.parts.has(body).then_some(body))
    };
    let flat = V3::new(target.x - pos.x, 0.0, target.z - pos.z);
    let gap = flat.length();
    let hip = args.arm == "gun" || args.arm == "mines";
    let near = if hip { 8.0 } else { 3.2 };
    let walk = if place {
        t > 1.0 && t < 4.0
    } else {
        t > 1.0 && gap > near
    };
    let h = &mut g.held[me];
    h.wish = if walk { flat.normalize() } else { V3::ZERO };
    // the floor under the target (in the places the fighter may stand far below or above y = 0)
    h.aim = V3::new(target.x, if place { target.y } else { 0.0 }, target.z);
    h.on = on;
    h.at = Some(target);
    h.hover = on.is_some();
    h.mark = on;
    // the giant outlined as if the mouse were on it, from the first blow to the block (not where the mouse happens
    // to be)
    pointer.marked = (on.is_some() && t > 4.0 && t < 8.0).then_some(Marked::Giant);
    let between = |a: f64, b: f64| t >= a && t < b;
    let lmb;
    let (mut rmb, mut held) = (false, false);
    let mut press: Option<&str> = None;
    let once = |at: f64| t >= at && t < at + sim::core::DT * 1.5;
    match args.arm.as_str() {
        "gun" => {
            lmb = between(3.0, 6.0) || between(10.5, 12.0);
            held = between(6.5, 9.0);
            if once(6.5) {
                press = Some("bash");
            }
        }
        "mines" => {
            lmb = between(3.0, 5.2) || between(8.0, 9.5);
            if once(6.4) || once(10.5) {
                press = Some("bash");
            }
        }
        _ => {
            lmb = between(3.0, 6.0) || between(8.5, 10.5);
            rmb = between(6.3, 8.2);
            held = between(11.5, 13.0);
            if once(10.8) {
                press = Some("q");
            }
            if once(11.5) {
                press = Some("bash");
            }
        }
    }
    h.lmb = lmb;
    h.rmb = rmb;
    h.held = held;
    if let Some(k) = press {
        g.sim.bind(me);
        g.drivers[me].press(&mut g.sim, k, Some(rmb));
    }
    if lmb && !hip {
        // the attack button pressed: a stroke as soon as the fighter can take one
        g.sim.bind(me);
        let mode = g.sim.crew[me].f.mode;
        if mode == "recover" || mode == "guard" {
            g.drivers[me].press(&mut g.sim, "attack", Some(rmb));
        }
    }
}

/// The moments shot, by the fight's clock.
const MOMENTS: [(f64, &str); 6] = [
    (2.0, "start"),
    (4.6, "attack"),
    (7.4, "block"),
    (9.4, "again"),
    (11.4, "skill"),
    (13.2, "loaded"),
];

/// Frames with the fight paused while pipelines compile, shadows and reflections settle.
const WARMUP: u32 = 240;
const WARMUP_PLACE: u32 = 420;

#[derive(Default)]
struct ShotState {
    frames: u32,
    next: usize,
    waiting: bool,
    times: Vec<f32>,
    done: Arc<AtomicBool>,
    finished: bool,
    /// How many of each sim event the view was handed, to show the fight did what the script asked.
    kinds: std::collections::BTreeMap<String, u32>,
    /// the charges: when the last one went off, and when the last shot was taken
    zap: Option<f64>,
    shot_at: f64,
}

fn shots(
    mut commands: Commands,
    args: Res<Args>,
    time: Res<Time>,
    seen: Res<Seen>,
    mut game: ResMut<Game>,
    mut state: Local<ShotState>,
    mut exit: MessageWriter<AppExit>,
) {
    let dir = args.shots.clone().unwrap();
    let place = args.map == "deep" || args.map == "hall";
    state.frames += 1;
    let warm = if place { WARMUP_PLACE } else { WARMUP };
    if state.frames < warm {
        game.paused = true;
        return;
    }
    if state.frames == warm {
        game.paused = false;
        return;
    }
    if state.finished {
        return;
    }
    state.times.push(time.delta_secs());
    for e in &seen.events {
        *state.kinds.entry(e.kind.to_string()).or_default() += 1;
        if e.kind == "discharge" && state.zap.is_none() && seen.time > state.shot_at + 1.0 {
            state.zap = Some(seen.time);
        }
    }
    if state.waiting {
        game.paused = true;
        if state.done.load(Ordering::SeqCst) {
            state.done.store(false, Ordering::SeqCst);
            state.waiting = false;
            state.next += 1;
            game.paused = false;
        }
        return;
    }
    let charges = args.arm == "mines";
    if state.next >= MOMENTS.len() || (charges && game.sim.time > 16.0) {
        let mut t = state.times.clone();
        t.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mean = t.iter().sum::<f32>() / t.len().max(1) as f32;
        let median = t.get(t.len() / 2).copied().unwrap_or(0.0);
        let worst = t.last().copied().unwrap_or(0.0);
        let line = format!(
            "play {} {}: {:.1} fps mean ({:.2} ms), median {:.2} ms, worst {:.1} ms, over {} frames; parts {}, sim time {:.1} s",
            args.map,
            args.arm,
            1.0 / mean,
            mean * 1000.0,
            median * 1000.0,
            worst * 1000.0,
            t.len(),
            seen.parts.len(),
            seen.time
        );
        let kinds: Vec<String> = state.kinds.iter().map(|(k, n)| format!("{k} {n}")).collect();
        let line = format!("{line}\nevents: {}", kinds.join(", "));
        println!("{line}");
        std::fs::write(dir.join(format!("{}-{}-fps.txt", args.map, args.arm)), line + "\n").ok();
        exit.write(AppExit::Success);
        state.finished = true;
        return;
    }
    let (at, name) = if charges {
        (state.zap.map_or(f64::INFINITY, |t| t + 0.07), "zap")
    } else {
        MOMENTS[state.next]
    };
    if game.sim.time >= at {
        state.zap = None;
        state.shot_at = game.sim.time;
        let path = dir.join(format!("{}-{}-{}-{}.png", args.map, args.arm, state.next + 1, name));
        let flag = state.done.clone();
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path))
            .observe(move |_: On<ScreenshotCaptured>| {
                flag.store(true, Ordering::SeqCst);
            });
        state.waiting = true;
        game.paused = true;
    }
}
