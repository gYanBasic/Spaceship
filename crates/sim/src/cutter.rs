//! The cutter: a robot rank (body::Tune::robot_ranks, with Cfg::mixed_robots), one of the ship's hull-cutting robots,
//! turned like the rest. It is wide awake and quick on its feet where the others shamble, and its right forearm is a
//! cutting laser with the hand inside it (kit::cutter_arm).
//!
//! It keeps its distance: it runs in from afar, backs off when you come close, and in between circles you. When its
//! laser has cooled and nothing stands between you, it plants its feet and aims, a faint red line on you for a moment
//! (the tell), then cuts: a short beam that follows you only slowly, so a step aside takes you out of it. The first
//! touch of each beam is a hit (it wears the part it strikes, as a robot's swipe does) and a small shove; a dodge goes
//! through it, and a shield raised toward it stops it. Whatever else is in the line is burnt: another robot standing
//! in the way, the floor, a wall. Come right up to it and it claws like the others. Cut off its right forearm and it
//! has no laser: it walks in and claws like the rest.
//!
//! All the numbers that decide how it feels are in `cut`.
use std::f64::consts::PI;

use crate::core::{DT, MobId, Owner};
use crate::math::{V3, wrap, yaw_dir, yaw_of};
use crate::mobs::{MOB_R, MobHow};
use crate::sim::Sim;

pub mod cut {
    /// how fast it runs (m/s), against a shambling robot's 0.8 to 1.3; each cutter runs at 0.92 to 1.1 of it
    pub const RUN: f64 = 2.4;
    /// the distances it keeps (m): closer than NEAR it backs off, past FAR it runs in; between, it circles you
    pub const NEAR: f64 = 3.5;
    pub const FAR: f64 = 8.5;
    /// how far its beam reaches (m), and how close it must be to start aiming
    pub const RANGE: f64 = 16.0;
    pub const SHOOT: f64 = 11.0;
    /// seconds of the aim (the tell), and of the beam
    pub const AIM: f64 = 0.6;
    pub const FIRE: f64 = 0.45;
    /// how fast the aim follows you while aiming, and while the beam is on (rad/s)
    pub const TRACK_AIM: f64 = 3.0;
    pub const TRACK_FIRE: f64 = 0.45;
    /// seconds before it aims again after a beam: the least, and up to this much more at random
    pub const COOL: f64 = 1.8;
    pub const COOL_MORE: f64 = 1.4;
    /// how hard a hit shoves you (m/s)
    pub const SHOVE: f64 = 0.8;
    /// life a beam burns out of another robot in its way, per second
    pub const BURN: f64 = 6.0;
    /// how often it changes which way it circles (on average, s)
    pub const FLIP: f64 = 3.0;
}

/// A cutter's laser: where it points, the line it draws this step, and what it is doing.
#[derive(Clone, Copy, Debug)]
pub struct Laser {
    /// which way it points (a unit direction)
    pub aim: V3,
    /// the lens (from the last pose), and where the line ends
    pub a: V3,
    pub b: V3,
    /// the aim line, 0 (none) to 1 (fully shown); the view draws it faint while aiming
    pub show: f64,
    /// the beam is on
    pub firing: bool,
    /// this beam has already hit someone
    pub struck: bool,
    /// seconds until it may aim again
    pub cool: f64,
    /// which way it circles you, +1 or -1
    pub side: f64,
    /// steps of this beam
    pub n: u32,
}

impl Laser {
    pub fn new(seed: f64) -> Laser {
        Laser {
            aim: V3::new(0.0, 0.0, 1.0),
            a: V3::ZERO,
            b: V3::ZERO,
            show: 0.0,
            firing: false,
            struck: false,
            cool: 1.0 + seed % 1.5,
            side: if seed % 2.0 < 1.0 { 1.0 } else { -1.0 },
            n: 0,
        }
    }
    /// Off: no line, no beam.
    pub fn idle(&mut self) {
        self.show = 0.0;
        self.firing = false;
    }
}

