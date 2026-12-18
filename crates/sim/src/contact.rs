//! One rule for every meeting (src/contact.js). It never asks which move or which limb: only how much momentum changed
//! hands.
//!   1. The solver works out the push between whatever touched whatever.
//!   2. Each side takes that push divided by its own weight: a limb goes slack and is thrown, a body reels, a fighter
//!      loses footing.
//!   3. A committed move (leap, bash, dodge, run) has a course and a limited thrust holding it. Still near the course
//!      after the hit: it carries on through. Pushed too far off it: the move breaks, and the machine goes where the
//!      hit sent it.
use std::f64::consts::PI;

use crate::arms::{HARM, How};
use crate::core::{DT, PartId};
use crate::fighter::Clash;
use crate::math::{V3, clamp, ease, lerp, wrap, yaw_dir, yaw_of};
use crate::sim::Sim;

/// How easily a standing machine is moved by a push, by where it comes from: 0 is straight ahead, PI is behind.
/// It is braced for what is in front of it, less so beside it, and not at all behind its back.
#[allow(non_snake_case)]
pub mod GIVE {
    pub const FRONT: f64 = 1.0;
    pub const SIDE: f64 = 1.3;
    pub const BACK: f64 = 1.9;
}
pub fn give_at(angle: f64) -> f64 {
    let a = wrap(angle).abs();
    if a < PI / 2.0 {
        lerp(GIVE::FRONT, GIVE::SIDE, ease((a - 0.6) / 0.8))
    } else {
        lerp(GIVE::SIDE, GIVE::BACK, ease((a - 1.75) / 0.85))
    }
}

/// How easily the giant gives to a push, and which side took it: front | side | back | guard.
#[derive(Clone, Copy, Debug)]
pub struct Give {
    pub k: f64,
    pub at: &'static str,
}

impl Sim {
    /// The same question for both: a push arrives from this compass direction, is this machine set against it? A
    /// guard makes that side a front.
    pub fn monster_give(&self, from: f64) -> Give {
        let m = &self.monster;
        let rel = wrap(from - m.yaw);
        let held = m.act.as_ref().is_some_and(|a| {
            a.kind == "guard"
                && a.phase == "cock"
                && a.t > 0.1
                && rel * a.side as f64 > 0.2
                && rel * (a.side as f64) < 2.3
        });
        Give {
            k: if held { GIVE::FRONT } else { give_at(rel) },
            at: if held {
                "guard"
            } else if rel.abs() > 2.2 {
                "back"
            } else if rel.abs() > 1.0 {
                "side"
            } else {
                "front"
            },
        }
    }
    pub fn fighter_give(&self, from: f64) -> f64 {
        let f = self.f();
        if f.sh.up && wrap(from - f.sh.yaw).abs() < 0.9 {
            lerp(
                give_at(from - f.facing),
                GIVE::FRONT,
                if self.blocking() { 1.0 } else { 0.5 },
            )
        } else {
            give_at(from - f.facing)
        }
    }
    /// How much a block is worth. A shield that only came up by reflex stops grazes. One held on purpose stops more,
    /// and one pointed right at the blow stops nearly everything.
    pub fn guard_power(&self, from: f64) -> f64 {
        let f = self.f();
        let shield = f.arm == "sword";
        if !self.blocking() {
            return if shield { 0.3 } else { 0.12 };
        }
        let p = lerp(0.34, 1.0, 1.0 - ease((wrap(from - f.aim_yaw).abs() - 0.35) / 0.75));
        if shield { p } else { p * 0.7 }
    }

