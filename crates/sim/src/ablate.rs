//! The ablation laser (design doc: "The ablation laser"; art: concepts/out/weapons/07-laser-b.png). It replaces the
//! laser gun: the same hip-carried arm, still named "gun" in the sim (as the pinch is still "mallet"), now a cannon
//! coupled over the right forearm and aimed from the shoulder.
//!
//! - A pulse is short and thin and arrives at once. The light itself pushes nothing: it flashes a skin of the plate it
//!   lands on to vapour, and that jet blasting off the surface is what shoves. A robot is knocked back a step and
//!   flinches; one hit again while still staggering is thrown off its feet. The giant is pushed and dazed a little.
//! - A pulse that kills a robot goes straight through it and on, a little weaker, into whatever is behind: it can
//!   kill ABLATE::THROUGH in a line.
//! - Held, the pulse former loads a longer pulse (up to ABLATE::LOADED times a pulse's power): it throws a robot off
//!   its feet outright.
//! - Into the floor or a wall close by, the jet blasts the one who fired: aimed at your feet it launches you, up and
//!   away from where it hit; loaded, much higher.
//! - Every pulse heats the diode stack; the heat sink sheds it once firing stops. At full heat it shuts off and vents
//!   until it is cool enough to fire again.
//! - The harm is the plate burned away, a little per pulse: scorched and pitted first, the robot or giant killed in
//!   the end. It never takes a limb off.
use crate::arms::How;
use crate::core::{DT, MobId, Owner, PartId};
use crate::math::{UP, V3, clamp};
use crate::mobs::{MobHow, ROBOT_KG};
use crate::sim::Sim;

#[allow(non_snake_case)]
pub mod ABLATE {
    /// how far a pulse reaches (m)
    pub const RANGE: f64 = 40.0;
    /// heat a pulse adds (full heat is 1), and a full loaded one on top of that
    pub const HEAT: f64 = 0.13;
    pub const HEAT_LOADED: f64 = 0.3;
    /// heat the sink sheds per second once firing has stopped for COOL_AFTER seconds; and venting, when overheated
    pub const COOL: f64 = 0.4;
    pub const COOL_AFTER: f64 = 0.35;
    pub const VENT: f64 = 0.55;
    /// an overheated laser fires again once below this
    pub const READY: f64 = 0.3;
    /// a full loaded pulse against a pulse
    pub const LOADED: f64 = 3.0;
    /// harm per pulse (out of a robot's life and the giant's 200); a full loaded one does LOADED times this
    pub const HARM: f64 = 2.2;
    /// m/s a pulse shoves a robot back; and how fast one thrown off its feet goes
    pub const SHOVE: f64 = 2.6;
    pub const THROW: f64 = 7.0;
    /// a robot still staggering this long (s) after a pulse is thrown off its feet by the next
    pub const REELING: f64 = 0.7;
    /// how many robots one pulse can kill and go on through, and what of its power it keeps past each
    pub const THROUGH: usize = 3;
    pub const KEEP: f64 = 0.8;
    /// harm per pulse to a machine or a door: armour 2 stops a pulse, not a loaded one
    pub const MACHINE: f64 = 1.7;
    /// the giant's daze per pulse
    pub const DAZE: f64 = 0.3;
    /// m/s a pulse into the floor at your feet gives you, and how near (m) the hit must be to reach you at all
    pub const LIFT: f64 = 8.0;
    pub const NEAR: f64 = 3.2;
    /// what each unit of power over a pulse's adds to the lift: a full loaded pulse lifts about twice a pulse's
    pub const LOADED_LIFT: f64 = 0.55;
}

/// Every crew member's heat, by crew index.
#[derive(Clone, Debug, Default)]
pub struct Ablate {
    /// 0 (cold) to 1 (full: shut off)
    pub heat: Vec<f64>,
    /// shut off at full heat, venting until below ABLATE::READY
    pub hot: Vec<bool>,
    /// seconds since the last pulse
    pub since: Vec<f64>,
}

impl Ablate {
    fn fit(&mut self, n: usize) {
        if self.heat.len() < n {
            self.heat.resize(n, 0.0);
            self.hot.resize(n, false);
            self.since.resize(n, 1.0);
        }
    }
    pub fn heat(&self, c: usize) -> f64 {
        self.heat.get(c).copied().unwrap_or(0.0)
    }
    pub fn hot(&self, c: usize) -> bool {
        self.hot.get(c).copied().unwrap_or(false)
    }
}

/// What a pulse found first.
enum Met {
    Part(PartId),
    /// a wall, a machine, a floor: the static world; the machine's id, if it is one
    Solid(Option<String>),
    Nothing,
}