/// `a` turned toward `b` (both unit directions) by at most `max` radians.
fn turn_to(a: V3, b: V3, max: f64) -> V3 {
    let ang = a.dot(b).clamp(-1.0, 1.0).acos();
    if ang <= max || ang < 1e-6 {
        return b;
    }
    a.lerp(b, max / ang).normalize()
}

impl Sim {
    /// Whether this robot can shoot: a cutter on its feet with its laser arm still on.
    pub fn can_cut(&self, zid: MobId) -> bool {
        let z = self.mobs.get(zid);
        z.laser.is_some() && !z.crawl && z.parts.get("farmR").is_some()
    }

    /// Where the lens is, from the forearm as it was just posed (at `mid`, turned `q`).
    pub(crate) fn aim_lens(&mut self, zid: MobId, mid: V3, q: crate::math::Q4) {
        let Some(p) = self.mobs.get(zid).parts.get("farmR") else {
            return;
        };
        let k = self.parts[p].grid.k;
        let a = mid + V3::new(0.0, -crate::kit::CUTTER_LENS * k, 0.0).apply_quaternion(q);
        if let Some(l) = &mut self.mobs.get_mut(zid).laser {
            l.a = a;
        }
    }

    /// The bound fighter's chest, where a cutter aims.
    fn chest(&self) -> V3 {
        let f = self.f();
        f.pos.set_y(1.15 + f.air)
    }

    /// The line from `a` along `d`: the first part it meets (never the cutter's own), else the wall or floor it ends
    /// on. Returns where it ends, the part, and whether it ended on something solid.
    fn laser_line(&self, zid: MobId, a: V3, d: V3) -> (V3, Option<crate::arms::Cast>, bool) {
        let h0 = self.cast_past(a, d, cut::RANGE, |p| p.z == Some(zid));
        let wall = self.solid_ray(a, d, h0.map_or(cut::RANGE, |h| h.t));
        let h = if wall.is_some() { None } else { h0 };
        let mut end = match (&h, &wall) {
            (Some(h), _) => h.p,
            (None, Some(w)) => w.p,
            _ => a.add_scaled(d, cut::RANGE),
        };
        let mut solid = h.is_some() || wall.is_some();
        if d.y < -0.01 && !self.deep {
            let t = -a.y / d.y;
            if t < a.distance_to(end) {
                end = a.add_scaled(d, t);
                solid = true;
            }
        }
        (end, h, solid)
    }

    /// Which fighter a part belongs to, if any.
    fn fighter_of(&self, q: crate::core::PartId) -> Option<usize> {
        if self.parts[q].owner != Owner::F {
            return None;
        }
        (0..self.crew.len())
            .find(|&c| self.crew[c].f.parts.ids().contains(&q))
            .or(Some(self.who))
    }

