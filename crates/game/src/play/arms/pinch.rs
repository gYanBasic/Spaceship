//! How the magnetic pinch's coil firing looks (design doc: "The magnetic pinch"; art: concepts/out/weapons/02-pinch.png).
//! The hammer itself, its bank cells and coil faces, is drawn with the other weapons (arms.rs). Here: the pulse.
//!
//! - The coil fires: a flash of pale current at the face, a tight ring pressed into the metal (the plate crumpling
//!   inward) and a wider one round it, sparks thrown back off the face, a puff of hot dust.
//! - Crushed for good: a heavier ring and more sparks. The lock giving: a ring and a fan of sparks where it parted.
use bevy::prelude::*;

use super::super::plasma::Fx;
use super::super::view::{Cam, Dice, EventExt, Seen, ViewSet};

/// Current (pale electric blue), and white for the flash.
const CURRENT: u32 = 0x8fb6ff;
const FLASH: u32 = 0xeef4ff;

pub struct PinchPlugin;

impl Plugin for PinchPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, react.in_set(ViewSet::React));
    }
}

fn react(seen: Res<Seen>, mut fx: ResMut<Fx>, mut cam: ResMut<Cam>, mut dice: ResMut<Dice>) {
    let dice = &mut *dice;
    for e in &seen.events {
        let p = e.p("p");
        match e.kind {
            "pinch" => {
                let n = e.p("n").normalize_or(Vec3::Y);
                fx.ring(p, n, 0.22, FLASH);
                fx.ring(p, n, 0.5, CURRENT);
                fx.ring(p, n, 0.95, CURRENT);
                for _ in 0..16 {
                    let v = n * 3.0
                        + Vec3::new(dice.r(4.0), dice.r(3.0) + 1.0, dice.r(4.0)).normalize_or(Vec3::Y)
                            * (2.0 + dice.next() * 5.0);
                    fx.spark(p, v, Some(if dice.next() < 0.4 { FLASH } else { CURRENT }), dice);
                }
                fx.puff(p, 0.45, 0.4, dice);
                cam.shake = cam.shake.max(0.12);
            }
            "crushed" => {
                fx.ring(p, Vec3::Y, 0.7, CURRENT);
                for _ in 0..10 {
                    let v = Vec3::new(dice.r(4.0), dice.r(3.0) + 1.5, dice.r(4.0));
                    fx.spark(p, v, Some(CURRENT), dice);
                }
            }
            "unlocked" => {
                fx.ring(p, Vec3::Y, 0.5, FLASH);
                for _ in 0..14 {
                    let v = Vec3::new(dice.r(5.0), dice.r(4.0) + 2.0, dice.r(5.0));
                    fx.spark(p, v, Some(FLASH), dice);
                }
                cam.shake = cam.shake.max(0.08);
            }
            _ => {}
        }
    }
}
