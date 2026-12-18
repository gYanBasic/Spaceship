//! VoxelClash: the Bevy app (view, camera, input, interface, sound). The simulation lives in the sim crate.
//!
//! For now it opens a place to look at:
//!   game --place hall|deep                  a free camera in the great hall or the deep room
//!   game --place hall --shots <dir>         fixed views saved as PNGs (and frame times), then exit
//!   options: --tonemap aces|agx|tony|filmic|boring, --only <name,name>, --off <feature,feature> (see viewer.rs)
use bevy::{
    core_pipeline::tonemapping::Tonemapping, pbr::DefaultOpaqueRendererMethod, prelude::*, window::PresentMode,
};
use game::{
    hall::{Place, PlacesPlugin},
    viewer::{ViewerArgs, ViewerPlugin},
};
use std::path::PathBuf;

fn parse() -> ViewerArgs {
    let mut a = ViewerArgs {
        place: Place::Hall,
        shots: None,
        tonemap: Tonemapping::AcesFitted,
        only: Vec::new(),
        off: Vec::new(),
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let next = args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--place" => {
                a.place = match next.as_str() {
                    "deep" => Place::Deep,
                    _ => Place::Hall,
                };
                i += 1;
            }
            "--shots" => {
                a.shots = Some(PathBuf::from(next));
                i += 1;
            }
            "--only" => {
                a.only = next.split(',').map(|s| s.to_string()).collect();
                i += 1;
            }
            "--off" => {
                a.off = next.split(',').map(|s| s.to_string()).collect();
                i += 1;
            }
            "--tonemap" => {
                a.tonemap = match next.as_str() {
                    "tony" => Tonemapping::TonyMcMapface,
                    "agx" => Tonemapping::AgX,
                    "filmic" => Tonemapping::BlenderFilmic,
                    "boring" => Tonemapping::SomewhatBoringDisplayTransform,
                    _ => Tonemapping::AcesFitted,
                };
                i += 1;
            }
            other => eprintln!("unknown argument {other}"),
        }
        i += 1;
    }
    a
}

fn main() -> AppExit {
    let args = parse();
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
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "VoxelClash".into(),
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
        .add_plugins((PlacesPlugin, ViewerPlugin))
        .run()
}
