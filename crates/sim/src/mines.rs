//! Sticky mines (src/mines.js): lobbed from a launcher, stuck to whatever they touch first, and gone off after a short
//! fuse (or all at once on E).
//!
//! The blast is a shockwave that runs outward. Whatever its front reaches is thrown straight away from the blast,
//! harder the nearer it was: one rule for the giant, the robots, loose pieces, other mines and the fighter alike.
//!
//! Ported in full. The robots' side (knock_mob, hurt_mob) and the ship's (blast_machines) come through
//! `arms::StandIn` until mobs.rs and ship.rs land them.
use std::f64::consts::PI;

use crate::arms::{HARM, How, StandIn};
use crate::core::{DT, MobId, Owner, PartId};
use crate::math::{UP, V3, clamp, yaw_of};
use crate::mobs::{KNOCK, ROBOT_KG};
use crate::sim::Sim;

/// fuse: seconds from sticking to going off. r: how far the shockwave carries (m). wave: how fast its front runs out
/// (m/s). most: mines in the field at once; one more sets off the oldest. kick: change of speed (m/s) for a
/// fighter-sized body right at the blast; it falls away to nothing at r. giant: the giant's push right at the blast
/// (N s), before facing.
#[allow(non_snake_case)]
pub mod MINE {
    pub const FUSE: f64 = 1.4;
    pub const R: f64 = 3.4;
    pub const WAVE: f64 = 26.0;
    pub const MOST: usize = 6;
    pub const KICK: f64 = 9.0;
    pub const GIANT: f64 = 4200.0;
}
const G: f64 = 9.81;

#[derive(Clone, Debug)]
pub struct Mine {
    pub id: u32,
    pub by: usize,
    pub p: V3,
    pub pp: V3,
    pub v: V3,
    pub t: f64,
    pub fuse: f64,
    /// the part it stuck to, and where on it (local)
    pub part: Option<PartId>,
    pub l: Option<V3>,
    /// the face it stuck to (local to the part: JS `ln`)
    pub ln: Option<V3>,
    /// the face it stuck to
    pub n: Option<V3>,
    pub ground: bool,
    pub gone: bool,
    /// set off on E: it goes off in the air too
    pub armed: bool,
    /// who it is to a shockwave's `done` list (JS compared the objects). Mines::push sets it.
    pub key: u64,
}

impl Mine {
    /// A mine at p, moving at v, with the full fuse and stuck to nothing.
    pub fn new(id: u32, by: usize, p: V3, v: V3) -> Mine {
        Mine {
            id,
            by,
            p,
            pp: p,
            v,
            t: 0.0,
            fuse: MINE::FUSE,
            part: None,
            l: None,
            ln: None,
            n: None,
            ground: false,
            gone: false,
            armed: false,
            key: 0,
        }
    }
}

/// What a shockwave has already pushed (JS a Set of the objects themselves).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    Giant,
    Mob(MobId),
    /// a crew member, by index
    Fighter(usize),
    Part(PartId),
    /// a mine, by its key
    Mine(u64),
}

#[derive(Clone, Debug)]
pub struct Wave {
    pub at: V3,
    pub by: usize,
    pub t: f64,
    pub r: f64,
    /// what the front has already pushed
    pub done: Vec<Done>,
    pub on: Option<PartId>,
    pub n: V3,
    pub over: bool,
}

/// What mines.js kept on the sim.
#[derive(Clone, Debug, Default)]
pub struct Mines {
    pub list: Vec<Mine>,
    pub waves: Vec<Wave>,
    /// mines thrown so far, for their ids (JS mineN)
    pub mine_n: u32,
    /// mines put in the list so far, for their keys
    pub keys: u64,
}

impl Mines {
    /// A mine into the field (JS `sim.mines.push(m)`), with a key of its own.
    pub fn push(&mut self, mut m: Mine) {
        self.keys += 1;
        m.key = self.keys;
        self.list.push(m);
    }
}

