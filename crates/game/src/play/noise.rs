//! The fight heard (src/sound.js `play` and `hum`, driven as src/main.js drives them): every sim event that makes a
//! sound asks crate::sound for it, with what the event carries that changes it (how hard, how loaded, a cut or a
//! blow), and the game's speed; the engine hum follows the blade's power and the plasma heat. Sounds that come too
//! close together are dropped by crate::sound (its `gap`). Nothing plays while the sound bank is muted.
use bevy::prelude::*;

use super::Game;
use super::plasma::Power;
use super::view::{Seen, ViewSet};
use crate::sound::{Hum, Sfx, SoundBank, SoundParams, SoundPlugin};

pub struct NoisePlugin;

impl Plugin for NoisePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<SoundPlugin>() {
            app.add_plugins(SoundPlugin);
        }
        app.add_systems(Update, (play, hum).in_set(ViewSet::React));
    }
}

/// What a sim event sounds like: its name in crate::sound, and its parameters. None when it makes no sound.
pub fn sound_of(e: &sim::Event, rate: f32) -> Option<(&'static str, SoundParams)> {
    let num = |k: &str, or: f32| e.num(k).map_or(or, |v| v as f32);
    let p = SoundParams {
        rate,
        j: num("J", 20.0),
        s: num("s", 1.0),
        load: num("load", 0.5),
        hard: e.flag("hard").unwrap_or(false),
        cut: e.text("kind") == Some("cut"),
        robot: e.text("what") == Some("robot"),
    };
    let name = crate::sound::NAMES.iter().find(|&&n| n == e.kind)?;
    match *name {
        "land" if !p.hard => None,
        "notice" if p.robot => None,
        n => Some((n, p)),
    }
}

fn play(seen: Res<Seen>, game: Res<Game>, bank: Res<SoundBank>, mut sfx: Sfx) {
    if bank.muted {
        return;
    }
    let rate = game.speed as f32;
    for e in &seen.events {
        if let Some((name, p)) = sound_of(e, rate) {
            sfx.play(name, p);
        }
    }
}

/// The engine hum: louder and brighter with the blade's power and the heat, lower when the game is slowed.
fn hum(seen: Res<Seen>, game: Res<Game>, bank: Res<SoundBank>, power: Res<Power>, hum: Option<Res<Hum>>) {
    if bank.muted {
        return;
    }
    if let Some(h) = hum {
        h.set(power.0, seen.heat as f32, game.speed as f32);
    }
}