    /// A cutter on its feet with its laser: run in, keep away, circle, aim and cut. Returns the heading it turns to,
    /// how fast it turns, and the velocity it wants.
    pub(crate) fn think_cutter(&mut self, zid: MobId, to: V3, dist: f64, face: f64, near: bool) -> (f64, f64, V3) {
        let (mode, t, pos, pace, rest) = {
            let z = self.mobs.get(zid);
            (z.mode, z.t, z.pos, z.pace, z.rest)
        };
        let chest = self.chest();
        match mode {
            "aim" => {
                // feet planted, turning to you, the laser following you quickly: the faint line is the tell
                let l = self.mobs.get(zid).laser.unwrap();
                let want = (chest - l.a).normalize();
                let aim = turn_to(l.aim, want, cut::TRACK_AIM * DT);
                let (b, _, _) = self.laser_line(zid, l.a, aim);
                let l = self.mobs.get_mut(zid).laser.as_mut().unwrap();
                (l.aim, l.b, l.show) = (aim, b, (t / 0.15).min(1.0));
                if t > cut::AIM {
                    self.mob_set(zid, "fire");
                    let l = self.mobs.get_mut(zid).laser.as_mut().unwrap();
                    (l.firing, l.struck, l.n) = (true, false, 0);
                    let a = l.a;
                    self.emit("zbeam", ev!["p" => a]);
                }
                (yaw_of(to), 2.5, V3::ZERO)
            }
            "fire" => {
                let l = self.mobs.get(zid).laser.unwrap();
                let want = (chest - l.a).normalize();
                let aim = turn_to(l.aim, want, cut::TRACK_FIRE * DT);
                self.mobs.get_mut(zid).laser.as_mut().unwrap().aim = aim;
                self.cut_step(zid);
                if t > cut::FIRE {
                    let more = self.random() * cut::COOL_MORE;
                    self.mob_set(zid, "walk");
                    let l = self.mobs.get_mut(zid).laser.as_mut().unwrap();
                    l.idle();
                    l.cool = cut::COOL + more;
                }
                (yaw_of(to), 0.8, V3::ZERO)
            }
            _ => {
                let speed = cut::RUN * (0.92 + 0.18 * ((pace - 0.8) / 0.45));
                let up = self.f().up;
                // in the ship, the way to a fighter in another room goes through the doors
                let way = self
                    .map
                    .as_ref()
                    .map(|m| m.route(pos, chest.set_y(0.0), MOB_R, self.mobs.get(zid).keys.as_deref()));
                let detour = way.filter(|w| !w.direct);
                let toward = to.normalize();
                let side = self.mobs.get(zid).laser.unwrap().side;
                let (goal, mut go) = if let Some(w) = &detour {
                    let g = (w.p - pos).set_y(0.0).normalize();
                    (yaw_of(g), g)
                } else if dist > cut::FAR {
                    (yaw_of(to), toward)
                } else if dist < cut::NEAR {
                    (
                        yaw_of(to),
                        toward
                            .scale(-0.8)
                            .add_scaled(yaw_dir(yaw_of(to) + side * PI / 2.0), 0.3),
                    ) // backs off, facing you
                } else {
                    // round you, drifting toward the middle of the band
                    let mid = 0.5 * (cut::NEAR + cut::FAR);
                    let round = yaw_dir(yaw_of(to) + side * PI / 2.0);
                    (
                        yaw_of(to),
                        round
                            .scale(0.65)
                            .add_scaled(toward, ((dist - mid) / (cut::FAR - cut::NEAR)) * 1.2),
                    )
                };
                // keep clear of the other robots and of the giant
                for &o in &self.mobs.live {
                    let om = self.mobs.get(o);
                    if o != zid && om.alive {
                        let d = (pos - om.pos).set_y(0.0);
                        let r = d.length();
                        if r < 1.2 && r > 0.01 {
                            go = go.add_scaled(d, ((1.2 - r) / r) * 1.2);
                        }
                    }
                }
                let m = &self.monster;
                if m.alive {
                    let d = (pos - m.pos).set_y(0.0);
                    let r = d.length();
                    if r < 4.5 {
                        go = go.add_scaled(d, ((4.5 - r) / r) * 0.8);
                    }
                }
                let go = if go.length() > 1.0 { go.normalize() } else { go };
                // heading off while it turns: slower
                let off = wrap(yaw_of(go) - self.mobs.get(zid).yaw).abs();
                let go = go.scale(speed * if detour.is_some() && off > 1.1 { 0.3 } else { 1.0 });
                if self.random() < DT / cut::FLIP {
                    let l = self.mobs.get_mut(zid).laser.as_mut().unwrap();
                    l.side = -l.side;
                }
                let cool = self.mobs.get(zid).laser.unwrap().cool;
                if near && rest <= 0.0 {
                    self.mob_set(zid, "reach"); // you came right up to it: it claws like the rest
                } else if up
                    && cool <= 0.0
                    && detour.is_none()
                    && dist < cut::SHOOT
                    && face.abs() < 0.4
                    && self.clear_shot(zid)
                {
                    self.mob_set(zid, "aim");
                    let l = self.mobs.get_mut(zid).laser.as_mut().unwrap();
                    l.aim = yaw_dir(yaw_of(to)); // from straight ahead, so the arm comes up onto you
                }
                (
                    goal,
                    3.0,
                    if detour.is_some() || dist > cut::FAR {
                        go
                    } else {
                        go.scale(0.85)
                    },
                )
            }
        }
    }

