//! The ship's own getting-up pieces, read from a place's solids by `Solid::kind`. Each takes only what a solid already
//! has (its box `c`, `h` and its turn `q`, about y only), so a generator places one like any other solid:
//!
//! - **`"grip"`**: a wall of lit handholds. Exactly a `"ladder"` (same box, same climb). A robot-made way up (welded
//!   rungs, a chain hanging down a dead lift) is a plain `"ladder"`.
//! - **`"pulse"`**: a pad set in the floor; its top is what is stood on. Stepping or landing on it throws the fighter
//!   on a fixed arc (no steering) at its target, then it cools down for `PULSE_REST` s. No harm in it. **Target**:
//!   the first top along the pad's facing (its local +z) that stands higher than the pad, within `PULSE_RANGE`; the
//!   arc lands `PULSE_IN` past that top's lip. So aim a pad by turning it toward its ledge. With nothing ahead it
//!   throws `PULSE_RANGE / 2` forward onto the same level. If the arc falls short (the ledge moved, a hit), the
//!   flight pulls up onto any ledge within reach in the normal mantle.
//! - **`"lift"`**: a tube, a volume of open air (no collider). Inside it gravity gives way to a gentle float up at
//!   `LIFT_V` to the **top** (the box's top), where the fighter hovers just above it until stepping out sideways
//!   onto the landing. Holding block floats down (the fighter has no crouch key). Walking out of the box's sides
//!   leaves the tube. A dead lift is an empty shaft with a `"ladder"` chain in it.
//! - **`"carrier"`**: a paternoster shaft, also a volume (no collider of its own). Cars loop round it: up its local
//!   −x half, across the top, down its +x half, across the bottom, each car as wide as half the shaft and as deep
//!   as it, `CAR_GAP` m of loop apart (at least two). **Path**: the loop's bottom and top are the box's bottom and
//!   top (the car's floor reaches them), so sink the bottom into the floor slab a little for a level step on.
//!   **Period**: loop length / `CAR_V` (a 4 m shaft 3 m wide: 11 m of loop, 11 s). A jammed carrier is static steps.
//!
//! Ramps are geometry only. All of it is driven by the tick and the fighter's inputs, so host and mirror agree.
use rapier3d::prelude::*;

use super::LOW;
use crate::core::{DT, GROUP, groups};
use crate::fighter::{G, STAND};
use crate::math::{Q4, V3, clamp, wrap, yaw_of};
use crate::places::Solid;
use crate::sim::Sim;

/// Seconds before a pulse pad throws again.
pub const PULSE_REST: f64 = 0.8;
/// How far ahead a pulse pad looks for its top, and how far past the top's lip it lands, m.
pub const PULSE_RANGE: f64 = 12.0;
pub const PULSE_IN: f64 = 1.0;
/// How far the arc's peak clears the higher of its two ends, m.
const PULSE_OVER: f64 = 1.2;
/// Floating up a lift, m/s; and down, holding block.
pub const LIFT_V: f64 = 3.0;
pub const LIFT_DOWN: f64 = 2.5;
/// A carrier's speed round its loop, m/s, and the loop between its cars, m.
pub const CAR_V: f64 = 1.0;
pub const CAR_GAP: f64 = 3.0;
/// A car's half thickness.
const CAR_HALF: f64 = 0.06;

/// Solids that are open air: the view draws them, the sim builds no collider for them.
pub fn volume(kind: &str) -> bool {
    kind == "lift" || kind == "carrier"
}

/// One carrier car: its shaft (an index into `Sim::deep_solids`), its place in the line, and its body.
#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub shaft: usize,
    pub k: usize,
    pub n: usize,
    pub body: RigidBodyHandle,
}

/// A point of the solid's box in the world, from its local frame.
fn world(s: &Solid, l: V3) -> V3 {
    V3::from_array(s.c) + l.apply_quaternion(Q4::from_array(s.q))
}
/// A world point in the solid's local frame.
fn local(s: &Solid, p: V3) -> V3 {
    (p - V3::from_array(s.c)).apply_quaternion(Q4::from_array(s.q).invert())
}

/// A carrier's cars: how many, and the length of the loop.
pub fn cars_of(s: &Solid) -> (usize, f64) {
    let lp = 4.0 * s.h[1] + 2.0 * s.h[0];
    (((lp / CAR_GAP).floor() as usize).max(2), lp)
}

