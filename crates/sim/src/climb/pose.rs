//! The climbing body, procedural like the rest of the fighter's pose (fighter.rs `pose_fighter`): the hands go to the
//! rungs or the lip and hold there while the body moves, the feet find rungs or the face, and the body leans into the
//! wall and is pulled up past the hands. Read from the game camera (about 50 degrees down): the arms reaching up, the
//! knee coming up onto the top, the hands taking rung after rung.
use std::f64::consts::PI;

use super::{Climb, How, RUNG, top_rung};
use crate::math::{UP, V3, clamp, ease, follow, frame, knee, turn_x, wrap, yaw_dir, yaw_of, yaw_q};
use crate::sim::Sim;

/// The height of the highest rung of the given parity (0 even, 1 odd) at or below y, from a ladder's foot; never above
/// its topmost rung (`top_rung`, where the view draws them); under the first, the floor.
pub fn rung(c: &Climb, y: f64, parity: i64) -> f64 {
    let mut k = (((y - c.foot) / RUNG).floor() as i64).min(top_rung(c.foot, c.lip));
    if k.rem_euclid(2) != parity {
        k -= 1;
    }
    if k < 1 {
        return c.foot;
    }
    c.foot + k as f64 * RUNG
}

/// Where a hand's fist closes on a ladder's rung at height y (the forearm's end is the middle of the fist): on the
/// rung's middle, `side` along it. Also a foot's hold: the ball of the foot on the rung, its sole on top (the foot's
/// point is under the ankle, `BALL` behind the ball); off the rungs, the floor out from the ladder's foot.
pub fn hold(c: &Climb, side: V3, y: f64, foot: bool) -> V3 {
    let mid = c
        .face
        .add_scaled(c.n, -c.thick)
        .add_scaled(side, if foot { 0.13 } else { 0.19 });
    if !foot {
        mid.set_y(y)
    } else if y <= c.foot {
        mid.add_scaled(c.n, 0.3).set_y(y)
    } else {
        mid.add_scaled(c.n, BALL).set_y(y + RUNG_R)
    }
}

/// From under the ankle to the ball of the foot (voxels.rs `foot`: its sole runs to 0.27 ahead of the ankle).
const BALL: f64 = 0.15;
/// Half a rung's height, as drawn.
const RUNG_R: f64 = 0.022;

/// A hand or foot moving to a new hold: quickly, along the straight way (kept, in `at`), and drawn swung out from the
/// wall by as much as is left of the way, so it comes off the old hold and settles exactly on the new one. (The swing
/// used to be added into `at` itself, and fed back: a held hand stood 0.25 m off its rung.)
fn reach(at: &mut V3, to: V3, out: V3, k: f64) -> V3 {
    *at = at.lerp(to, k);
    at.add_scaled(out, (at.distance_to(to) * 0.7).min(0.08))
}

