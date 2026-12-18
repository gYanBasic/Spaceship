//! Everything you see (src/view.js): the arena, its lights and sky, every part of the fight drawn in cubes and kept
//! in step with the sim, the fighters' and robots' eyes, flying cubes (debris, dust, molten drops) and the game
//! camera. Rules: few colours; red with a white core means heat (fire, plasma, laser), cyan is the shield, nothing
//! else.
//!
//! The deep room and the great hall are drawn by the places renderer (crate::hall): the view only adds the fight and
//! a camera with the hall's lighting. The ship's rooms are drawn by play::ship.
//!
//! Reading the sim happens in one place, `sync::read`, which fills `Seen`; everything else draws from `Seen`.
pub mod bits;
pub mod cam;
pub mod forms;
pub mod parts;
pub mod rim;
pub mod scene;
pub mod sync;

use bevy::pbr::DefaultOpaqueRendererMethod;
use bevy::prelude::*;

use super::{Play, Start};
use crate::hall::{Place, PlacesPlugin};
use crate::voxels::{HeatClock, Look, VoxelsPlugin};

pub use bits::Bits;
pub use cam::{Cam, GameCamera};
pub use sync::{EventExt, Seen};

/// The order of the view's work inside a frame: read the sim and move the parts (`Play::Sync`), then react to the
/// events, then place the camera, then draw the effects that face it (`Play::Draw`).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum ViewSet {
    /// the sim read into `Seen` (first in `Play::Sync`)
    Read,
    /// parts moved onto their entities
    Parts,
    /// events turned into effects, sounds and camera shake
    React,
    /// the camera placed
    Camera,
    /// effects drawn (they may face the camera)
    Draw,
}

/// Small dice for the look of things (where a spark flies): never the sim's, which belong to the fight.
#[derive(Resource)]
pub struct Dice(u32);

impl Default for Dice {
    fn default() -> Self {
        Dice(0x5eed_1234)
    }
}

impl Dice {
    /// 0 to 1 (mulberry32, as the sim's dice, on its own seed).
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64 / 4294967296.0) as f32
    }
    /// -k/2 to k/2 (the JS `R(k)`).
    pub fn r(&mut self, k: f32) -> f32 {
        (self.next() - 0.5) * k
    }
}

/// How the bodies are drawn (key L in the JS): mature by default.
#[derive(Resource, Clone, Copy, Default, PartialEq, Eq)]
pub struct Looks(pub Look);

/// Which map the view was built for.
pub fn place_of(map: &str) -> Option<Place> {
    match map {
        "hall" => Some(Place::Hall),
        "deep" => Some(Place::Deep),
        _ => None,
    }
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        let map = app
            .world()
            .get_resource::<Start>()
            .map(|s| s.0.map.clone())
            .unwrap_or_default();
        // the deep room and the great hall: the places renderer, with its real lighting (deferred, so screen-space
        // reflections see the hall's surfaces)
        if let Some(place) = place_of(&map) {
            app.insert_resource(place)
                .insert_resource(DefaultOpaqueRendererMethod::deferred());
            if !app.is_plugin_added::<PlacesPlugin>() {
                app.add_plugins(PlacesPlugin);
            }
        }
        if !app.is_plugin_added::<VoxelsPlugin>() {
            app.add_plugins(VoxelsPlugin);
        }
        rim::plugin(app);
        app.init_resource::<Seen>()
            .init_resource::<Dice>()
            .init_resource::<Looks>()
            .init_resource::<Cam>()
            .init_resource::<Bits>()
            .configure_sets(Update, (ViewSet::Read, ViewSet::Parts).chain().in_set(Play::Sync))
            .configure_sets(
                Update,
                (ViewSet::React, ViewSet::Camera, ViewSet::Draw)
                    .chain()
                    .in_set(Play::Draw),
            )
            .add_systems(Startup, (scene::setup, bits::setup, parts::setup, rim::setup))
            .add_systems(PostStartup, scene::fix_glow)
            .add_systems(Update, sync::read.in_set(ViewSet::Read))
            .add_systems(Update, (clock, parts::sync, parts::eyes).chain().in_set(ViewSet::Parts))
            .add_systems(Update, (react, scene::follow_map).in_set(ViewSet::React))
            .add_systems(Update, (cam::controls, cam::follow).chain().in_set(ViewSet::Camera))
            .add_systems(Update, (bits::draw, rim::draw).in_set(ViewSet::Draw));
    }
}

/// The cut faces cool by the sim's clock.
fn clock(seen: Res<Seen>, mut heat: ResMut<HeatClock>) {
    heat.now = seen.time;
    heat.driven = true;
}