/// Where a wave is and what it started on, copied out so the sim can be changed while it is used.
#[derive(Clone, Copy)]
struct Front {
    at: V3,
    n: V3,
    on: Option<PartId>,
}

/// What a mine stuck to, as the events name it.
fn what_on(sim: &Sim, p: PartId) -> &'static str {
    let q = &sim.parts[p];
    if q.z.is_some() {
        "robot"
    } else if q.owner == Owner::M {
        "giant"
    } else {
        "debris"
    }
}

impl Sim {
    /// Strength of the blast at distance d: full within a hand's width, nothing at R.
    pub fn near(&self, d: f64) -> f64 {
        clamp(1.0 - (d - 0.12).max(0.0) / (MINE::R - 0.12), 0.0, 1.0).powf(1.3)
    }
    pub fn mine_aim(&self) -> V3 {
        let f = self.f();
        match f.point {
            Some(p) => p,
            None => f.aim.set_y(0.0),
        }
    }
    pub fn lob(&mut self) {
        let (p, d) = self.muzzle();
        let to = self.mine_aim();
        let flat = (to.x - p.x).hypot(to.z - p.z);
        let t = clamp(flat / 13.0, 0.28, 0.9);
        let mut v = (to - p) / t;
        v.y += 0.5 * G * self.g_now * t;
        if v.length() > 24.0 {
            v = v.set_length(24.0);
        }
        let who = self.who;
        let live: Vec<usize> = (0..self.mines.list.len())
            .filter(|&i| !self.mines.list[i].gone && self.mines.list[i].by == who)
            .collect();
        if live.len() >= MINE::MOST {
            let l = &self.mines.list;
            let old = live
                .iter()
                .copied()
                .find(|&i| l[i].part.is_some() || l[i].ground)
                .unwrap_or(live[0]);
            let m = &mut self.mines.list[old];
            m.fuse = m.fuse.min(0.0);
        }
        self.mines.mine_n += 1;
        let id = self.mines.mine_n;
        self.mines.push(Mine::new(id, who, p, v));
        self.emit("lob", ev!["p" => p, "d" => v.normalize()]);
        let (srb, root, air) = (self.crew[who].s.rb, self.crew[who].f.root, self.crew[who].f.air);
        self.world.bodies[srb].apply_impulse(d.scale(-14.0).r(), true);
        if air < 0.06 {
            self.world.bodies[root].apply_impulse(v.set_y(0.0).normalize().scale(-40.0).r(), true);
        }
    }
    /// E: every mine of the bound fighter's goes off, one after another; in the air too.
    pub fn detonate(&mut self) {
        let who = self.who;
        let mut i = 0;
        for m in self.mines.list.iter_mut().filter(|m| m.by == who) {
            if !m.gone {
                m.fuse = m.fuse.min(0.04 * i as f64);
                i += 1;
            }
        }
        for m in self.mines.list.iter_mut().filter(|m| m.by == who) {
            m.armed = true;
        }
        if i > 0 {
            let p = self.f().pos.set_y(1.2);
            self.emit("trigger", ev!["p" => p, "n" => i as f64]);
        }
    }

