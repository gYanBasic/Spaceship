//! Lightning charges (they replace the sticky mines; design doc: "The lightning charges").
//!
//! A rack on the fighter holds a few charges and prints a new one every few seconds (there is no matter count yet, so
//! time stands in for it). A charge is lobbed, sticks to whatever it meets first, and goes off after a short fuse, or
//! at once on E. When it goes off, its ring of guide lasers fans out to the nearest metal it can see (robots, the
//! giant, the ship's machines, loose pieces) and lightning follows each laser path. A strike seizes a robot where it
//! stands for a moment and chips a little life; strikes on the same robot seize it longer, and past a limit its
//! actuators are burnt for good (mobs.rs `shock_mob`). It never takes a limb. A strike can jump on from what it hit to
//! one more robot nearby, weaker, so a charge thrown into a group reaches the group. Paths with nothing to strike earth
//! into the nearest wall or the deck. Lightning needs air: in a vented room a charge only flickers its guide lasers.
//!
//! The arm keeps the name "mines" while fighter.rs (being changed in another session) still asks for it by that name.
use crate::arms::{HARM, How};
use crate::core::{DT, MobId, Owner, PartId};
use crate::math::{UP, V3, clamp, yaw_dir};
use crate::sim::Sim;

/// fuse: seconds from sticking to going off. rack: charges the rack holds. print: seconds to print one more. most:
/// charges of one fighter in the field at once; one more sets off the oldest. paths: guide lasers in the ring. reach:
/// how far a guide laser finds metal (m). hop: how far a strike jumps on to the next robot (m), and how strong it
/// still is there.
#[allow(non_snake_case)]
pub mod CHARGE {
    pub const FUSE: f64 = 1.1;
    pub const RACK: usize = 4;
    pub const PRINT: f64 = 2.6;
    pub const MOST: usize = 4;
    pub const PATHS: usize = 5;
    pub const REACH: f64 = 6.5;
    pub const HOP: f64 = 3.2;
    pub const HOP_K: f64 = 0.6;
}
const G: f64 = 9.81;

#[derive(Clone, Debug)]
pub struct Charge {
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
    /// the face it stuck to (local to the part)
    pub ln: Option<V3>,
    /// the face it stuck to
    pub n: Option<V3>,
    pub ground: bool,
    pub gone: bool,
    /// set off on E: it goes off in the air too
    pub armed: bool,
}

impl Charge {
    /// A charge at p, moving at v, with the full fuse and stuck to nothing.
    pub fn new(id: u32, by: usize, p: V3, v: V3) -> Charge {
        Charge {
            id,
            by,
            p,
            pp: p,
            v,
            t: 0.0,
            fuse: CHARGE::FUSE,
            part: None,
            l: None,
            ln: None,
            n: None,
            ground: false,
            gone: false,
            armed: false,
        }
    }
    pub fn stuck(&self) -> bool {
        self.part.is_some() || self.ground
    }
}

#[derive(Clone, Debug, Default)]
pub struct Charges {
    pub list: Vec<Charge>,
    /// charges in each fighter's rack, by crew index (fractional while one is being printed); a fighter not yet
    /// listed has a full rack
    pub racks: Vec<f64>,
    /// charges thrown so far, for their ids
    pub n: u32,
}

impl Charges {
    /// What fighter `c` has in the rack (whole charges and the one being printed).
    pub fn held(&self, c: usize) -> f64 {
        self.racks.get(c).copied().unwrap_or(CHARGE::RACK as f64)
    }
    fn rack(&mut self, c: usize) -> &mut f64 {
        while self.racks.len() <= c {
            self.racks.push(CHARGE::RACK as f64);
        }
        &mut self.racks[c]
    }
}

/// Metal a guide laser can find.
#[derive(Clone, Debug, PartialEq)]
enum Metal {
    Mob(MobId),
    Giant(PartId),
    Machine(String),
    Loose(PartId),
}

impl Metal {
    fn what(&self) -> &'static str {
        match self {
            Metal::Mob(_) => "robot",
            Metal::Giant(_) => "giant",
            Metal::Machine(_) => "machine",
            Metal::Loose(_) => "debris",
        }
    }
    /// enemies first, loose pieces only for paths left over
    fn enemy(&self) -> bool {
        !matches!(self, Metal::Loose(_))
    }
}