    /// Whether the first thing between this cutter's lens and the bound fighter is the fighter.
    fn clear_shot(&self, zid: MobId) -> bool {
        let a = self.mobs.get(zid).laser.unwrap().a;
        let d = (self.chest() - a).normalize();
        let (_, h, _) = self.laser_line(zid, a, d);
        h.is_some_and(|h| self.fighter_of(h.part).is_some())
    }

    /// One step of a cutter's beam: where it runs, and what it burns.
    fn cut_step(&mut self, zid: MobId) {
        let l = self.mobs.get(zid).laser.unwrap();
        let (a, d) = (l.a, l.aim);
        let (end, h, solid) = self.laser_line(zid, a, d);
        let n = {
            let l = self.mobs.get_mut(zid).laser.as_mut().unwrap();
            l.b = end;
            l.n += 1;
            l.n
        };
        let sparks = n.is_multiple_of(4);
        let Some(h) = h else {
            if solid && sparks {
                self.emit("burn", ev!["p" => end, "n" => -d]);
            }
            return;
        };
        let q = h.part;
        if let Some(c) = self.fighter_of(q) {
            if !self.mobs.get(zid).laser.unwrap().struck {
                self.mobs.get_mut(zid).laser.as_mut().unwrap().struck = true;
                self.laser_hits(zid, c, h.p, d);
            }
            if sparks {
                self.emit("burn", ev!["p" => h.p, "n" => -d]);
            }
            return;
        }
        // another robot in the way takes the beam
        if let Some(o) = self.parts[q].z
            && o != zid
            && self.mobs.get(o).alive
            && !self.parts[q].gone
        {
            self.hurt_mob(
                o,
                cut::BURN * DT,
                MobHow {
                    kind: "pierce",
                    at: h.p,
                    dir: d,
                    n: None,
                    part: Some(q),
                    size: 0.2,
                },
            );
            if sparks {
                self.scorch_mob(q, h.p, 0.14);
                self.emit("burn", ev!["p" => h.p, "n" => -d]);
            }
            return;
        }
        // anything loose is pushed a little; the giant shrugs it off
        if let Some(rb) = self.parts[q].rb {
            let j = d.scale(self.parts[q].mass * 2.0 * DT);
            self.world.bodies[rb].apply_impulse_at_point(j.r(), h.p.r(), true);
        }
        if sparks {
            self.emit("burn", ev!["p" => h.p, "n" => -d]);
        }
    }

    /// A cutter's beam reached fighter `c`, from along `d`. A dodge goes through it, a shield raised toward it stops
    /// it; otherwise it is a hit: wear on a part, and a shove.
    fn laser_hits(&mut self, zid: MobId, c: usize, at: V3, d: V3) {
        let was = self.who;
        self.bind(c);
        let zpos = self.mobs.get(zid).pos;
        let (fpos, up, mode, arm, sh_up, sh_broken, sh_yaw, air, root, kg) = {
            let f = &self.crew[c].f;
            (
                f.pos,
                f.up,
                f.mode,
                f.arm,
                f.sh.up,
                f.sh.broken,
                f.sh.yaw,
                f.air,
                f.root,
                f.kg,
            )
        };
        let from = yaw_of(zpos - fpos);
        if !up || mode == "dodge" {
            self.bind(was);
            return;
        }
        if arm == "sword" && sh_up && sh_broken <= 0.0 && wrap(from - sh_yaw).abs() < 1.0 {
            self.crew[c].f.sh.hit = 0.3;
            self.log.shield.push("block laser".into());
            self.emit(
                "block",
                ev!["what" => "laser", "p" => at, "n" => yaw_dir(from), "s" => 1.0, "air" => air > 0.2],
            );
            self.bind(was);
            return;
        }
        let k = self.fighter_give(from);
        let dv = d.set_y(0.0).normalize().scale(cut::SHOVE);
        self.world.bodies[root].apply_impulse(dv.scale(k * kg).r(), true);
        self.shocked(dv, k);
        self.log.robot_hits += 1;
        self.emit("zhit", ev!["p" => at, "what" => "laser"]);
        self.bind(was);
    }
}

