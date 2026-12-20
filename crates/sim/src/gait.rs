//! Walking and running, for anything on two legs (src/gait.js). Distance drives the cycle, so planted feet never slide:
//! land on the heel, hold still while the body passes over, roll off the toe, swing through, land ahead.
use std::f64::consts::PI;

use crate::math::{V3, clamp, wrap, yaw_dir};

fn soft(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// A walker's legs. stride(v): ground covered by one full cycle. plant(v): share of it each foot is down.
/// lift(v): swing height. The rest are distances (m) and times (s), as in the JS LEGS tables.
#[derive(Clone, Copy, Debug)]
pub struct Legs {
    pub stride: fn(f64) -> f64,
    pub plant: fn(f64) -> f64,
    pub lift: fn(f64) -> f64,
    pub width: f64,
    pub narrow: f64,
    pub start: f64,
    pub full: f64,
    pub reach: f64,
    pub loose: f64,
    pub quick: f64,
    pub toe: f64,
    pub heel: f64,
    pub ball: f64,
    pub back: f64,
    pub sole: f64,
    /// 0..1, how much a run lifts the swinging foot like a sprinter's: the heel kicks up high behind first, then the
    /// knee drives it through (0 keeps the plain arc, as the robots and the monster walk)
    pub drive: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Foot {
    /// +1 left, -1 right
    pub s: f64,
    pub p: V3,
    pub from: V3,
    pub yaw: f64,
    pub pitch: f64,
    pub down: bool,
    pub tau: f64,
    pub done: bool,
    pub air: bool,
    /// pitch when it left the ground
    pub off: f64,
    /// whether it left the ground walking
    pub walk: bool,
}

#[derive(Clone, Debug)]
pub struct Gait {
    pub legs: Legs,
    /// the ground's height under the walker (only places with ground at any height change it)
    pub floor: f64,
    pub ph: f64,
    pub going: bool,
    pub v: f64,
    pub feet: [Foot; 2],
    /// the walker's size against the legs it was made with (1: as made). Stride, stance, reach, swing height and
    /// the ankle's height scale with it; speeds and the toe's and heel's turns do not (crate::body).
    pub k: f64,
}

impl Gait {
    pub fn new(legs: Legs, pos: V3, yaw: f64) -> Gait {
        let foot = |s| Foot {
            s,
            p: V3::ZERO,
            from: V3::ZERO,
            yaw,
            pitch: 0.0,
            down: true,
            tau: 1.0,
            done: false,
            air: false,
            off: 0.0,
            walk: false,
        };
        let mut g = Gait {
            legs,
            floor: 0.0,
            ph: 0.0,
            going: false,
            v: 0.0,
            feet: [foot(1.0), foot(-1.0)],
            k: 1.0,
        };
        g.place(pos, yaw, legs.width, 0.0);
        g
    }
    pub fn home(&self, f: &Foot, pos: V3, yaw: f64, width: f64, split: f64) -> V3 {
        pos.set_y(self.floor)
            .add_scaled(yaw_dir(yaw + PI / 2.0), f.s * width * self.k)
            .add_scaled(yaw_dir(yaw), f.s * split * self.k)
    }
    /// Both feet set down at once (JS place(pos, yaw, width = legs.width, split = 0)).
    pub fn place(&mut self, pos: V3, yaw: f64, width: f64, split: f64) {
        for k in 0..2 {
            let p = self.home(&self.feet[k], pos, yaw, width, split);
            let f = &mut self.feet[k];
            f.p = p;
            f.yaw = yaw;
            f.pitch = 0.0;
            f.down = true;
            f.done = true;
            f.air = false;
        }
        self.going = false;
    }
    pub fn beta(&self) -> f64 {
        (self.legs.plant)(self.v)
    }
    /// +1 as the body passes over a planted foot
    pub fn mid(&self) -> f64 {
        (4.0 * PI * (self.ph - self.beta() / 2.0)).cos() * self.go()
    }
    /// +1 over the left foot, -1 over the right
    pub fn side(&self) -> f64 {
        (2.0 * PI * (self.ph - self.beta() / 2.0)).cos() * self.go()
    }
    pub fn go(&self) -> f64 {
        if self.going {
            (self.v / self.legs.full).min(1.0)
        } else {
            0.0
        }
    }

    /// One step of the walk. Returns which feet landed this step ([left, right]); the JS called `landed(f)` for each
    /// as it happened, the caller now handles them after, in the same order.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, dt: f64, pos: V3, vel: V3, yaw: f64, width: f64, split: f64) -> [bool; 2] {
        let mut landed = [false; 2];
        let raw = vel.x.hypot(vel.z);
        self.v += (raw - self.v) * (dt * 14.0).min(1.0);
        let l = self.legs;
        let v = self.v;
        let dir = if raw > 0.05 {
            V3::new(vel.x / raw, 0.0, vel.z / raw)
        } else {
            yaw_dir(yaw)
        };
        let s_len = (l.stride)(v) * self.k;
        let along = dir.dot(yaw_dir(yaw));
        // going sideways or backwards there is no flight: one foot stays down until the other lands (a shuffle, not
        // a run, which would hop along on both feet); going forwards, the run as it is
        let side = clamp((0.6 - along) / 0.5, 0.0, 1.0);
        let b = (l.plant)(v);
        let b = b + (b.max(0.56) - b) * side;
        if !self.going && v > l.start {
            self.going = true;
            let back = if (self.feet[0].p - self.feet[1].p).dot(dir) < 0.0 {
                0.0
            } else {
                1.0
            };
            self.ph = (b + if back != 0.0 { 0.5 } else { 0.0 }) % 1.0;
            for f in &mut self.feet {
                f.done = false;
            }
        } else if self.going && v < l.start * 0.7 {
            self.going = false;
        }
        if self.going {
            self.ph = (self.ph + (v * dt) / s_len) % 1.0;
        }
        let go = self.go();
        for i in 0..2 {
            let other_down = self.feet[1 - i].down;
            let u = (self.ph + i as f64 * 0.5) % 1.0;
            let home = self.home(
                &self.feet[i],
                pos,
                yaw,
                if self.going { l.narrow } else { width },
                if self.going { 0.0 } else { split },
            );
            let going = self.going;
            let floor = self.floor;
            let k = self.k;
            let f = &mut self.feet[i];
            let off = home.distance_to(if f.down { f.p } else { home });
            if u < b {
                f.done = false;
            }
            if f.down
                && (if going {
                    (u >= b && !f.done) || off > l.reach * self.k
                } else {
                    other_down && off > l.loose * self.k
                })
            {
                f.down = false;
                f.tau = 0.0;
                f.from = f.p;
                f.off = f.pitch;
                f.walk = going;
            }
            if f.down {
                // planted: only the heel moves
                let k = if going { u / b } else { 0.3 };
                let mut want = 0.0;
                if going && along > 0.2 {
                    want = if k < 0.12 {
                        -l.heel * (1.0 - k / 0.12) * go
                    } else if k > 0.5 {
                        l.toe * soft(clamp((k - 0.5) / 0.5, 0.0, 1.0)) * go * along
                    } else {
                        0.0
                    };
                }
                f.pitch += (want - f.pitch) * (dt * 40.0).min(1.0);
                continue;
            }
            f.tau = (f.tau
                + dt * if going {
                    (v / s_len / (1.0 - b)).max(0.6 / l.quick)
                } else {
                    1.0 / l.quick
                })
            .min(1.0);
            let t = f.tau;
            let to = if going {
                home.add_scaled(dir, s_len * (b / 2.0 + (1.0 - t) * (1.0 - b)))
            } else {
                home
            };
            let r = if going {
                l.drive * clamp((v - 2.0) / 3.0, 0.0, 1.0)
            } else {
                0.0
            };
            let e = 0.45 * t + 0.55 * soft(t);
            let arc = (PI * t.powf(0.85)).sin();
            let arc = arc + ((PI * t.powf(0.6)).sin() * 1.3 - arc) * r;
            f.p = f.from.lerp(to, e);
            f.p.y = floor + arc * (l.lift)(if going { v } else { 0.0 }) * k;
            f.yaw += wrap(yaw - f.yaw) * (dt * 14.0).min(1.0);
            let end = if going && along > 0.2 { -l.heel * go } else { 0.0 };
            f.pitch = f.off + (end - f.off) * soft(clamp(t * 1.3, 0.0, 1.0));
            if t >= 1.0 {
                f.down = true;
                f.done = true;
                f.p.y = floor;
                landed[i] = true;
            }
        }
        landed
    }
    /// Where the ankle is: rolling onto the toe carries the heel up and forward, landing on the heel lifts the toe.
    pub fn ankle(&self, f: &Foot) -> V3 {
        let mut a = f.p;
        let p = f.pitch;
        let ll = self.k * if p > 0.0 { self.legs.ball } else { self.legs.back };
        let sole = self.legs.sole * self.k;
        a.y += sole * p.cos() + p.sin().abs() * ll;
        a.add_scaled(
            yaw_dir(f.yaw),
            if p > 0.0 {
                ll * (1.0 - p.cos()) + sole * p.sin()
            } else {
                0.0
            },
        )
    }
}
