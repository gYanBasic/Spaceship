//! VoxelClash: the Bevy app (view, camera, input, interface, sound). The simulation lives in the sim crate.
//!
//! Playing:
//!   game                                   the ship, with the sword and six small robots
//!   game --map arena|ship|deep|hall        where to fight;  --arm sword|mallet|gun|mines|whip  what to hold
//!   game --host [port]                     play, and let others join (UDP, port 8080 unless given)
//!   game --join <host[:port]>              join someone's game: their game runs the fight, this window shows it
//!   game --mute                            no sound (for test runs)
//!   game --join <addr> --bot               a scripted player (walks at the giant and attacks; with --arm, that weapon)
//!   game --host|--join .. --shots <dir>    pictures of the window from the app (4 over --secs seconds, 20 unless
//!                                          given; a player counts from the host's first message), then exit;
//!                                          --count N for N pictures instead of 4
//!   game --map climb [--host] --bot        the climbing place, the window's own fighter scripted up a machine and
//!                                          the tower's ladder
//!   (a player sees the great hall or the deep room only if started with the same --map as the host)
//! Looking (the great hall's look test):
//!   game --place hall|deep                 a free camera in the great hall or the deep room
//!   game --place hall --shots <dir>        fixed views saved as PNGs (and frame times), then exit
//!   options: --tonemap aces|agx|tony|filmic|boring, --only <name,name>, --off <feature,feature> (see viewer.rs)
//!   --size 1920x1080                       the window's size (1600x900 unless given), for either
use bevy::{
    core_pipeline::tonemapping::Tonemapping, pbr::DefaultOpaqueRendererMethod, prelude::*, window::PresentMode,
};
use game::{
    hall::{Place, PlacesPlugin},
    net::{NetMode, NetPlugin, NetShots, PORT},
    play::{
        PlayPlugin, Start,
        input::{Script, play_cfg},
    },
    sound::SoundBank,
    viewer::{ViewerArgs, ViewerPlugin},
};
use std::path::PathBuf;

/// What to run: the game, or the look test's viewer.
enum Run {
    Play {
        map: Option<String>,
        arm: Option<String>,
        net: NetMode,
        mute: bool,
        bot: bool,
        shots: Option<NetShots>,
        off: Vec<String>,
    },
    Look(ViewerArgs),
}

fn parse() -> Run {
    let mut look = ViewerArgs {
        place: Place::Hall,
        shots: None,
        tonemap: Tonemapping::AcesFitted,
        only: Vec::new(),
        off: Vec::new(),
        burst: 0,
    };
    let (mut looking, mut map, mut arm, mut net, mut mute) = (false, None, None, NetMode::Solo, false);
    let (mut bot, mut secs, mut count) = (false, 20.0, 4);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let next = args.get(i + 1).cloned();
        // a value that is not the next flag
        let value = next.clone().filter(|v| !v.starts_with("--"));
        let took = value.is_some();
        match args[i].as_str() {
            "--mute" => {
                mute = true;
                i += 1;
                continue;
            }
            "--bot" => {
                bot = true;
                i += 1;
                continue;
            }
            "--size" => {
                let wh: Vec<u32> = value.as_deref().unwrap_or("").split('x').filter_map(|v| v.parse().ok()).collect();
                if let [w, h] = wh[..] {
                    SIZE.set((w, h)).ok();
                }
            }
            "--secs" => secs = value.as_deref().and_then(|v| v.parse().ok()).unwrap_or(secs),
            "--count" => count = value.as_deref().and_then(|v| v.parse().ok()).unwrap_or(count),
            "--map" => map = value,
            "--arm" => arm = value,
            "--host" => {
                let port = value.as_deref().and_then(|v| v.parse().ok()).unwrap_or(PORT);
                net = NetMode::Host { port };
            }
            "--join" => match value {
                Some(addr) => net = NetMode::Join { addr },
                None => eprintln!("--join needs an address, e.g. --join 192.168.1.20"),
            },
            "--place" => {
                looking = true;
                look.place = match value.as_deref() {
                    Some("deep") => Place::Deep,
                    _ => Place::Hall,
                };
            }
            "--shots" => look.shots = value.map(PathBuf::from),
            "--only" => look.only = value.unwrap_or_default().split(',').map(str::to_string).collect(),
            "--burst" => look.burst = value.as_deref().and_then(|v| v.parse().ok()).unwrap_or(10),
            "--off" => look.off = value.unwrap_or_default().split(',').map(str::to_string).collect(),
            "--tonemap" => {
                look.tonemap = match value.as_deref() {
                    Some("tony") => Tonemapping::TonyMcMapface,
                    Some("agx") => Tonemapping::AgX,
                    Some("filmic") => Tonemapping::BlenderFilmic,
                    Some("boring") => Tonemapping::SomewhatBoringDisplayTransform,
                    _ => Tonemapping::AcesFitted,
                };
            }
            other => {
                eprintln!("unknown argument {other}");
                i += 1;
                continue;
            }
        }
        i += if took { 2 } else { 1 };
    }
    // --shots alone is the look test's; with --host or --join, the shared game's
    if looking || (look.shots.is_some() && net == NetMode::Solo) {
        Run::Look(look)
    } else {
        let burst = look.burst;
        let shots = look.shots.map(|d| NetShots { burst, count, ..NetShots::new(d, secs) });
        Run::Play {
            off: look.off,
            map,
            arm,
            net,
            mute,
            bot,
            shots,
        }
    }
}

