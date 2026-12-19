//! The deep room as played (src/deepview.js on top of the places renderer): everything more than 3.4 m above the
//! fighter's ground is cut away, so the laps above never hide the lap you are on. The places renderer draws the room
//! once (crate::hall::deep) and cuts it away above the height in its `Cut`; this module keeps that height at the
//! fighter's ground plus 3.4 m as it walks down, as the JS moves its clipping plane each frame.
use bevy::prelude::*;

use super::view::{Seen, ViewSet};
use crate::hall::deep::Cut;

/// The climbing test place (`--map climb`) is drawn here too: another place with ground at any height.
mod climb;

/// Metres above the fighter's ground where the room is cut away.
const CUT: f32 = 3.4;

pub struct DeepPlugin;

impl Plugin for DeepPlugin {
    fn build(&self, app: &mut App) {
        // K can reach the deep room from any map, so the cut is always followed
        app.init_resource::<Cut>()
            .add_plugins(climb::ClimbPlugin)
            .add_systems(Update, cut.in_set(ViewSet::Draw));
    }
}

/// Follows the fighter's ground with the cut in the deep room; elsewhere nothing is cut.
fn cut(seen: Res<Seen>, mut cut: ResMut<Cut>) {
    let at = if seen.map == "deep" {
        seen.mine().map(|f| f.gy as f32 + CUT)
    } else {
        None
    };
    if cut.0 != at {
        cut.0 = at;
    }
}