/// What a charge stuck to, as the events name it.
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
    /// Where charges are thrown: the point under the cursor, or the aim on the floor.
    pub fn mine_aim(&self) -> V3 {
        let f = self.f();
        match f.point {
            Some(p) => p,
            None => f.aim.set_y(0.0),
        }
    }
    /// Is there air at p? Per room in the ship (a vented room has none), one setting in the open places.
    pub fn air_at(&self, p: V3) -> bool {
        match &self.map {
            Some(m) => m.room_at(p.x, p.z).map_or(self.cfg.air, |r| m.rooms[r].air),
            None => self.cfg.air,
        }
    }
    /// B: vent the room at p, or let the air back in (in the open places: everywhere). A test of the charges.
    pub fn vent(&mut self, p: V3) {
        let air = !self.air_at(p);
        let room = self.map.as_ref().and_then(|m| m.room_at(p.x, p.z));
        match (&mut self.map, room) {
            (Some(m), Some(r)) => m.rooms[r].air = air,
            _ => self.cfg.air = air,
        }
        self.emit("vent", ev!["p" => p.set_y(1.2), "air" => air]);
    }
    /// Left click: throw a charge from the rack, if there is one ready.
    pub fn lob(&mut self) {
        let who = self.who;
        let (p, d) = self.muzzle();
        if self.charges.held(who) < 1.0 {
            self.emit("dry", ev!["p" => p]);
            return;
        }
        *self.charges.rack(who) -= 1.0;
        let to = self.mine_aim();
        let flat = (to.x - p.x).hypot(to.z - p.z);
        let t = clamp(flat / 13.0, 0.28, 0.9);
        let mut v = (to - p) / t;
        v.y += 0.5 * G * self.g_now * t;
        if v.length() > 24.0 {
            v = v.set_length(24.0);
        }
        let live: Vec<usize> = (0..self.charges.list.len())
            .filter(|&i| !self.charges.list[i].gone && self.charges.list[i].by == who)
            .collect();
        if live.len() >= CHARGE::MOST {
            let l = &self.charges.list;
            let old = live.iter().copied().find(|&i| l[i].stuck()).unwrap_or(live[0]);
            let c = &mut self.charges.list[old];
            c.fuse = c.fuse.min(0.0);
        }
        self.charges.n += 1;
        let id = self.charges.n;
        self.charges.list.push(Charge::new(id, who, p, v));
        self.emit("lob", ev!["p" => p, "d" => v.normalize()]);
        let (srb, root, air) = (self.crew[who].s.rb, self.crew[who].f.root, self.crew[who].f.air);
        self.world.bodies[srb].apply_impulse(d.scale(-10.0).r(), true);
        if air < 0.06 {
            self.world.bodies[root].apply_impulse(v.set_y(0.0).normalize().scale(-25.0).r(), true);
        }
    }
    /// E: every charge of the bound fighter's goes off, one after another; in the air too.
    pub fn detonate(&mut self) {
        let who = self.who;
        let mut i = 0;
        for c in self.charges.list.iter_mut().filter(|c| c.by == who && !c.gone) {
            c.fuse = c.fuse.min(0.05 * i as f64);
            c.armed = true;
            i += 1;
        }
        if i > 0 {
            let p = self.f().pos.set_y(1.2);
            self.emit("trigger", ev!["p" => p, "n" => i as f64]);
        }
    }

    /// The racks print, charges fly and stick, and those whose fuse has run out go off.
    pub fn step_charges(&mut self) {
        for c in 0..self.crew.len() {
            let r = self.charges.rack(c);
            *r = (*r + DT / CHARGE::PRINT).min(CHARGE::RACK as f64);
        }
        for ci in 0..self.charges.list.len() {
            if self.charges.list[ci].gone {
                continue;
            }
            {
                let c = &mut self.charges.list[ci];
                c.pp = c.p;
                c.t += DT;
            }
            if let Some(pid) = self.charges.list[ci].part {
                let c = &mut self.charges.list[ci];
                if !self.parts.has(pid) || self.parts[pid].grid.count == 0 {
                    c.part = None;
                    c.v = V3::ZERO;
                } else {
                    let p = &self.parts[pid];
                    c.p = p.world(c.l.unwrap_or_default());
                    c.n = Some(c.ln.unwrap_or(UP).apply_quaternion(p.q));
                }
            }
            if !self.charges.list[ci].stuck() {
                self.fly(ci);
                let c = &mut self.charges.list[ci];
                if c.t > 4.0 {
                    c.fuse = 0.0;
                } else if !c.stuck() && !c.armed {
                    continue;
                }
            }
            let c = &mut self.charges.list[ci];
            c.fuse -= DT;
            if c.fuse <= 0.0 {
                self.discharge(ci);
            }
        }
        self.charges.list.retain(|c| !c.gone);
    }

    /// In flight: falls, and sticks to the first cube, wall or floor in its way.
    fn fly(&mut self, ci: usize) {
        let g_now = self.g_now;
        let (mp, mv) = {
            let c = &mut self.charges.list[ci];
            c.v.y -= G * g_now * DT;
            (c.p, c.v)
        };
        let step = mv.length() * DT;
        let dir = mv.normalize();
        let h = self.cast(mp, dir, step + 0.06);
        let wall = self.solid_ray(mp, dir, step + 0.06);
        if let Some(wall) = wall.filter(|w| h.is_none_or(|h| w.t < h.t)) {
            let c = &mut self.charges.list[ci];
            c.ground = true;
            c.n = Some(wall.n);
            c.p = wall.p.add_scaled(wall.n, 0.05);
            let (p, n) = (c.p, wall.n);
            self.emit("stick", ev!["p" => p, "n" => n, "what" => "wall"]);
        } else if let Some(h) = h {
            let pid = h.part;
            let at = h.p.add_scaled(dir, -0.05);
            let (pp, iq) = (self.parts[pid].p, self.parts[pid].q.invert());
            let c = &mut self.charges.list[ci];
            c.part = Some(pid);
            c.l = Some((at - pp).apply_quaternion(iq));
            c.ln = Some((-dir).apply_quaternion(iq));
            c.p = at;
            c.n = Some(-dir);
            let what = what_on(self, pid);
            self.emit("stick", ev!["p" => at, "n" => -dir, "what" => what]);
        } else {
            let deep = self.deep;
            let c = &mut self.charges.list[ci];
            c.p = c.p.add_scaled(dir, step);
            if c.p.y <= 0.06 && !deep {
                c.p.y = 0.06;
                c.ground = true;
                c.n = Some(UP);
                let p = c.p;
                self.emit("stick", ev!["p" => p, "n" => UP, "what" => "ground"]);
            }
        }
    }

    /// Nothing solid between a and b (walls, machines, shut doors, a place's floors).
    fn in_sight(&self, a: V3, b: V3) -> bool {
        let d = b - a;
        let l = d.length();
        l < 0.15 || self.solid_ray(a, d / l, l - 0.1).is_none()
    }

    /// The metal in reach of `from` that a guide laser can see, nearest first, each with the point the laser finds.
    fn metal_near(&self, from: V3, on: Option<PartId>) -> Vec<(Metal, V3, f64)> {
        let mut found = Vec::new();
        let reach = CHARGE::REACH;
        // the part a charge stuck to is touching it
        let near = |sim: &Sim, id: PartId| -> (V3, f64) {
            let q = &sim.parts[id];
            if on == Some(id) {
                return (from, 0.0);
            }
            let c = q.mid();
            let d = (c.distance_to(from) - q.rad * 0.6).max(0.0);
            (c, d)
        };
        for &zid in &self.mobs.live {
            let z = self.mobs.get(zid);
            if !z.alive {
                continue;
            }
            let best = z
                .parts
                .ids()
                .into_iter()
                .map(|id| near(self, id))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((p, d)) = best.filter(|&(p, d)| d < reach && (d == 0.0 || self.in_sight(from, p))) {
                found.push((Metal::Mob(zid), p, d));
            }
        }
        if self.monster.alive {
            let best = self
                .parts
                .iter()
                .filter(|(_, p)| p.owner == Owner::M && p.attached)
                .map(|(id, _)| (id, near(self, id)))
                .min_by(|a, b| a.1.1.total_cmp(&b.1.1));
            if let Some((id, (p, d))) = best.filter(|&(_, (p, d))| d < reach && (d == 0.0 || self.in_sight(from, p)))
            {
                found.push((Metal::Giant(id), p, d));
            }
        }
        if self.systems.is_some()
            && let Some(map) = &self.map
        {
            for t in &self.ship.targets {
                let b = t.bx;
                let c = V3::new(
                    from.x.clamp(b.x0.min(b.x1), b.x0.max(b.x1)),
                    from.y.clamp(b.y0.min(b.y1), b.y0.max(b.y1)),
                    from.z.clamp(b.z0.min(b.z1), b.z0.max(b.z1)),
                );
                let l = c.distance_to(from);
                if l >= reach || self.systems.as_ref().and_then(|s| s.node(&t.id)).is_none_or(|n| n.broken) {
                    continue;
                }
                let blocked = l > 0.1
                    && map
                        .ray(from, (c - from) / l, l + 0.05)
                        .is_some_and(|w| w.bx.is_none_or(|x| x.of != b.of) && w.t < l - 0.05);
                if !blocked {
                    found.push((Metal::Machine(t.id.clone()), c, l));
                }
            }
        }
        for (id, p) in self.parts.iter() {
            if p.rb.is_none()
                || p.attached
                || p.owner == Owner::F
                || p.z.is_some_and(|z| self.mobs.get(z).alive)
                || p.grid.count == 0
            {
                continue;
            }
            let (c, d) = near(self, id);
            if d < reach * 0.6 && self.in_sight(from, c) {
                found.push((Metal::Loose(id), c, d));
            }
        }
        found.sort_by(|a, b| b.0.enemy().cmp(&a.0.enemy()).then(a.2.total_cmp(&b.2)));
        found
    }

    /// Where a path with nothing to strike earths: the nearest wall it can see, or the deck a little way off.
    fn earth(&mut self, from: V3, n: usize) -> Vec<(V3, &'static str)> {
        let mut out = Vec::new();
        let turn = self.random() * std::f64::consts::TAU;
        for i in 0..n {
            let yaw = turn + i as f64 / n.max(1) as f64 * std::f64::consts::TAU + (self.random() - 0.5) * 0.6;
            let flat = yaw_dir(yaw);
            let lift = 0.15 + self.random() * 0.5;
            let dir = flat.set_y(lift).normalize();
            let reach = CHARGE::REACH * 0.7;
            match self.solid_ray(from, dir, reach) {
                Some(w) if w.t > 0.4 => out.push((w.p, "wall")),
                _ => {
                    let r = 1.4 + self.random() * 1.8;
                    let at = from + flat.scale(r);
                    let y = self.ground_at(at.x, at.z, from.y + 0.5);
                    out.push((at.set_y(y + 0.02), "deck"));
                }
            }
        }
        out
    }

    /// A charge goes off: its guide lasers find the metal around it, and lightning follows each path.
    fn discharge(&mut self, ci: usize) {
        let (at, by, part, n) = {
            let c = &mut self.charges.list[ci];
            c.gone = true;
            (c.p, c.by, c.part, c.n.unwrap_or(UP))
        };
        self.log.blasts += 1;
        if by < self.crew.len() {
            self.bind(by); // what the lightning does, whoever threw the charge did
        }
        let from = at.add_scaled(n, 0.08);
        let found = self.metal_near(from, part);
        let paths: Vec<(Metal, V3)> = found
            .iter()
            .take(CHARGE::PATHS)
            .map(|(m, p, _)| (m.clone(), *p))
            .collect();
        let earthed = self.earth(from, CHARGE::PATHS - paths.len());
        if !self.air_at(at) {
            // no air: the guide lasers find their marks, but nothing follows them
            let mut to: Vec<V3> = paths.iter().map(|(_, p)| *p).collect();
            to.extend(earthed.iter().map(|(p, _)| *p));
            self.emit("fizzle", ev!["p" => from, "n" => n, "to" => to]);
            return;
        }
        let on = part.map_or("ground", |p| what_on(self, p));
        self.emit("discharge", ev!["p" => from, "n" => n, "on" => on, "paths" => paths.len() as f64]);
        for (m, p) in &paths {
            self.zap_to(from, m, *p, 1.0);
        }
        // each strike on a robot or the giant jumps on to the nearest robot not yet struck
        let mut hit: Vec<Metal> = paths.iter().map(|(m, _)| m.clone()).collect();
        for (_, p) in paths.iter().filter(|(m, _)| matches!(m, Metal::Mob(_) | Metal::Giant(_))) {
            let next = self
                .mobs
                .live
                .iter()
                .copied()
                .filter(|&z| self.mobs.get(z).alive && !hit.contains(&Metal::Mob(z)))
                .filter_map(|z| {
                    let c = self.mobs.get(z).pos.set_y(1.0);
                    let d = c.distance_to(*p);
                    (d < CHARGE::HOP && self.in_sight(*p, c)).then_some((z, c, d))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2));
            if let Some((z, c, _)) = next {
                hit.push(Metal::Mob(z));
                self.zap_to(*p, &Metal::Mob(z), c, CHARGE::HOP_K);
            }
        }
        for (p, what) in earthed {
            self.emit("zap", ev!["p" => from, "to" => p, "what" => what, "k" => 0.5]);
        }
    }

    /// One bolt of lightning from a to what the guide laser found at b, with strength k.
    fn zap_to(&mut self, a: V3, m: &Metal, b: V3, k: f64) {
        self.emit("zap", ev!["p" => a, "to" => b, "what" => m.what(), "k" => k]);
        let dir = {
            let d = b - a;
            if d.length_sq() < 1e-4 { UP } else { d.normalize() }
        };
        match m {
            Metal::Mob(z) => self.shock_mob(*z, k, b, dir),
            Metal::Giant(id) => {
                if let Some(rb) = self.parts[*id].rb {
                    let j = self.parts[*id].mass * 1.5 * k;
                    self.world.bodies[rb].apply_impulse_at_point(dir.set_y(0.4).scale(j).r(), b.r(), true);
                }
                self.monster.daze += 0.35 * k;
                self.hurt(
                    HARM::ZAP * k,
                    How {
                        kind: "blunt",
                        at: b,
                        dir: dir.set_y(0.15),
                        over: false,
                        size: 1.2,
                    },
                );
            }
            Metal::Machine(id) => self.hit_machine(id, HARM::ZAP * 1.5 * k, b, "shock"),
            Metal::Loose(id) => {
                if let Some(rb) = self.parts[*id].rb {
                    let j = dir.set_y(0.8).normalize().scale(self.parts[*id].mass * 2.2 * k);
                    self.world.bodies[rb].apply_impulse_at_point(j.r(), b.r(), true);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Cfg;

    fn sim(mobs: usize) -> Sim {
        let mut s = Sim::new(Cfg {
            arm: Some("mines".into()),
            foe: "none".into(),
            mobs,
            ..Cfg::default()
        });
        for _ in 0..30 {
            s.step();
        }
        s
    }
    fn on_floor(s: &mut Sim, at: V3, fuse: f64) {
        let mut c = Charge::new(0, 0, at, V3::ZERO);
        c.fuse = fuse;
        c.ground = true;
        c.n = Some(UP);
        s.charges.list.push(c);
    }

    #[test]
    fn a_thrown_charge_sticks_to_the_giant_and_strikes_it() {
        let mut s = sim(0);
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
        assert!(seen.iter().any(|e| e.kind == "zap" && e.text("what") == Some("giant")));
        assert!(s.log.harm > 0.0 && s.log.blasts == 1);
        assert!(s.charges.list.is_empty());
    }

    #[test]
    fn the_rack_empties_and_prints_again() {
        let mut s = sim(0);
        s.f_mut().point = Some(V3::new(-6.0, 0.0, 3.0));
        for _ in 0..CHARGE::RACK {
            s.lob();
        }
        assert!(s.charges.held(0) < 1.0);
        s.events.clear();
        s.lob();
        assert!(s.events.iter().any(|e| e.kind == "dry"));
        for _ in 0..((CHARGE::PRINT / DT) as usize + 2) {
            s.step();
        }
        assert!(s.charges.held(0) >= 1.0);
    }

    #[test]
    fn no_air_no_lightning() {
        let mut s = sim(0);
        let p = s.monster.pos;
        s.vent(p);
        assert!(!s.air_at(p));
        on_floor(&mut s, p + V3::new(2.5, 0.06, 0.0), 0.01);
        let hp = s.monster.hp;
        let mut seen = Vec::new();
        for _ in 0..10 {
            s.step();
            seen.append(&mut s.events);
        }
        assert!(seen.iter().any(|e| e.kind == "fizzle"));
        assert!(!seen.iter().any(|e| e.kind == "zap"));
        assert_eq!(s.monster.hp, hp);
    }

    #[test]
    fn a_strike_seizes_a_robot_and_never_takes_a_limb() {
        let mut s = sim(1);
        s.monster.alive = false;
        let z = s.mobs.live[0];
        let zp = s.mobs.get(z).pos;
        let limbs = s.mobs.get(z).parts.ids().len();
        on_floor(&mut s, zp + V3::new(1.5, 0.06, 0.0), 0.01);
        for _ in 0..3 {
            s.step();
        }
        let m = s.mobs.get(z);
        assert!(m.alive && m.mode == "jolt" && m.wear > 0.0, "mode {} wear {}", m.mode, m.wear);
        assert_eq!(m.parts.ids().len(), limbs);
    }
}