impl Sim {
    /// The heat sinks shed heat.
    pub fn step_ablate(&mut self) {
        let n = self.crew.len();
        self.ablate.fit(n);
        for c in 0..n {
            let a = &mut self.ablate;
            a.since[c] += DT;
            if a.hot[c] {
                a.heat[c] = (a.heat[c] - ABLATE::VENT * DT).max(0.0);
                if a.heat[c] < ABLATE::READY {
                    a.hot[c] = false;
                    if self.crew[c].f.arm == "gun" {
                        let p = self.crew[c].s.p;
                        self.emit("cooled", ev!["p" => p]);
                    }
                }
            } else if a.since[c] > ABLATE::COOL_AFTER {
                a.heat[c] = (a.heat[c] - ABLATE::COOL * DT).max(0.0);
            }
        }
    }

    /// The bound fighter's laser is shut off by its heat.
    pub fn overheated(&self) -> bool {
        self.ablate.hot(self.who)
    }

    /// One pulse from the bound fighter's laser. load: 0 for a pulse, up to 1 for a fully loaded one.
    pub fn pulse(&mut self, load: f64) {
        let w = self.who;
        self.ablate.fit(w + 1);
        let power = 1.0 + (ABLATE::LOADED - 1.0) * clamp(load, 0.0, 1.0);
        let (p, mut d) = self.muzzle();
        let to = (self.gun_aim() - p).normalize();
        if to.dot(d) > 0.9 {
            d = to;
        }
        let load = clamp(load, 0.0, 1.0);
        // the heat
        {
            let a = &mut self.ablate;
            a.since[w] = 0.0;
            a.heat[w] += ABLATE::HEAT + ABLATE::HEAT_LOADED * load;
            if a.heat[w] >= 1.0 {
                a.heat[w] = 1.0;
                a.hot[w] = true;
            }
        }
        if self.ablate.hot[w] {
            self.emit("overheat", ev!["p" => p]);
        }
        // the cannon kicks back in the arm
        let (srb, root) = (self.crew[w].s.rb, self.crew[w].f.root);
        self.world.bodies[srb].apply_impulse(d.scale(-24.0 * power).r(), true);
        if self.crew[w].f.air < 0.06 {
            self.world.bodies[root].apply_impulse(d.set_y(0.0).scale(-40.0 * power).r(), true);
        }
        // along the line: what it meets burns; a robot it kills it goes straight through, and on, weaker, to whatever
        // is behind
        let (mut from, mut left, mut now) = (p, ABLATE::RANGE, power);
        let mut killed: Vec<MobId> = Vec::new();
        let (mut end, mut hit) = (p.add_scaled(d, ABLATE::RANGE), false);
        for _ in 0..=ABLATE::THROUGH {
            let (at, n, met) = self.trace(from, d, left, &killed);
            end = at;
            if matches!(met, Met::Nothing) {
                break;
            }
            hit = true;
            // the jet: vapour blasting off the surface it landed on
            self.emit("ablate", ev!["p" => at, "n" => n, "power" => now, "load" => load]);
            match met {
                Met::Part(q) => match self.ablate_part(q, at, d, now) {
                    Some(z) => {
                        // out the far side of the one it killed: its back, looked for from beyond it (the kill burns
                        // a hole along the line, so it is not where the pulse goes on)
                        let back = at.add_scaled(d, 1.4);
                        let x = match self.cast(back, -d, 1.4) {
                            Some(c) if self.parts[c.part].z == Some(z) || self.parts[c.part].owner == Owner::D => c.p,
                            _ => at.add_scaled(d, 0.45),
                        };
                        self.emit("punch", ev!["p" => x.add_scaled(d, 0.1), "d" => d, "power" => now]);
                        killed.push(z);
                        left -= from.distance_to(at);
                        from = at;
                        now = (now * ABLATE::KEEP).max(1.0);
                        continue;
                    }
                    None => break,
                },
                Met::Solid(id) => {
                    if let Some(id) = id {
                        // a pulse is about a bolt's worth on machine plate: armour stops it, a loaded one gets through
                        self.hit_machine(&id, ABLATE::MACHINE * now, at, if now > 1.5 { "beam" } else { "bolt" });
                    }
                    self.blast_self(at, d, now);
                    break;
                }
                Met::Nothing => break,
            }
        }
        let through = killed.len();
        self.emit("pulse", ev!["a" => p, "b" => end, "p" => p, "power" => power, "load" => load, "hit" => hit, "through" => through as f64]);
    }

