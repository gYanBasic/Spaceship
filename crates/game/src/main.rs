//! VoxelClash: the Bevy app (view, camera, input, interface, sound). The simulation lives in the sim crate.
use bevy::prelude::*;

fn main() {
    App::new().add_plugins(DefaultPlugins).run();
}