    /// Anything on the monster takes a push J (N s), from a blade, a shield or a body. None: the hull itself.
    pub fn struck(&mut self, part: Option<PartId>, j: f64) {
        let (attached, limb, mass, has_rb) = match part {
            Some(id) => {
                let p = &self.parts[id];
                (p.attached, p.limb, p.mass, p.rb.is_some())
            }
            None => (false, None, 0.0, false),
        };
        if attached && let Some(li) = limb {
            let m = &mut self.monster;
            let l = &mut m.limbs[li];
            l.jolt += j / (mass * 2.2);
            if l.jolt > 1.6 {
                l.numb = l.numb.max(clamp(l.jolt * 0.08, 0.12, 0.75));
                let jolt = l.jolt;
                if let Some(a) = &mut m.act
                    && jolt > 3.5
                    && a.limb == li
                    && a.phase != "cock"
                {
                    a.phase = "end";
                    a.t = 0.0;
                }
            }
        }
        if self.monster.alive && (part.is_none() || attached || !has_rb) {
            let k = self.monster_give(yaw_of(self.f().pos - self.monster.pos)).k;
            // what a limb takes, the body behind it takes softened
            self.monster.daze += ((j - 8.0).max(0.0) * k) / (1000.0 * if attached { 2.4 } else { 2.1 });
        }
    }

    /// A committed body arriving: all its momentum goes through whatever it struck and into the monster behind it, once
    /// per move.
    pub fn driven_home(&mut self, j: f64, dir: V3, at: V3) -> bool {
        let w = self.who;
        if self.crew[w].f.spent || !self.monster.alive {
            return false;
        }
        self.crew[w].f.spent = true;
        let mut n = dir.set_y(0.0);
        if n.length_sq() < 0.01 {
            n = (self.monster.pos - at).set_y(0.0);
        }
        let n = n.normalize();
        let give = self.monster_give(yaw_of(n) + PI);
        let j = j * give.k;
        let m = &mut self.monster;
        m.give = m.give.max(give.k);
        let push = n.set_y(0.12).scale(j);
        let at_y = m.pos.set_y(m.pos.y + 0.7);
        self.world.bodies[m.root].apply_impulse_at_point(push.r(), at_y.r(), true);
        m.daze += j / if self.crew[w].f.mode == "leap" { 3400.0 } else { 2700.0 };
        self.log.shove.push(give.at.to_string());
        self.emit("shove", ev!["p" => at, "J" => j, "where" => give.at]);
        true
    }