    /// What a pulse from `from` along `d` meets first within `len`, passing through the robots in `skip` (killed by it
    /// already) and the wreckage round them: where, the surface's normal, and what.
    fn trace(&self, from: V3, d: V3, len: f64, skip: &[MobId]) -> (V3, V3, Met) {
        let mut t0 = 0.0;
        let h = loop {
            let o = from.add_scaled(d, t0);
            let Some(h) = self.cast(o, d, len - t0) else { break None };
            let q = &self.parts[h.part];
            let wreck = q.z.is_some_and(|z| skip.contains(&z))
                || (!skip.is_empty() && q.owner == Owner::D && t0 < 2.0);
            if !wreck {
                break Some(crate::arms::Cast { t: h.t + t0, ..h });
            }
            t0 += h.t + 0.06;
            if t0 >= len {
                break None;
            }
        };
        let wall = self.solid_ray(from, d, h.as_ref().map_or(len, |h| h.t));
        let (mut end, mut n, mut met) = match (&h, &wall) {
            (_, Some(wall)) => (wall.p, wall.n, Met::Solid(self.owner_of(wall.bx.as_ref()))),
            (Some(h), None) => (h.p, -d, Met::Part(h.part)),
            _ => (from.add_scaled(d, len), -d, Met::Nothing),
        };
        if d.y < -0.01 && !self.deep {
            let t = -from.y / d.y;
            if t < from.distance_to(end) {
                end = from.add_scaled(d, t);
                n = UP;
                met = Met::Solid(None);
            }
        }
        (end, n, met)
    }

    /// A jet off the floor or a wall close by blasts the one who fired, away from where it hit: aimed at your feet,
    /// it launches you.
    fn blast_self(&mut self, at: V3, d: V3, power: f64) {
        let w = self.who;
        let f = &self.crew[w].f;
        let body = f.pos.set_y(f.gy + 0.9 + f.lift);
        let r = at.distance_to(body);
        if r > ABLATE::NEAR {
            return;
        }
        let near = 1.0 - r / ABLATE::NEAR;
        let k = ABLATE::LIFT * (1.0 + ABLATE::LOADED_LIFT * (power - 1.0)) * (0.6 + 0.4 * near);
        // away from where it hit, mostly up: the floor's jet rises
        let away = (body - at).normalize() - d;
        let mut push = away.normalize().scale(k);
        push.y = push.y.max(0.8 * k);
        let root = f.root;
        let v = V3::from(self.world.bodies[root].linvel());
        let up = push.y > 1.5;
        self.world.bodies[root].set_linvel((v + push).set_y(v.y.max(0.0) + push.y).r(), true);
        let f = &mut self.crew[w].f;
        if up {
            f.jumped = true;
            f.dove = false;
        }
        let p = f.pos;
        self.emit("launch", ev!["p" => p, "power" => k]);
    }

    /// The jet off a part: a robot's, the giant's, or something loose.
    /// The robot it killed, if it killed one.
    fn ablate_part(&mut self, q: PartId, at: V3, d: V3, power: f64) -> Option<MobId> {
        let harm = ABLATE::HARM * power;
        let (z, gone) = (self.parts[q].z, self.parts[q].gone);
        if let Some(z) = z
            && self.mobs.get(z).alive
            && !gone
        {
            self.scorch_mob(q, at, 0.1 + 0.06 * power);
            let (mode, t) = {
                let m = self.mobs.get(z);
                (m.mode, m.t)
            };
            let reeling = mode == "recoil" && t < ABLATE::REELING;
            self.hurt_mob(z, harm, MobHow { kind: "pierce", at, dir: d, n: None, part: Some(q), size: 0.2 });
            let m = self.mobs.get(z);
            if !m.alive {
                return Some(z);
            }
            if m.rag || m.crawl {
                return None;
            }
            let flat = d.set_y(0.0).normalize();
            if power > 1.8 || reeling {
                // off its feet
                let v = flat.scale(ABLATE::THROW * (0.6 + 0.4 * power / ABLATE::LOADED)).set_y(2.5 + 0.8 * power);
                self.knock_mob(z, v);
            } else {
                let root = m.root;
                self.mob_set(z, "recoil");
                let m = self.mobs.get_mut(z);
                m.jerk = 1.0;
                m.grab = 0.0;
                self.world.bodies[root].apply_impulse(flat.scale(ROBOT_KG * ABLATE::SHOVE * power).r(), true);
            }
            return None;
        }
        if let Some(rb) = self.parts[q].rb {
            let j = d.scale((self.parts[q].mass * 4.0).min(120.0) * power);
            self.world.bodies[rb].apply_impulse_at_point(j.r(), at.r(), true);
        }
        let live = self.monster.alive && self.parts[q].owner == Owner::M && (self.parts[q].limb.is_none() || self.parts[q].attached);
        if live {
            let mr = self.monster.root;
            self.world.bodies[mr].apply_impulse(d.set_y(0.0).scale(700.0 * power).r(), true);
            self.monster.daze += ABLATE::DAZE * power;
            self.struck(Some(q), 30.0 * power);
            self.hurt(harm, How { kind: "pierce", at, dir: d, over: false, size: 0.4 + 0.15 * power });
            if self.arms.finish.is_some() {
                return None;
            }
        }
        // the plate burned away: a shallow pit
        self.bore(at.add_scaled(d, -0.1), d, 0.1 + 0.05 * power, 0.22 + 0.08 * power, false);
        None
    }
}