impl Sim {
    /// The bound fighter's parts placed while it climbs (pose_fighter hands over to this).
    pub fn pose_climb(&mut self) {
        let w = self.who;
        let time = self.time;
        let f = &mut self.crew[w].f;
        let Some(mut c) = f.climb.now else { return };
        let fwd = yaw_dir(f.facing);
        let left = yaw_dir(f.facing + PI / 2.0);
        let feet = f.air;
        let n = c.n;
        let wall = n.negate();
        let root = f.pos.set_y(feet);
        let shoulder = feet + 1.8;
        let mut hand_to = [V3::ZERO; 2];
        let mut foot_to = [V3::ZERO; 2];
        let (lean, low, look);
        match c.how {
            How::Ladder | How::Mount => {
                // left hand on even rungs, right on odd, so they take turns; the feet the other way round. A hand reaches
                // to the rung about 0.8 m over its shoulder, near the arm's full length, and holds it while the body
                // pulls up past it, until it is about 0.2 m over the shoulder and reaches again. Fists close on the
                // rungs themselves and the balls of the feet stand on them (`hold`)
                let last = c.foot + top_rung(c.foot, c.lip) as f64 * RUNG;
                for (i, s) in [(0usize, 1.0f64), (1, -1.0)] {
                    let side = c.w.scale(s * if c.w.dot(left) > 0.0 { 1.0 } else { -1.0 });
                    hand_to[i] = if shoulder + 0.72 > last + RUNG {
                        // past the last rung: both hands onto the top, just behind the ladder, fists down on it
                        c.face
                            .add_scaled(n, -2.0 * c.thick - 0.25)
                            .add_scaled(side, 0.22)
                            .set_y(c.lip + 0.05)
                    } else {
                        hold(&c, side, rung(&c, shoulder + 0.72, i as i64), false)
                    };
                    foot_to[i] = hold(&c, side, rung(&c, feet + 0.32, 1 - i as i64), true);
                }
                lean = wall.scale(0.1);
                low = 0.04;
                look = root.add_scaled(wall, 1.0).set_y(shoulder + 0.4 * c.dir);
            }
            How::Mantle => {
                let u = clamp(c.t / c.dur, 0.0, 1.0);
                for (i, s) in [(0usize, 1.0f64), (1, -1.0)] {
                    let side = c.w.scale(s * if c.w.dot(left) > 0.0 { 1.0 } else { -1.0 });
                    // hands over the lip until the body is up, then back to the sides
                    let grip = c.face.add_scaled(wall, 0.14).add_scaled(side, 0.26).set_y(c.lip + 0.02);
                    let idle = root.add_scaled(side, 0.38).add_scaled(fwd, 0.15).set_y(feet + 0.95);
                    hand_to[i] = grip.lerp(idle, ease((u - 0.72) / 0.28));
                    // one foot up on the face, the other hanging; then the knee comes over and both feet onto the top
                    let hang = if i == 0 {
                        c.face
                            .add_scaled(n, 0.12)
                            .add_scaled(side, 0.13)
                            .set_y((feet + 0.45).min(c.lip - 0.1))
                    } else {
                        root.add_scaled(n, 0.05).add_scaled(side, 0.13).set_y(feet + 0.04)
                    };
                    let top = c
                        .stand
                        .add_scaled(side, 0.14)
                        .add_scaled(wall, if i == 0 { 0.1 } else { -0.05 });
                    let go = clamp((u - if i == 0 { 0.55 } else { 0.7 }) / 0.28, 0.0, 1.0);
                    let e = ease(go);
                    foot_to[i] = hang.lerp(top, e);
                    foot_to[i].y = hang.y + (c.lip - hang.y) * e + (PI * go).sin() * 0.28;
                }
                lean = wall.scale(0.15 + 0.5 * (PI * u).sin());
                low = 0.08 + 0.32 * (PI * clamp((u - 0.45) / 0.55, 0.0, 1.0)).sin();
                look = c.face.add_scaled(wall, 0.8).set_y(c.lip + 0.4);
            }
        }
        let (mut hand_at, mut foot_at) = ([V3::ZERO; 2], [V3::ZERO; 2]);
        for i in 0..2 {
            hand_at[i] = reach(&mut c.hands[i], hand_to[i], n, 0.32);
            foot_at[i] = reach(&mut c.feet[i], foot_to[i], n, 0.28);
        }
        f.look = f.look.lerp(look, 0.15);

        let mut hip = root.add_scaled(n, 0.04);
        hip.y = feet + 1.04 - low + (time * 2.4).sin() * 0.006;
        let tilt = UP.add_scaled(lean, 0.9).normalize();
        let pq = frame(UP.add_scaled(lean, 0.35).normalize(), fwd);
        let tq = frame(tilt, fwd);
        let mut set: Vec<(String, V3, crate::math::Q4)> = Vec::with_capacity(13);
        set.push(("pelvis".into(), hip, pq));
        let waist = hip.add_scaled(tilt, 0.16);
        set.push(("torso".into(), waist, tq));
        let neck = waist.add_scaled(tilt, 0.71);
        let lk = f.look - neck;
        let ly = clamp(wrap(yaw_of(lk) - f.facing), -1.3, 1.3);
        let lp = clamp(lk.y.atan2(lk.x.hypot(lk.z)), -0.5, 0.35);
        set.push(("head".into(), neck, tq.multiply(yaw_q(ly)).multiply(turn_x(-lp * 0.6))));
        for (si, s) in [(0usize, 1.0f64), (1, -1.0)] {
            let nm = if s > 0.0 { "L" } else { "R" };
            let sh = waist + V3::new(s * 0.47, 0.56, 0.0).apply_quaternion(tq);
            let mem = &mut f.limbs[si];
            let (kmid, kend) = knee(
                sh,
                hand_at[si],
                0.47,
                0.6,
                V3::new(s * 0.9, -0.7, -0.5).apply_quaternion(tq),
                Some(&mut mem.knee),
            );
            let u = follow(mem.u, (sh - kmid).normalize(), fwd);
            mem.u = Some(u);
            let fq = follow(mem.f, (kmid - kend).normalize(), wall);
            mem.f = Some(fq);
            set.push((format!("uarm{nm}"), sh, u));
            set.push((format!("farm{nm}"), kmid, fq));
            let hj = hip + V3::new(s * 0.15, -0.06, 0.0).apply_quaternion(pq);
            let ank = foot_at[si].add_scaled(UP, 0.135);
            let (lmid, lend) = knee(hj, ank, 0.47, 0.5, fwd.add_scaled(left, s * 0.25), None);
            set.push((format!("thigh{nm}"), hj, frame((hj - lmid).normalize(), fwd)));
            set.push((format!("shin{nm}"), lmid, frame((lmid - lend).normalize(), fwd)));
            set.push((format!("foot{nm}"), lend, yaw_q(f.facing)));
            // the gait keeps the feet, so walking starts from where they stand
            f.gait.feet[si].p = c.feet[si];
            f.gait.feet[si].yaw = f.facing;
        }
        f.climb.now = Some(c);
        for (k, p, q) in set {
            // a body plan beyond the biped (crate::plans) may lack some of these
            let Some(id) = f.parts.get(&k) else { continue };
            self.parts[id].place(p, q);
        }
        let w = self.who;
        self.pose_extras(w);
    }
}