    /// After every physics step: everything that touched the bound fighter, and how hard. `before`: the root's speed
    /// before the step.
    pub fn contacts(&mut self, before: V3) {
        let w = self.who;
        self.crew[w].f.quiet += DT;
        let (root, kg, col, sh_col) = {
            let f = &self.crew[w].f;
            (f.root, f.kg, f.col, f.sh.col)
        };
        let dv = (V3::from(self.world.bodies[root].linvel()) - before).set_y(0.0);
        let hit = dv.length();
        let jj = hit * kg;
        if hit < 0.04 {
            return self.through_check();
        }
        struct Touch {
            part: Option<PartId>,
            w: f64,
        }
        let mut list: Vec<Touch> = Vec::new();
        let mut sum = 0.0;
        let mut shield = 0.0;
        let mut best = 0.0;
        let mut spot: Option<V3> = None;
        for c in [col, sh_col] {
            for pair in self.world.contact_pairs_with(c) {
                let o = if pair.collider1 == c {
                    pair.collider2
                } else {
                    pair.collider1
                };
                if o == self.ground || self.statics.contains(&o) {
                    continue; // floor, walls and machines are not blows
                }
                let mut wsum = 0.0;
                for mf in pair.solver_manifolds() {
                    for pt in &mf.points {
                        wsum += pt.data.impulse as f64;
                    }
                    if wsum > best && !mf.data.solver_contacts.is_empty() && !mf.points.is_empty() {
                        best = wsum;
                        // the first solver contact's point, in the world (JS solverContactPoint(0))
                        let c1 = &self.world.colliders[pair.collider1];
                        spot = Some(V3::from(c1.position() * mf.points[0].local_p1));
                    }
                }
                if wsum <= 0.0 {
                    continue;
                }
                sum += wsum;
                if c == sh_col {
                    shield += wsum;
                }
                list.push(Touch {
                    part: self.by_col.get(&o).copied(),
                    w: wsum,
                });
            }
        }
        if sum == 0.0 {
            return;
        }
        list.sort_by(|a, b| b.w.total_cmp(&a.w));
        for x in &list {
            self.struck(x.part, (jj * x.w) / sum);
        }
        let top = list[0].part;
        if top.is_some_and(|t| self.parts[t].z.is_some()) {
            let f = &self.crew[w].f;
            if f.mode == "bash" && shield > sum * 0.5 && f.sh.hit <= 0.0 && hit > 0.3 {
                let n = yaw_dir(f.sh.yaw);
                let p = f.sh.p.add_scaled(n, 0.1);
                let air = f.air > 0.2;
                self.emit(
                    "bash",
                    ev!["what" => "robot", "p" => p, "n" => n, "s" => hit, "air" => air],
                );
                self.crew[w].f.sh.hit = 0.3;
            }
            return;
        } // a robot is light: running or charging into one moves it, not the fighter. Its blows come through mobHits
        let (top_attached, top_limb, top_rb, top_was) = match top {
            Some(t) => {
                let p = &self.parts[t];
                (p.attached, p.limb, p.rb, p.was)
            }
            None => (false, None, None, None),
        };
        let what: String = match top {
            None => "body".into(),
            Some(_) if top_attached => self.monster.limbs[top_limb.unwrap()].name.into(),
            Some(_) => "debris".into(),
        };
        let push = yaw_of(dv) + PI;
        let (fpos, aim_yaw) = (self.crew[w].f.pos, self.crew[w].f.aim_yaw);
        let to = |v: V3| (v.x - fpos.x).atan2(v.z - fpos.z);
        let ways = [
            Some(push),
            spot.map(to),
            if top_attached {
                top_rb.map(|rb| to(V3::from(self.world.bodies[rb].center_of_mass())))
            } else {
                None
            },
        ];
        // a swipe shoves them sideways even when it comes from dead ahead: what counts is whether the guard faces the
        // thing that hit
        let from = ways.iter().fold(push, |a, b| match *b {
            Some(b) if wrap(b - push).abs() < 1.6 && wrap(b - aim_yaw).abs() < wrap(a - aim_yaw).abs() => b,
            _ => a,
        });
        let (on_shield, fresh) = {
            let f = &self.crew[w].f;
            (
                f.sh.up
                    && if f.arm == "sword" {
                        shield > sum * 0.5
                    } else {
                        wrap(from - aim_yaw).abs() < 1.15
                    },
                f.sh.hit <= 0.0,
            )
        };
        if hit > 0.3 && on_shield {
            let f = &self.crew[w].f;
            if f.sh.hit <= 0.0 {
                let n = yaw_dir(f.sh.yaw);
                let p = f.sh.p.add_scaled(n, 0.1);
                let bash = f.mode == "bash";
                let air = f.air > 0.2;
                self.log
                    .shield
                    .push(format!("{}{what}", if bash { "bash " } else { "block " }));
                self.emit(
                    if bash { "bash" } else { "block" },
                    ev!["what" => &what, "p" => p, "n" => n, "s" => hit, "air" => air],
                );
                self.crew[w].f.sh.hit_at = p;
            }
            self.crew[w].f.sh.hit = 0.3;
        } else if hit > 0.5 {
            let f = &self.crew[w].f;
            let (p, air) = (f.pos.set_y(1.1 + f.air), f.air > 0.2);
            self.emit("thud", ev!["p" => p, "s" => hit, "air" => air]);
        }
        let limb = if top_attached { top_limb } else { None };
        let idle = limb.is_some_and(|l| self.monster.limbs[l].kind != "leg" && !self.acting(l));
        let far = self.crew[w].f.pos.distance_to(self.monster.pos.set_y(0.0)) > 3.0; // brushing past a slack limb on the way in spends nothing
        if self.crew[w].f.mode == "bash" && what != "debris" && !(idle && far) {
            let (course, load, fpos, aim_yaw, kg) = {
                let f = &self.crew[w].f;
                (f.course, f.load, f.pos, f.aim_yaw, f.kg)
            };
            if self.driven_home(kg * before.set_y(0.0).length(), course, fpos.set_y(1.2)) {
                self.hurt(
                    HARM::BASH + 7.0 * load,
                    How {
                        kind: "blunt",
                        at: fpos.add_scaled(yaw_dir(aim_yaw), 1.2).set_y(1.5),
                        dir: course.set_y(0.1),
                        over: false,
                        size: 1.0 + 0.5 * load,
                    },
                );
            }
            if top_attached && let Some(l) = top_limb {
                let numb = &mut self.monster.limbs[l].numb;
                *numb = numb.max(0.35 + load * 0.6);
            }
        }
        let near = top_was.or(self.monster.was).unwrap_or(V3::ZERO).dot(yaw_dir(push)); // minus: it is coming at them
        if self.drive().is_none() && what != "debris" && near > -0.9 && !limb.is_some_and(|l| self.acting(l)) {
            self.crew[w].f.leant += 1;
            return;
        } // they walked into it or are leaning on it. That is no blow: it only stops them
        let own = self.drive().is_some_and(|c| dv.dot(c) < -hit * 0.6); // ran into it: braced for that. Struck from the side: not
        if idle && hit > 0.2 {
            let numb = &mut self.monster.limbs[limb.unwrap()].numb;
            *numb = numb.max(0.15);
        } // a limb with no move behind it just gets pushed aside
        if self.crew[w].f.mode == "bash" {
            self.crew[w].f.after = 0.6;
        } // still leaning into it for a moment
        self.contest(&what, hit, jj, idle);
        if !self.crew[w].f.up {
            return;
        }
        let braced = own || self.crew[w].f.after > 0.0 || idle;
        let k = {
            let f = &self.crew[w].f;
            if braced || on_shield || f.mode == "dodge" || f.air > 0.2 || what == "debris" {
                1.0
            } else {
                self.fighter_give(from)
            }
        };
        if k > 1.05 && hit > 0.3 {
            let f = &mut self.crew[w].f;
            f.give = f.give.max(k);
            let v = V3::from(self.world.bodies[root].linvel()).add_scaled(dv, k - 1.0);
            self.world.bodies[root].set_linvel(v.r(), true);
        } // nothing set against it: they go further
        if braced || !on_shield || what == "debris" {
            return self.shocked(
                dv,
                if braced {
                    0.2
                } else if on_shield {
                    0.35
                } else {
                    k
                },
            );
        }
        // A guard soaks up so much push within a short time. What comes on top of that gets through.
        let p = self.guard_power(from);
        let held = self.blocking();
        let soak = lerp(0.8, 7.5, clamp((p - 0.3) / 0.7, 0.0, 1.0));
        let sh = &mut self.crew[w].f.sh;
        let was = (sh.strain - soak).max(0.0);
        sh.strain += hit;
        let over = (sh.strain - soak).max(0.0) - was;
        if held && p > 0.62 {
            let v = V3::from(self.world.bodies[root].linvel()).add_scaled(dv, -0.75 * p);
            self.world.bodies[root].set_linvel(v.r(), true);
            if top_attached && let (Some(t), Some(l)) = (top, top_limb) {
                self.struck(Some(t), jj * 2.0);
                if self.monster.limbs[l].kind != "leg" {
                    let numb = &mut self.monster.limbs[l].numb;
                    *numb = numb.max(0.5 * p);
                    if let Some(a) = &mut self.monster.act
                        && a.limb == l
                        && a.phase == "go"
                    {
                        a.phase = "end";
                        a.t = 0.0;
                    }
                }
            }
            if fresh && hit > 0.25 {
                self.monster.rest = self.monster.rest.max(1.1);
                self.log.shield.push("solid".into());
                let f = &self.crew[w].f;
                let at = f.pos.add_scaled(yaw_dir(from), 0.9).set_y(1.2 + f.air);
                self.emit("solid", ev!["p" => at, "n" => yaw_dir(from), "what" => &what]);
            }
        } else if over > 0.1 && sh.broken <= 0.0 {
            sh.broken = if held { 0.3 } else { 0.55 };
            let shp = sh.p;
            self.log.shield.push(if held { "slipped" } else { "broken" }.into());
            self.emit("broken", ev!["p" => shp, "held" => held]);
            let v = V3::from(self.world.bodies[root].linvel()).add_scaled(dv, 0.5);
            self.world.bodies[root].set_linvel(v.r(), true);
        } // knocked out of the way
        self.shocked(dv, ((hit - over) * lerp(0.3, 0.08, p) + over * 0.95 * k) / hit);
    }