/// Turns simulation events into visible hits (the JS `View.react`; the weapons' own effects are in play::arms,
/// the flame and shield's in play::plasma).
fn react(
    seen: Res<Seen>,
    mut cam: ResMut<Cam>,
    mut bits: ResMut<Bits>,
    mut fx: ResMut<super::plasma::Fx>,
    mut dice: ResMut<Dice>,
) {
    let dice = &mut *dice;
    for e in &seen.events {
        let kick = |cam: &mut Cam, k: f32| cam.shake = cam.shake.max(k);
        match e.kind {
            "melt" => {
                let pts = e.pts("pts");
                let (v, dir, s) = (e.p("v"), e.p("dir"), e.n("s"));
                let n = pts.len().max(1) as f32;
                for p in pts {
                    if dice.next() > 34.0 / n {
                        continue;
                    }
                    if dice.next() < 0.55 {
                        let vel = v * 0.35
                            + dir * (s * 0.3).min(9.0)
                            + Vec3::new(dice.r(4.0), 1.5 + dice.next() * 3.5, dice.r(4.0));
                        let size = sim::voxels::V as f32 * (0.5 + dice.next() * 0.4);
                        let life = 0.5 + dice.next() * 0.7;
                        bits.spawn(p, vel, size, life, bits::Kind::Hot);
                    }
                    if dice.next() < 0.5 {
                        let vel =
                            dir * (4.0 + dice.next() * 9.0) + Vec3::new(dice.r(8.0), dice.r(8.0) + 2.0, dice.r(8.0));
                        fx.spark(p, vel, None, dice);
                    }
                    if dice.next() < 0.3 {
                        fx.puff(p, 0.25 + dice.next() * 0.3, 0.22, dice);
                    }
                }
            }
            "clang" => {
                let j = e.n("J");
                let p = e.p("p");
                for _ in 0..(6.0 + j * 0.4).min(40.0) as usize {
                    let v = Vec3::new(dice.r(18.0), dice.r(12.0) + 4.0, dice.r(18.0));
                    fx.spark(p, v, None, dice);
                }
                fx.puff(p, (0.35 + j * 0.006).min(1.2), 0.18, dice);
                kick(&mut cam, (j * 0.002).min(0.26));
            }
            "slice" => kick(&mut cam, (e.n("J") * 0.002).min(0.12)),
            "meet" => kick(&mut cam, 0.2),
            "sever" => {
                kick(&mut cam, 0.18);
                fx.puff(e.p("p"), 1.0, 0.25, dice);
            }
            "block" | "bash" => {
                let (p, n) = (e.p("p"), e.p("n"));
                fx.ring(p, n, if e.kind == "bash" { 1.5 } else { 1.0 }, 0x9af4ff);
                for _ in 0..14 {
                    let v = n * 4.0 + Vec3::new(dice.r(9.0), dice.r(9.0) + 2.0, dice.r(9.0));
                    fx.spark(p, v, Some(0x9af4ff), dice);
                }
                kick(&mut cam, if e.kind == "bash" { 0.22 } else { 0.12 });
            }
            "thud" => kick(&mut cam, (e.n("s") * 0.07).min(0.25)),
            "stomp" => {
                kick(&mut cam, 0.07);
                bits.dust(e.p("p"), 16, 4.0, dice);
            }
            "topple" => kick(&mut cam, 0.35),
            "loaded" => fx.ring(e.p("p"), e.p("n"), 1.1, 0x9af4ff),
            "shove" => {
                let k = (e.n("J") / 4000.0).min(1.6);
                kick(&mut cam, 0.12 + k * 0.28);
                if k > 0.7 && !e.flag("mine").unwrap_or(false) {
                    fx.ring(e.p("p"), Vec3::Y, 2.0 + k * 2.0, 0x9af4ff);
                    bits.dust(e.p("p"), 30, 9.0, dice);
                }
            }
            "arrive" => {
                kick(&mut cam, 0.2);
                bits.dust(e.p("p"), 40, 9.0, dice);
            }
            "zarrive" if !e.flag("asleep").unwrap_or(false) => bits.dust(e.p("p"), 12, 4.0, dice),
            "zfall" => bits.dust(e.p("p"), 10, 4.0, dice),
            "zhit" => kick(&mut cam, 0.08),
            "zsever" => {
                kick(&mut cam, 0.06);
                fx.puff(e.p("p"), 0.35, 0.18, dice);
            }
            "fall" | "down" => {
                kick(&mut cam, 0.25);
                bits.dust(e.p("p"), 22, 7.0, dice);
            }
            "land" => {
                let hard = e.flag("hard").unwrap_or(false);
                bits.dust(
                    e.p("p"),
                    if hard { 34 } else { 10 },
                    if hard { 10.0 } else { 5.0 },
                    dice,
                );
                if hard {
                    kick(&mut cam, 0.24);
                    let mut p = e.p("p");
                    p.y = 0.03;
                    fx.ring(p, Vec3::Y, 2.6, 0xfffaf0);
                }
            }
            "leap" | "dash" | "dodge" => bits.dust(e.p("p"), 10, 4.0, dice),
            "step" if e.n("v") > 2.0 => bits.dust(e.p("p"), 2, 1.4, dice),
            _ => {}
        }
    }
}