    /// Mines in flight, stuck, and their shockwaves.
    pub fn step_mines(&mut self) {
        for mi in 0..self.mines.list.len() {
            if self.mines.list[mi].gone {
                continue;
            }
            {
                let m = &mut self.mines.list[mi];
                m.pp = m.p;
                m.t += DT;
            }
            if let Some(pid) = self.mines.list[mi].part {
                let m = &mut self.mines.list[mi];
                if !self.parts.has(pid) || self.parts[pid].grid.count == 0 {
                    m.part = None;
                    m.v = V3::ZERO;
                } else {
                    let p = &self.parts[pid];
                    m.p = p.world(m.l.unwrap_or_default());
                    m.n = Some(m.ln.unwrap_or(UP).apply_quaternion(p.q));
                }
            }
            let (part, ground) = (self.mines.list[mi].part, self.mines.list[mi].ground);
            if part.is_none() && !ground {
                // in flight: falls, and sticks to the first cube in its way
                let g_now = self.g_now;
                let (mp, mv) = {
                    let m = &mut self.mines.list[mi];
                    m.v.y -= G * g_now * DT;
                    (m.p, m.v)
                };
                let step = mv.length() * DT;
                let dir = mv.normalize();
                let h = self.cast(mp, dir, step + 0.06);
                let wall = self.solid_ray(mp, dir, step + 0.06);
                if let Some(wall) = wall.filter(|w| h.is_none_or(|h| w.t < h.t)) {
                    // in the ship a mine sticks to a wall, a machine or a shut door like it does to the floor
                    let m = &mut self.mines.list[mi];
                    m.ground = true;
                    m.n = Some(wall.n);
                    m.p = wall.p.add_scaled(wall.n, 0.05);
                    let (p, n) = (m.p, wall.n);
                    self.emit("stick", ev!["p" => p, "n" => n, "what" => "wall"]);
                } else if let Some(h) = h {
                    let pid = h.part;
                    let at = h.p.add_scaled(dir, -0.05);
                    let (pp, iq) = (self.parts[pid].p, self.parts[pid].q.invert());
                    let m = &mut self.mines.list[mi];
                    m.part = Some(pid);
                    m.l = Some((at - pp).apply_quaternion(iq));
                    m.ln = Some((-dir).apply_quaternion(iq));
                    m.p = at;
                    m.n = Some(-dir);
                    let what = what_on(self, pid);
                    self.emit("stick", ev!["p" => at, "n" => -dir, "what" => what]);
                } else {
                    let deep = self.deep;
                    let m = &mut self.mines.list[mi];
                    m.p = m.p.add_scaled(dir, step);
                    if m.p.y <= 0.06 && !deep {
                        m.p.y = 0.06;
                        m.ground = true;
                        m.n = Some(UP);
                        let p = m.p;
                        self.emit("stick", ev!["p" => p, "n" => UP, "what" => "ground"]);
                    }
                }
                let m = &mut self.mines.list[mi];
                if m.t > 4.0 {
                    m.fuse = 0.0;
                } else if m.part.is_none() && !m.ground && !m.armed {
                    continue;
                }
            }
            let m = &mut self.mines.list[mi];
            m.fuse -= DT;
            if m.fuse <= 0.0 {
                self.blast(mi);
            }
        }
        self.mines.list.retain(|m| !m.gone);
        self.step_waves();
    }

    fn blast(&mut self, mi: usize) {
        let (at, by, part, n) = {
            let m = &mut self.mines.list[mi];
            m.gone = true;
            (m.p, m.by, m.part, m.n.unwrap_or(UP))
        };
        self.log.blasts += 1;
        self.mines.waves.push(Wave {
            at,
            by,
            t: 0.0,
            r: 0.0,
            done: Vec::new(),
            on: part,
            n,
            over: false,
        });
        let on = part.map_or("ground", |p| what_on(self, p));
        self.emit("blast", ev!["p" => at, "n" => n, "R" => MINE::R, "on" => on]);
        if self.systems.is_some() {
            if by < self.crew.len() {
                self.bind(by);
            }
            self.blast_machines(at);
        }
    }
    /// How far the blast is from a part's nearest cubes, roughly; nothing if the mine was stuck on it.
    fn reach_of(&self, w: Front, p: PartId) -> f64 {
        if w.on == Some(p) {
            return 0.0;
        }
        let q = &self.parts[p];
        (q.mid().distance_to(w.at) - q.rad * 0.7).max(0.0)
    }
    /// In the ship, a wall between the blast and something shelters it.
    fn walled(&self, w: Front, c: V3) -> bool {
        if self.map.is_none() && !self.deep {
            return false;
        }
        let d = c - w.at;
        let l = d.length();
        l > 0.1 && self.solid_ray(w.at, d / l, l).is_some()
    }
    fn away(&self, w: Front, c: V3, lift: f64) -> V3 {
        let mut d = c - w.at;
        if d.length_sq() < 1e-4 {
            d = w.n;
        }
        let d = d.normalize();
        d.set_y(d.y.max(lift)).normalize()
    }

