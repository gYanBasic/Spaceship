//! VoxelClash: the Bevy app (view, camera, input, interface, sound). The simulation lives in the sim crate.
//!
//! Playing:
//!   game                                   the ship, with the sword and six small robots
//!   game --map arena|ship|deep|hall        where to fight;  --arm sword|mallet|gun|mines  what to hold
//!   game --host [port]                     play, and let others join (UDP, port 8080 unless given)
//!   game --join <host[:port]>              join someone's game: their game runs the fight, this window shows it
//!   game --mute                            no sound (for test runs)
//! Looking (the great hall's look test):
//!   game --place hall|deep                 a free camera in the great hall or the deep room
//!   game --place hall --shots <dir>        fixed views saved as PNGs (and frame times), then exit
//!   options: --tonemap aces|agx|tony|filmic|boring, --only <name,name>, --off <feature,feature> (see viewer.rs)
use bevy::{
    core_pipeline::tonemapping::Tonemapping, pbr::DefaultOpaqueRendererMethod, prelude::*, window::PresentMode,
};
use game::{
    hall::{Place, PlacesPlugin},
    net::{NetMode, NetPlugin, PORT},
    play::{PlayPlugin, Start, input::play_cfg},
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
    };
    let (mut looking, mut map, mut arm, mut net, mut mute) = (false, None, None, NetMode::Solo, false);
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
            "--shots" => {
                looking = true;
                look.shots = value.map(PathBuf::from);
            }
            "--only" => look.only = value.unwrap_or_default().split(',').map(str::to_string).collect(),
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
    if looking {
        Run::Look(look)
    } else {
        Run::Play { map, arm, net, mute }
    }
}

fn window(title: &str, free_running: bool) -> WindowPlugin {
    WindowPlugin {
        primary_window: Some(Window {
            title: title.into(),
            resolution: bevy::window::WindowResolution::new(1600, 900).with_scale_factor_override(1.0),
            // free-running when taking shots, so the frame times are real
            present_mode: if free_running {
                PresentMode::AutoNoVsync
            } else {
                PresentMode::AutoVsync
            },
            ..default()
        }),
        ..default()
    }
}

fn main() -> AppExit {
    match parse() {
        Run::Play { map, arm, net, mute } => {
            let mut cfg = play_cfg();
            if let Some(m) = map {
                cfg.map = m;
            }
            cfg.arm = arm;
            // the robots and the giant still assume ground at y = 0, so none in the places (as examples/play.rs)
            if cfg.map == "deep" || cfg.map == "hall" {
                cfg.mobs = 0;
            }
            let title = match &net {
                NetMode::Solo => "VoxelClash".to_string(),
                NetMode::Host { port } => format!("VoxelClash: hosting on port {port}"),
                NetMode::Join { addr } => format!("VoxelClash: joined {addr}"),
            };
            let mut app = App::new();
            if mute {
                app.add_systems(Startup, |mut bank: ResMut<SoundBank>| bank.muted = true);
            }
            app.add_plugins(DefaultPlugins.set(window(&title, false)))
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