/// The window's size, if --size gave one.
static SIZE: std::sync::OnceLock<(u32, u32)> = std::sync::OnceLock::new();

fn window(title: &str, free_running: bool) -> WindowPlugin {
    let (w, h) = SIZE.get().copied().unwrap_or((1600, 900));
    WindowPlugin {
        primary_window: Some(Window {
            title: title.into(),
            resolution: bevy::window::WindowResolution::new(w, h).with_scale_factor_override(1.0),
            // free-running when taking shots, so the frame times are real
            present_mode: if free_running {
                PresentMode::AutoNoVsync
            } else {
                PresentMode::AutoVsync
            },
            // a test run (--shots) opens behind everything and takes no focus, so it does not interrupt (never
            // minimised: a minimised window gives 1x1 pictures)
            focused: !free_running,
            window_level: if free_running {
                bevy::window::WindowLevel::AlwaysOnBottom
            } else {
                bevy::window::WindowLevel::Normal
            },
            ..default()
        }),
        ..default()
    }
}

fn main() -> AppExit {
    match parse() {
        Run::Play {
            map,
            arm,
            net,
            mute,
            bot,
            shots,
            off,
        } => {
            let mut cfg = play_cfg();
            if let Some(m) = map {
                cfg.map = m;
            }
            let mut script = Script::new(arm.clone());
            script.on = bot;
            cfg.arm = arm;
            // the robots and the giant still assume ground at y = 0, so none in the places (as examples/play.rs)
            if sim::sim::place_named(&cfg.map).is_some() {
                cfg.mobs = 0;
            }
            let title = match &net {
                NetMode::Solo => "VoxelClash".to_string(),
                NetMode::Host { port } => format!("VoxelClash: hosting on port {port}"),
                NetMode::Join { addr } => format!("VoxelClash: joined {addr}"),
            };
            let mut app = App::new();
            // free-running while taking pictures, so the frame rate is real
            let shooting = shots.is_some();
            if let Some(s) = shots {
                std::fs::create_dir_all(&s.dir).expect("make the shots folder");
                app.insert_resource(s);
            }
            app.insert_resource(script);
            // lighting features turned off in the places (to measure what each costs), as the viewer's --off
            app.insert_resource(game::hall::Off(off));
            if mute {
                app.add_systems(Startup, |mut bank: ResMut<SoundBank>| bank.muted = true);
            }
            app.add_plugins(DefaultPlugins.set(window(&title, shooting)))
                .insert_resource(Start(cfg))
                .insert_resource(net)
                // before PlayPlugin: a host makes room for a second fighter in the game it starts
                .add_plugins(NetPlugin)
                .add_plugins(PlayPlugin)
                .run()
        }
        Run::Look(args) => {
            if let Some(dir) = &args.shots {
                std::fs::create_dir_all(dir).expect("make the shots folder");
            }
            let shooting = args.shots.is_some();
            App::new()
                // deferred by default, so screen-space reflections see the hall's surfaces
                .insert_resource(DefaultOpaqueRendererMethod::deferred())
                .insert_resource(args.place)
                .insert_resource(game::hall::Off(args.off.clone()))
                .insert_resource(args)
                .add_plugins(DefaultPlugins.set(window("VoxelClash: the great hall", shooting)))
                .add_plugins((PlacesPlugin, ViewerPlugin))
                .run()
        }
    }
}
