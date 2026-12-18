//! The game as played (src/main.js and the views it drives): one `Sim` stepped at 120 Hz in fixed steps, and Bevy
//! drawing it. Shared by two ports:
//! - the world view (view.js, armsview.js, plasma.js, deepview.js, and the sim's events turned into sound): `view`,
//!   `arms`, `plasma`, `deep`, `noise`;
//! - the ship and the player's controls (shipview.js, conduitview.js, overlay.js, main.js input, menu and tuning
//!   panel): `ship`, `conduits`, `overlay`, `input`, `ui`.
//!
//! Each module owns one plugin, already added by `PlayPlugin` below. The order of a frame:
//! `Play::Input` (read the keys and mouse into `Game::held`), `Play::Step` (the fixed sim steps), `Play::Sync` (copy
//! the sim's bodies onto entities), `Play::Draw` (effects, overlays, HUD). The lead owns this file: ask for changes in
//! your report instead of editing it.
use bevy::prelude::*;
use sim::drive::{Driver, Held};
use sim::{Cfg, Event, Sim};

pub mod arms;
pub mod conduits;
pub mod deep;
pub mod input;
pub mod noise;
pub mod overlay;
pub mod plasma;
pub mod ship;
pub mod ui;
pub mod view;

/// The sim and what drives it. Crew member `me` is the one this window plays; the others stand still unless their
/// `held` is filled in (by the network, later).
#[derive(Resource)]
pub struct Game {
    pub sim: Sim,
    /// one per crew member
    pub drivers: Vec<Driver>,
    /// what each crew member's player holds down this moment
    pub held: Vec<Held>,
    pub me: usize,
    /// sim time owed to the fixed steps (seconds)
    pub owed: f64,
    pub paused: bool,
    /// the page's speed slider: 1 is real time
    pub speed: f64,
    /// what happened in this frame's sim steps, taken out of `sim.events` after each step. Every reader (sound,
    /// story lines, the clock, the network) reads this list; it holds until the next frame's steps begin, so a
    /// system in `Play::Input` sees the last frame's events and one in `Play::Sync`/`Play::Draw` this frame's.
    pub events: Vec<Event>,
}

impl Game {
    pub fn new(cfg: Cfg) -> Game {
        let sim = Sim::new(cfg);
        let n = sim.crew.len();
        Game {
            sim,
            drivers: vec![Driver::new(); n],
            held: vec![Held::default(); n],
            me: 0,
            owed: 0.0,
            paused: false,
            speed: 1.0,
            events: Vec::new(),
        }
    }
}

/// How the game starts: the sim's settings. Insert it before adding `PlayPlugin` to choose a map or weapon.
#[derive(Resource, Clone, Default)]
pub struct Start(pub Cfg);

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum Play {
    Input,
    Step,
    Sync,
    Draw,
}

pub struct PlayPlugin;

impl Plugin for PlayPlugin {
    fn build(&self, app: &mut App) {
        let cfg = app.world().get_resource::<Start>().cloned().unwrap_or_default().0;
        app.insert_resource(Game::new(cfg))
            .configure_sets(Update, (Play::Input, Play::Step, Play::Sync, Play::Draw).chain())
            .add_systems(Update, step.in_set(Play::Step))
            .add_plugins((
                view::ViewPlugin,
                arms::ArmsPlugin,
                plasma::PlasmaPlugin,
                deep::DeepPlugin,
                noise::NoisePlugin,
            ))
            .add_plugins((
                ship::ShipPlugin,
                conduits::ConduitsPlugin,
                overlay::OverlayPlugin,
                input::InputPlugin,
                ui::UiPlugin,
            ));
    }
}

/// The fixed steps owed since the last frame (at most 8 a frame, so a stall does not snowball), each with every
/// player's held input applied first, as main.js `frame` does.
fn step(time: Res<Time>, mut game: ResMut<Game>) {
    // cleared every frame, paused or not, so no reader sees the same events twice
    game.events.clear();
    if game.paused {
        return;
    }
    let g = &mut *game;
    g.owed = (g.owed + time.delta_secs_f64() * g.speed).min(sim::core::DT * 8.0);
    while g.owed >= sim::core::DT {
        g.owed -= sim::core::DT;
        for c in 0..g.sim.crew.len() {
            g.sim.bind(c);
            g.drivers[c].steer(&mut g.sim, &g.held[c]);
        }
        g.sim.bind(g.me);
        g.sim.step();
        g.events.append(&mut g.sim.events);
    }
}
