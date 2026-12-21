//! The whole fight, with no rendering: the engine-free simulation, stepped at 120 Hz. Ported from the JS in src/
//! (the reference until the port matches it). Nothing here depends on Bevy. The shape of it is in crates/sim/DESIGN.md.

/// Event data for `Sim::emit`: `ev!["what" => what, "p" => p]` makes the list of named values one event carries.
#[macro_export]
macro_rules! ev {
    () => { Vec::new() };
    ($($k:literal => $v:expr),+ $(,)?) => { vec![$(($k, $crate::sim::Val::from($v))),+] };
}

pub mod places;
pub mod voxels;

pub mod contact;
pub mod core;
pub mod drive;
pub mod gait;
pub mod map;
pub mod math;
pub mod ragdoll;
pub mod sim;

// The subsystems: each keeps its own state type and its own `impl Sim` block (see DESIGN.md for who owns which).
pub mod arms;
pub mod body;
pub mod climb;
pub mod cutter;
pub mod conduits;
pub mod fighter;
pub mod graft;
pub mod kit;
pub mod plans;
pub mod machines;
pub mod charges;
pub mod whip;
pub mod pinch;
pub mod ablate;
pub mod whips;
pub mod mobs;
pub mod monster;
pub mod net;
pub mod ship;
pub mod systems;

pub use crate::sim::{Cfg, Event, Sim, Val};