    fn step_waves(&mut self) {
        for wi in 0..self.mines.waves.len() {
            let by = self.mines.waves[wi].by;
            if by < self.crew.len() {
                self.bind(by); // what the blast does, whoever threw the mine did
            }
            let (r, r0, fr) = {
                let w = &mut self.mines.waves[wi];
                w.t += DT;
                let r0 = w.r;
                w.r = MINE::R.min(w.t * MINE::WAVE);
                (
                    w.r,
                    r0,
                    Front {
                        at: w.at,
                        n: w.n,
                        on: w.on,
                    },
                )
            };
            let reached = |d: f64| d <= r; // the front passes over each thing once
            let done = |sim: &Sim, x: Done| sim.mines.waves[wi].done.contains(&x);
            // the giant: what the blast reaches first is hurt and kicked; its body is pushed by how near the blast came
            // to what carries it, body and legs (a mine on the tail tip whips the tail, it does not knock the whole
            // giant over; one at its feet takes them away)
            let mpos = self.monster.pos;
            if self.monster.alive && !done(self, Done::Giant) && !self.walled(fr, mpos) {
                let mut d: f64 = 1e9;
                for (id, p) in self.parts.iter() {
                    if p.owner == Owner::M && (p.limb.is_none() || p.attached) {
                        d = d.min(self.reach_of(fr, id));
                    }
                }
                if d < MINE::R && reached(d) {
                    self.mines.waves[wi].done.push(Done::Giant);
                    let k = self.near(d);
                    let mut nb: f64 = 1e9;
                    for (id, p) in self.parts.iter() {
                        if p.owner == Owner::M
                            && (id == self.monster.body
                                || (p.attached && p.limb.is_some_and(|l| self.monster.limbs[l].kind == "leg")))
                        {
                            nb = nb.min(self.reach_of(fr, id));
                        }
                    }
                    let kb = self.near(nb);
                    let mut n = (mpos - fr.at).set_y(0.0);
                    if n.length_sq() < 0.01 {
                        n = (mpos - self.f().pos).set_y(0.0);
                    }
                    let n = n.normalize();
                    let give = self.monster_give(yaw_of(n) + PI);
                    let j = MINE::GIANT * kb * give.k;
                    if j > 150.0 {
                        let mr = self.monster.root;
                        self.world.bodies[mr].apply_impulse_at_point(
                            n.set_y(0.15).scale(j).r(),
                            mpos.set_y(mpos.y + 0.7).r(),
                            true,
                        );
                        let m = &mut self.monster;
                        m.daze += j / 2700.0;
                        m.give = m.give.max(give.k);
                        self.log.shove.push(format!("mine {}", give.at));
                        self.emit("shove", ev!["p" => fr.at, "J" => j, "where" => give.at, "mine" => true]);
                    }
                    for id in self.parts.ids() {
                        let p = &self.parts[id];
                        let Some(rb) = p.rb.filter(|_| p.owner == Owner::M && p.attached) else {
                            continue;
                        };
                        let e = self.reach_of(fr, id);
                        if e > MINE::R {
                            continue;
                        }
                        let q = self.near(e);
                        let c = p.mid();
                        let jj = p.mass * 7.0 * q;
                        let push = self.away(fr, c, 0.1).scale(jj);
                        self.world.bodies[rb].apply_impulse_at_point(push.r(), c.r(), true);
                        self.struck(Some(id), jj);
                    }
                    self.hurt(
                        HARM::MINE * k,
                        How {
                            kind: "blunt",
                            at: fr.at,
                            dir: n.set_y(0.15),
                            over: false,
                            size: 1.5 + 0.4 * k,
                        },
                    );
                }
            }
            // each robot: thrown off its feet if the change of speed is more than its feet can take, the same rule as
            // any other hit
            for zid in self.mobs.live.clone() {
                let (alive, zpos) = {
                    let z = self.mobs.get(zid);
                    (z.alive, z.pos)
                };
                if !alive || done(self, Done::Mob(zid)) || self.walled(fr, zpos.set_y(0.9)) {
                    continue;
                }
                let mut d: f64 = 1e9;
                for id in self.mobs.get(zid).parts.ids() {
                    d = d.min(self.reach_of(fr, id));
                }
                if d >= MINE::R || !reached(d) {
                    continue;
                }
                self.mines.waves[wi].done.push(Done::Mob(zid));
                let k = self.near(d);
                let dir = self.away(fr, zpos.set_y(0.9), 0.25);
                let dv = MINE::KICK * k * 1.1;
                let (rag, root) = {
                    let z = self.mobs.get(zid);
                    (z.rag, z.root)
                };
                if rag {
                    for id in self.mobs.get(zid).parts.ids() {
                        if let Some(rb) = self.parts[id].rb {
                            let b = &mut self.world.bodies[rb];
                            let v = V3::from(b.linvel()).add_scaled(dir, dv);
                            b.set_linvel(v.r(), true);
                        }
                    }
                } else if dv > KNOCK {
                    self.knock_mob(zid, dir.scale(dv).set_y((dir.y * dv + 1.0).max(1.2)));
                } else {
                    self.world.bodies[root].apply_impulse(dir.set_y(0.0).scale(ROBOT_KG * dv).r(), true);
                }
                if k > 0.04 {
                    let zp = self.mobs.get(zid).pos;
                    self.hurt_mob(
                        zid,
                        13.0 * k,
                        How {
                            kind: "blunt",
                            at: if d == 0.0 {
                                fr.at
                            } else {
                                fr.at.lerp(zp.set_y(0.9), 0.5)
                            },
                            dir,
                            over: false,
                            size: 0.45 + 0.5 * k,
                        },
                        None,
                    );
                }
                let alive = self.mobs.get(zid).alive;
                for id in self.parts.ids() {
                    if self.parts[id].z != Some(zid) {
                        continue;
                    }
                    self.mines.waves[wi].done.push(Done::Part(id));
                    if !alive && let Some(rb) = self.parts[id].rb {
                        let c = self.parts[id].mid();
                        let a = self.away(fr, c, 0.2);
                        let b = &mut self.world.bodies[rb];
                        let v = V3::from(b.linvel()).add_scaled(a, dv * 0.5);
                        b.set_linvel(v.r(), true);
                    }
                }
            }
            // each fighter: a shove like any other, and too much takes their feet
            for c in 0..self.crew.len() {
                self.bind(c);
                let (up, pos, air, root, kg) = {
                    let f = self.f();
                    (f.up, f.pos, f.air, f.root, f.kg)
                };
                if !up || done(self, Done::Fighter(c)) || self.walled(fr, pos.set_y(1.0)) {
                    continue;
                }
                let d = (pos.set_y(1.0 + air).distance_to(fr.at) - 0.35).max(0.0);
                if d < MINE::R && reached(d) {
                    self.mines.waves[wi].done.push(Done::Fighter(c));
                    let k = self.near(d);
                    let dir = self.away(fr, pos.set_y(1.0), 0.0).set_y(0.0).normalize();
                    let dv = MINE::KICK * k * 0.8;
                    self.world.bodies[root].apply_impulse(dir.scale(kg * dv * 0.6).r(), true);
                    self.shocked(dir.scale(dv), 1.0);
                }
            }
            if by < self.crew.len() {
                self.bind(by);
            }
            // everything loose: pieces, the dead, a fallen fighter
            for id in self.parts.ids() {
                let p = &self.parts[id];
                let Some(rb) = p.rb else { continue };
                if p.attached
                    || done(self, Done::Part(id))
                    || p.z.is_some_and(|z| self.mobs.get(z).alive)
                    || self.walled(fr, p.p)
                {
                    continue;
                }
                let d = self.reach_of(fr, id);
                if d >= MINE::R || !reached(d) {
                    continue;
                }
                self.mines.waves[wi].done.push(Done::Part(id));
                let c = p.mid();
                let j = self.away(fr, c, 0.35).scale(p.mass * MINE::KICK * 1.2 * self.near(d));
                self.world.bodies[rb].apply_impulse(j.r(), true);
            }
            // other mines nearby go off as the front reaches them
            let waves = &mut self.mines.waves;
            for m in self.mines.list.iter_mut() {
                if !m.gone && !waves[wi].done.contains(&Done::Mine(m.key)) {
                    let d = m.p.distance_to(fr.at);
                    if d < MINE::R * 0.75 && reached(d) {
                        waves[wi].done.push(Done::Mine(m.key));
                        m.fuse = m.fuse.min(0.03);
                    }
                }
            }
            if r >= MINE::R && r0 >= MINE::R {
                self.mines.waves[wi].over = true;
            }
        }
        self.mines.waves.retain(|w| !w.over);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Cfg;

    fn sim() -> Sim {
        let mut s = Sim::new(Cfg {
            arm: Some("mines".into()),
            foe: "none".into(),
            ..Cfg::default()
        });
        for _ in 0..30 {
            s.step();
        }
        s
    }

    #[test]
    fn a_lobbed_mine_sticks_to_the_giant_and_goes_off() {
        let mut s = sim();
        let target = s.parts[s.monster.body].mid();
        s.f_mut().point = Some(target);
        s.lob();
        let mut seen = Vec::new();
        for _ in 0..360 {
            s.step();
            seen.append(&mut s.events);
        }
        let stick = seen.iter().find(|e| e.kind == "stick").expect("it stuck");
        assert_eq!(stick.text("what"), Some("giant"));
        assert!(seen.iter().any(|e| e.kind == "blast"));
        assert!(s.log.harm > 0.0 && s.log.blasts == 1);
        assert!(s.mines.list.is_empty() && s.mines.waves.is_empty());
    }

    #[test]
    fn a_blast_sets_off_its_neighbour_and_e_sets_off_the_rest() {
        let mut s = sim();
        let m = |p: V3, fuse: f64, by: usize| {
            let mut m = Mine::new(0, by, p, V3::ZERO);
            m.fuse = fuse;
            m.ground = true;
            m.n = Some(UP);
            m
        };
        let (a, b, c) = (
            m(V3::new(-8.0, 0.06, 4.0), 0.01, 9),
            m(V3::new(-8.0, 0.06, 5.8), 9.0, 9),
            m(V3::new(-8.0, 0.06, 12.0), 9.0, 0),
        );
        s.mines.push(a);
        s.mines.push(b);
        s.mines.push(c);
        for _ in 0..60 {
            s.step();
        }
        assert_eq!(s.log.blasts, 2);
        assert_eq!(s.mines.list.len(), 1);
        s.detonate();
        assert!(s.events.iter().any(|e| e.kind == "trigger"));
        for _ in 0..10 {
            s.step();
        }
        assert_eq!(s.log.blasts, 3);
    }

    #[test]
    fn the_blast_is_strongest_close() {
        let s = sim();
        assert_eq!(s.near(0.0), 1.0);
        assert_eq!(s.near(MINE::R), 0.0);
        assert!(s.near(1.0) > s.near(2.0));
    }
}