/// Where car k of n stands at time t: the middle of its floor slab, and its half size. The view draws the same.
pub fn car_at(s: &Solid, k: usize, n: usize, t: f64) -> (V3, V3) {
    let (_, lp) = cars_of(s);
    let (hx, hy) = (s.h[0], s.h[1]);
    let tall = 2.0 * hy;
    let u = (t * CAR_V + lp * k as f64 / n as f64).rem_euclid(lp);
    let (x, y) = if u < tall {
        (-hx / 2.0, -hy + u)
    } else if u < tall + hx {
        (-hx / 2.0 + (u - tall), hy)
    } else if u < 2.0 * tall + hx {
        (hx / 2.0, hy - (u - tall - hx))
    } else {
        (hx / 2.0 - (u - 2.0 * tall - hx), -hy)
    };
    (
        world(s, V3::new(x, y - CAR_HALF, 0.0)),
        V3::new(hx / 2.0 - 0.04, CAR_HALF, s.h[2] - 0.04),
    )
}

impl Sim {
    /// The cars of every carrier in the place, as kinematic bodies (called by build_deep).
    pub fn build_gear(&mut self) {
        self.cars.clear();
        for (i, s) in self.deep_solids.clone().iter().enumerate() {
            if s.kind != "carrier" {
                continue;
            }
            let (n, _) = cars_of(s);
            for k in 0..n {
                let (p, h) = car_at(s, k, n, self.time);
                let body = self.world.insert_body(
                    RigidBodyBuilder::kinematic_position_based().pose(Pose::from_parts(p.r(), Q4::from_array(s.q).r())),
                );
                self.world.insert_collider(
                    ColliderBuilder::cuboid(h.x as f32, h.y as f32, h.z as f32)
                        .friction(0.9)
                        .collision_groups(groups(GROUP::GROUND, 0xffff)),
                    Some(body),
                );
                self.cars.push(Car { shaft: i, k, n, body });
            }
        }
    }
    /// Moves the cars to where the next physics step takes them (once a tick, before it).
    pub fn step_cars(&mut self) {
        for c in self.cars.clone() {
            let s = &self.deep_solids[c.shaft];
            let (p, _) = car_at(s, c.k, c.n, self.time);
            let q = Q4::from_array(s.q);
            self.world.bodies[c.body].set_next_kinematic_position(Pose::from_parts(p.r(), q.r()));
        }
    }

    /// The bound fighter in a lift or a pulse flight, or just thrown by a pad: true when that moved it this step
    /// (then nothing else does). Called by step_climb when not climbing.
    pub(super) fn step_gear(&mut self, v: V3) -> bool {
        let w = self.who;
        let f = &mut self.crew[w].f;
        f.climb.pulse -= DT;
        let root = V3::from(self.world.bodies[f.root].translation());
        if f.climb.fly.is_some() {
            return self.pulse_flight(root, v);
        }
        if let Some(i) = self.lift_round(root) {
            return self.float(i, root, v);
        }
        let f = &mut self.crew[w].f;
        if f.climb.float {
            f.climb.float = false;
            let b = &mut self.world.bodies[f.root];
            b.set_gravity_scale((G / 9.81) as f32, true);
        }
        let f = &self.crew[w].f;
        if f.climb.pulse <= 0.0
            && f.lift < 0.08
            && v.y < 0.5
            && let Some(i) = self.pad_under(root)
        {
            self.throw(i, root);
            return true;
        }
        false
    }

    /// The lift whose tube holds the body's centre (from its foot to a little over its top).
    fn lift_round(&self, root: V3) -> Option<usize> {
        let feet = root.y - STAND;
        self.deep_solids.iter().position(|s| {
            if s.kind != "lift" {
                return false;
            }
            let l = local(s, root.set_y(s.c[1]));
            let (bottom, top) = (s.c[1] - s.h[1], s.c[1] + s.h[1]);
            l.x.abs() <= s.h[0] && l.z.abs() <= s.h[2] && feet > bottom - 0.1 && feet < top + 0.6
        })
    }

    /// The pulse pad the feet are on.
    fn pad_under(&self, root: V3) -> Option<usize> {
        let feet = root.y - STAND;
        self.deep_solids.iter().position(|s| {
            if s.kind != "pulse" {
                return false;
            }
            let l = local(s, root.set_y(s.c[1]));
            let top = s.c[1] + s.h[1];
            l.x.abs() <= s.h[0] + 0.1 && l.z.abs() <= s.h[2] + 0.1 && (feet - top).abs() < 0.12
        })
    }