#[cfg(test)]
mod tests {
    use crate::core::MobId;
    use crate::math::V3;
    use crate::sim::{Cfg, Sim};

    /// An arena with the fighter and no robots of its own; robots come only as the test places them.
    fn arena() -> Sim {
        let mut s = Sim::new(Cfg {
            mobs: 0,
            foe: "none".into(),
            mixed_robots: true,
            ..Cfg::default()
        });
        s.start_body(0);
        s
    }
    /// A robot of this rank, awake, at `at` from the fighter.
    fn place(s: &mut Sim, rank: &'static str, at: V3) -> MobId {
        s.body.tune.robot_ranks = vec![(rank, 1.0)];
        let f = s.crew[0].f.pos;
        s.spawn_mob(false, Some(f + at)).expect("a robot")
    }
    fn run(s: &mut Sim, n: usize) {
        for _ in 0..n {
            s.bind(0);
            s.step();
            s.events.clear();
        }
    }
    fn gap(s: &Sim, z: MobId) -> f64 {
        (s.mobs.get(z).pos - s.crew[0].f.pos).set_y(0.0).length()
    }

    /// From afar, a cutter closes in much faster than a shambling robot does.
    #[test]
    fn a_cutter_outruns_a_shambler() {
        let mut s = arena();
        let slow = place(&mut s, "soldier", V3::new(-16.0, 0.0, 0.0));
        let quick = place(&mut s, "cutter", V3::new(16.0, 0.0, 0.0));
        let (s0, q0) = (gap(&s, slow), gap(&s, quick));
        run(&mut s, 240);
        let (ds, dq) = (s0 - gap(&s, slow), q0 - gap(&s, quick));
        assert!(dq / 2.0 > 1.9, "the cutter runs: {:.2} m/s", dq / 2.0);
        assert!(
            dq > 1.8 * ds,
            "faster than the shambler: {dq:.2} m against {ds:.2} m in 2 s"
        );
    }

    /// Standing still in the open, the fighter is aimed at (a tell first), then cut, and the hit counts.
    #[test]
    fn a_cutter_aims_then_cuts() {
        let mut s = arena();
        let z = place(&mut s, "cutter", V3::new(0.0, 0.0, 7.0));
        let hits = s.log.robot_hits;
        let (mut aimed, mut fired, mut aim_first) = (false, false, false);
        for _ in 0..120 * 8 {
            run(&mut s, 1);
            let m = s.mobs.get(z);
            aimed |= m.mode == "aim";
            if m.mode == "fire" && !fired {
                fired = true;
                aim_first = aimed;
                let l = m.laser.unwrap();
                assert!(
                    l.firing && l.a.y > 0.6 && l.a.y < 1.8,
                    "the lens is at the arm: {:?}",
                    l.a
                );
            }
            if s.log.robot_hits > hits {
                break;
            }
        }
        assert!(fired && aim_first, "it aims before it fires");
        assert!(s.log.robot_hits > hits, "the beam hits a fighter who stands still");
        // it keeps its distance
        assert!(gap(&s, z) > 2.5, "it kept away: {:.2} m", gap(&s, z));
    }

    /// Its laser goes with its right forearm: without it, it walks in like the rest.
    #[test]
    fn no_forearm_no_laser() {
        let mut s = arena();
        let z = place(&mut s, "cutter", V3::new(0.0, 0.0, 7.0));
        assert!(s.can_cut(z));
        s.sever_mob(z, "farmR", V3::new(1.0, 0.0, 0.0));
        assert!(!s.can_cut(z));
        for _ in 0..120 * 4 {
            run(&mut s, 1);
            assert!(
                !matches!(s.mobs.get(z).mode, "aim" | "fire"),
                "it has nothing to shoot with"
            );
        }
    }
}