    /// The course the bound fighter is committed to right now, if any.
    pub fn drive(&self) -> Option<V3> {
        let f = self.f();
        if ["leap", "bash", "dodge", "thrust"].contains(&f.mode) {
            Some(f.course)
        } else {
            None
        }
    }
    pub fn contest(&mut self, what: &str, hit: f64, j: f64, slack: bool) {
        let Some(course) = self.drive() else { return };
        let w = self.who;
        let root = self.crew[w].f.root;
        let v = V3::from(self.world.bodies[root].linvel()).set_y(0.0);
        let f = &mut self.crew[w].f;
        f.quiet = 0.0;
        if f.clash.as_ref().is_none_or(|c| c.mode != f.mode) {
            f.clash = Some(Clash {
                mode: f.mode,
                what: what.to_string(),
                j: 0.0,
                top: 0.0,
            });
        }
        let c = f.clash.as_mut().unwrap();
        c.j += j;
        if hit > c.top {
            c.top = hit;
            c.what = what.to_string();
        }
        if slack && f.mode != "leap" {
            return;
        }
        if f.mode == "leap" && what == "body" && hit < 3.5 {
            f.course = v;
            return;
        } // arrived on the target: drop onto it
        let sp = course.length();
        let off = v.distance_to(course);
        if off
            < if f.mode == "leap" {
                1.3 + 0.28 * sp
            } else {
                0.9 + 0.25 * sp
            }
        {
            return;
        }
        let along = if sp > 0.1 { v.dot(course) / sp } else { 0.0 };
        let how = if along < sp * 0.3 && v.length() < sp * 0.45 {
            "stopped"
        } else {
            "deflected"
        };
        let mode = f.mode;
        let c = f.clash.take().unwrap();
        let (p, air) = (f.pos, f.air);
        self.log.contest.push(format!("{mode} {how} by {}", c.what));
        self.emit(
            how,
            ev!["mode" => mode, "what" => &c.what, "p" => p.set_y(air + 1.1), "J" => c.j],
        );
        let f = &mut self.crew[w].f;
        f.fell = false;
        f.t = 0.0;
        if mode == "leap" {
            if how == "stopped" {
                self.spring_off((p + course.set_length(0.8)).set_y(air + 1.0));
            } else {
                f.mode = "guard";
            }
        } else {
            f.mode = "recover";
            f.rest = -1.0;
        }
    }
    /// The touch is over and the move is still going: it won.
    pub fn through_check(&mut self) {
        let w = self.who;
        let f = &mut self.crew[w].f;
        if f.clash.is_none() || f.quiet < 0.05 {
            return;
        }
        let c = f.clash.take().unwrap();
        if c.j < 60.0 || c.what == "debris" {
            return;
        }
        let p = f.pos.set_y(f.air + 1.1);
        self.log.contest.push(format!("{} through {}", c.mode, c.what));
        self.emit(
            "through",
            ev!["mode" => c.mode, "what" => &c.what, "p" => p, "J" => c.j],
        );
    }
}