    /// Where pad i throws to: past the lip of the first higher top ahead, or straight on at its own height.
    pub fn pulse_target(&self, i: usize) -> V3 {
        let s = &self.deep_solids[i];
        let top = s.c[1] + s.h[1];
        let from = V3::from_array(s.c).set_y(top);
        let d = V3::new(0.0, 0.0, 1.0)
            .apply_quaternion(Q4::from_array(s.q))
            .set_y(0.0)
            .normalize();
        let look = top + PULSE_RANGE;
        let mut x = 0.5;
        while x <= PULSE_RANGE {
            let p = from.add_scaled(d, x);
            let gy = self.ground_at(p.x, p.z, look);
            if gy > top + LOW {
                let t = p.add_scaled(d, PULSE_IN);
                return t.set_y(self.ground_at(t.x, t.z, gy + 0.5));
            }
            x += 0.25;
        }
        from.add_scaled(d, PULSE_RANGE / 2.0)
    }

    /// Throws the bound fighter from pad i on its arc.
    fn throw(&mut self, i: usize, root: V3) {
        let to = self.pulse_target(i);
        let g = G * self.g_now.max(0.2);
        let feet = root.y - STAND;
        let peak = feet.max(to.y) + PULSE_OVER;
        let up = (2.0 * g * (peak - feet)).sqrt();
        let time = up / g + (2.0 * (peak - to.y) / g).sqrt();
        let flat = (to - root).set_y(0.0);
        let along = flat.scale(1.0 / time);
        let w = self.who;
        let f = &mut self.crew[w].f;
        f.climb.pulse = PULSE_REST;
        f.climb.fly = Some(flat.normalize());
        f.climb.fly_t = 0.0;
        f.climb.jumped = true; // a landing it meant: no hard-landing ring
        f.jumped = false;
        f.queued = None;
        let b = &mut self.world.bodies[f.root];
        b.set_linvel(along.set_y(up).r(), true);
        let p = root.set_y(feet);
        self.emit("pulse", ev!["p" => p, "to" => to]);
        self.move_shield(DT);
        self.hold_sword();
    }

    /// A pulse flight: no steering; a ledge that comes within reach is pulled up onto; it ends on landing.
    fn pulse_flight(&mut self, root: V3, v: V3) -> bool {
        let w = self.who;
        let f = &mut self.crew[w].f;
        f.climb.fly_t += DT;
        let d = f.climb.fly.expect("in a pulse flight");
        let fy = yaw_of(d);
        f.face_v += (clamp(wrap(fy - f.facing) * 16.0, -13.0, 13.0) - f.face_v) * 0.16;
        f.facing += f.face_v * DT;
        f.aim_yaw = f.facing;
        if f.climb.fly_t > 0.15 && f.lift <= 0.06 && v.y <= 0.5 {
            f.climb.fly = None;
            let p = f.pos;
            self.emit("land", ev!["p" => p, "hard" => false]);
            return false;
        }
        if v.y < 0.0
            && let Some(l) = self.ledge(root, d)
        {
            self.crew[w].f.climb.fly = None;
            self.begin_mantle(l, true, false); // fell short: pull up
            self.move_shield(DT);
            self.hold_sword();
            return true;
        }
        self.move_shield(DT);
        self.hold_sword();
        true
    }

    /// Floating in lift i: up to its top (down, holding block), drifting where the keys say.
    fn float(&mut self, i: usize, root: V3, v: V3) -> bool {
        let s = &self.deep_solids[i];
        let top = s.c[1] + s.h[1];
        let w = self.who;
        let f = &mut self.crew[w].f;
        let feet = root.y - STAND;
        let vy = if f.block {
            -LIFT_DOWN
        } else {
            clamp((top + 0.15 - feet) * 4.0, -LIFT_V, LIFT_V) // hover just over the top
        };
        let flat = f.wish.set_y(0.0).scale(2.5);
        let e = (8.0 * DT).min(1.0);
        let nv = V3::new(
            v.x + (flat.x - v.x) * e,
            v.y + (vy - v.y) * (6.0 * DT).min(1.0),
            v.z + (flat.z - v.z) * e,
        );
        if !f.climb.float {
            f.climb.float = true;
            f.climb.fall = 0.0;
            let p = root.set_y(feet);
            self.emit("lift", ev!["p" => p]);
        }
        let f = &mut self.crew[w].f;
        if f.wish.length_sq() > 0.01 {
            let fy = yaw_of(f.wish);
            f.face_v += (clamp(wrap(fy - f.facing) * 16.0, -13.0, 13.0) - f.face_v) * 0.16;
            f.facing += f.face_v * DT;
            f.aim_yaw = f.facing;
        }
        f.queued = None;
        let b = &mut self.world.bodies[f.root];
        b.set_gravity_scale(0.0, true);
        b.set_linvel(nv.r(), true);
        self.move_shield(DT);
        self.hold_sword();
        true
    }
}
