//! The ship's systems inside the fight (src/ship.js; only when cfg.map is not 'arena'): the graph in systems.rs stepped
//! with the physics, weapon hits on machines and on locked doors, doors that open when what holds them shut stops
//! working, and the fabricator's robots walking out into the bay. Everything here only reads and writes the Systems
//! graph; numbers live in data/systems.json. Events: 'machine' for each hit on one, 'sys' for each thing the graph
//! reports (what: its own type).
use std::collections::BTreeMap;

use crate::arms::{HARM, arm};
use crate::core::DT;
use crate::map::{Box3, BoxOf, Door};
use crate::math::V3;
use crate::mines::MINE;
use crate::sim::Sim;
use crate::systems::Systems;

/// a beam's dose is summed over this long into one hit, so armour judges it as one blow
pub const BEAM_SUM: f64 = 0.25;
/// seconds between hauler runs from the scrap pile to the fabricator
pub const HAUL: f64 = 4.0;
/// scrap a hauler run carries
pub const LOAD: f64 = 5.0;
/// scrap a fallen robot gives back to the pile
pub const WRECK: f64 = 4.0;
/// a lock that came back past this much of its job shuts its door again (opens below 0.5)
pub const SHUT_ABOVE: f64 = 0.8;
/// how far outside a box a weapon still counts as touching it
pub const REACH: f64 = 0.12;

/// What a weapon can hit: a machine or a locked door, by its systems id.
#[derive(Clone, Debug)]
pub struct Target {
    pub id: String,
    pub bx: Box3,
    /// index in ShipMap::doors, for a door
    pub door: Option<usize>,
}

/// A beam's dose on one target, summed over BEAM_SUM.
#[derive(Clone, Debug, Default)]
pub struct Dose {
    pub sum: f64,
    pub t: f64,
    /// when it last grew; a dose left alone for 0.1 s starts again from nothing
    pub last: f64,
}

/// What ship.js kept on the sim.
#[derive(Clone, Debug, Default)]
pub struct Ship {
    /// what a weapon can hit
    pub targets: Vec<Target>,
    /// a solid box -> the systems id it belongs to (JS a Map keyed by box objects)
    pub box_owner: Vec<(BoxOf, String)>,
    /// beam doses, by "shooter:id"
    pub dose: BTreeMap<String, Dose>,
    pub haul_t: f64,
    /// robots fallen since the haulers last ran
    pub wrecks: u32,
    /// robots finished at the fabricator and not yet walked out
    pub built: u32,
    pub built_wait: f64,
}

fn clamp_to(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

/// STAND-IN until mines.rs lands `Sim::near(&self, d)`: the strength of a blast at distance d, full within a hand's
/// width and nothing at MINE::R (the same formula as mines.js `near`). Then blast_machines calls `self.near(l)` and
/// this goes.
fn near_stand_in(d: f64) -> f64 {
    let k = 1.0 - (d - 0.12).max(0.0) / (MINE::R - 0.12);
    k.clamp(0.0, 1.0).powf(1.3)
}

impl Sim {
    /// The systems graph and what weapons can hit: every machine and every locked door that the graph knows by id.
    pub fn make_ship(&mut self) {
        let s = Systems::new();
        let ids: Vec<String> = s.nodes().into_iter().map(|n| n.id).collect();
        let mut targets = Vec::new();
        for m in &self.machines {
            if ids.contains(&m.id) {
                targets.push(Target {
                    id: m.id.clone(),
                    bx: m.bx,
                    door: None,
                });
            }
        }
        if let Some(map) = &self.map {
            for (k, d) in map.doors.iter().enumerate() {
                if d.lock.is_some() && ids.contains(&d.id) {
                    targets.push(Target {
                        id: d.id.clone(),
                        bx: d.bx,
                        door: Some(k),
                    });
                }
            }
        }
        let box_owner = targets.iter().map(|t| (t.bx.of, t.id.clone())).collect();
        self.systems = Some(s);
        self.ship = Ship {
            targets,
            box_owner,
            dose: BTreeMap::new(),
            haul_t: HAUL,
            wrecks: 0,
            built: 0,
            built_wait: 0.0,
        };
    }

    // ================================================================ hits
    /// One blow on a machine or a door. Shields soak it, armour may stop it; the event says which, for sparks and
    /// sound. `how`: blow, bolt, beam, blast, pound or cut.
    pub fn hit_machine(&mut self, id: &str, amount: f64, at: V3, how: &str) {
        let Some(s) = &mut self.systems else { return };
        if s.node(id).is_none_or(|n| n.broken) {
            return;
        }
        s.damage(id, amount);
        let h = s.last_hit.clone();
        let broken = s.node(id).is_some_and(|n| n.broken);
        self.emit(
            "machine",
            ev![
                "id" => id,
                "at" => at,
                "how" => how,
                "sealed" => h.sealed,
                "shield" => h.shield,
                "armor" => h.armor,
                "dealt" => h.dealt,
                "broken" => broken,
            ],
        );
    }
    /// A solid box hit by a ray (bolt, beam): whose it is, if anyone's.
    pub fn owner_of(&self, b: Option<&Box3>) -> Option<String> {
        let b = b?;
        self.ship
            .box_owner
            .iter()
            .find(|(of, _)| *of == b.of)
            .map(|(_, id)| id.clone())
    }
    /// A beam on a machine: summed per shooter and machine over BEAM_SUM, then dealt as one hit.
    pub fn beam_machine(&mut self, id: &str, amount: f64, at: V3) {
        let k = format!("{}:{id}", self.who);
        let time = self.time;
        let d = self.ship.dose.entry(k).or_default();
        if time - d.last >= 0.1 {
            *d = Dose::default(); // a new dose
        }
        d.sum += amount;
        d.t += DT;
        d.last = time;
        if d.t >= BEAM_SUM {
            let sum = d.sum;
            d.sum = 0.0;
            d.t = 0.0;
            self.hit_machine(id, sum, at, "beam");
        }
    }
    /// A mine's blast: every machine within reach and not walled off, by how near it came.
    pub fn blast_machines(&mut self, at: V3) {
        if self.systems.is_none() {
            return;
        }
        for k in 0..self.ship.targets.len() {
            let (b, id) = (self.ship.targets[k].bx, self.ship.targets[k].id.clone());
            let c = V3::new(
                clamp_to(at.x, b.x0, b.x1),
                clamp_to(at.y, b.y0, b.y1),
                clamp_to(at.z, b.z0, b.z1),
            );
            let l = c.distance_to(at);
            if l >= MINE::R {
                continue;
            }
            if l > 0.1
                && let Some(map) = &self.map
                && let Some(w) = map.ray(at, (c - at) / l, l + 0.05)
                && w.bx.is_none_or(|x| x.of != b.of)
                && w.t < l - 0.05
            {
                continue;
            }
            let k = near_stand_in(l);
            if k > 0.02 {
                self.hit_machine(&id, HARM::MINE * k, c, "blast");
            }
        }
    }
    /// A melee strike that reaches a machine or a door: one hit per strike, the same HARM as it would do to the giant.
    pub fn strike_machines(&mut self) {
        let a = arm(self.f().arm);
        if self.systems.is_none() || self.f().grip < 0.0 || a.hip {
            return;
        }
        if !self.striking() {
            self.f_mut().mach_struck = false;
            return;
        }
        if self.f().mach_struck {
            return;
        }
        let (sp, sq) = (self.s().p, self.s().q);
        let mallet = self.f().arm == "mallet";
        let mut pts = Vec::new();
        if mallet {
            pts.push(sp.add_scaled(
                V3::new(0.0, 0.0, 1.0).apply_quaternion(sq),
                arm("mallet").head.unwrap_or(0.0),
            ));
        } else {
            let [a, b] = self.blade(sp, sq);
            for i in 0..=4 {
                pts.push(a.lerp(b, 0.25 + (0.75 * i as f64) / 4.0));
            }
        }
        for k in 0..self.ship.targets.len() {
            let b = self.ship.targets[k].bx;
            let Some(p) = pts.iter().copied().find(|p| {
                p.x > b.x0 - REACH
                    && p.x < b.x1 + REACH
                    && p.y > b.y0 - REACH
                    && p.y < b.y1 + REACH
                    && p.z > b.z0 - REACH
                    && p.z < b.z1 + REACH
            }) else {
                continue;
            };
            self.f_mut().mach_struck = true;
            let f = self.f();
            let slam = f.mode == "leap";
            let amount = if mallet {
                (if slam { HARM::LEAP * 1.2 } else { HARM::MALLET }) * (1.0 + 0.6 * f.load)
            } else {
                harm_or_3(if f.mode == "recover" { "swing" } else { f.mode })
            };
            let id = self.ship.targets[k].id.clone();
            self.hit_machine(&id, amount, p, if mallet { "pound" } else { "cut" });
            return;
        }
    }

    // ================================================================ each step
    /// The graph stepped with the physics, and what follows from it: its events as 'sys', the haulers, robots out of
    /// the fabricator, and locked doors opening or shutting.
    pub fn step_ship(&mut self) {
        let Some(s) = &mut self.systems else { return };
        s.step(DT);
        let events = std::mem::take(&mut s.events);
        for e in events {
            let mut data = ev!["what" => e.kind, "id" => e.id, "room" => e.room, "t" => e.t];
            data.extend(e.more);
            self.emit("sys", data);
            if e.kind == "robot_ready" {
                self.ship.built = 3.min(self.ship.built + 1);
            }
        }
        // haulers, while their charger keeps them running: scrap from the hold's pile to the fabricator, and the
        // wrecks of fallen robots back to the pile (so a dark hold slowly starves the fabricator)
        self.ship.haul_t -= DT;
        if self.ship.haul_t <= 0.0 {
            self.ship.haul_t = HAUL;
            let s = self.systems.as_mut().unwrap();
            if s.node("charger_hold").is_some_and(|n| n.working > 0.5) {
                let got = s.take("scrap_hold", LOAD);
                s.deliver("fabricator", got);
                if self.ship.wrecks > 0 {
                    s.deliver("scrap_hold", WRECK * self.ship.wrecks as f64);
                }
                self.ship.wrecks = 0;
            }
        }
        // the fabricator's robots walk out when the bay is short of them
        self.ship.built_wait -= DT;
        if self.ship.built > 0 && self.ship.built_wait <= 0.0 && self.cfg.mobs > 0 {
            let alive = self.mobs.alive().filter(|z| z.guard.is_none()).count();
            if alive < self.cfg.mobs
                && let Some(f) = self.machines.iter().find(|m| m.id == "fabricator")
            {
                let out = f.size[2] / 2.0 + 0.9;
                let p = V3::new(f.p.x + f.yaw.sin() * out, 0.0, f.p.z + f.yaw.cos() * out);
                let p = self.map.as_ref().map_or(p, |m| m.free(p, 0.4));
                if self.spawn_from_fabricator(p) {
                    self.ship.built -= 1;
                    self.emit(
                        "sys",
                        ev!["what" => "robot_out", "id" => "fabricator", "room" => "fab_bay", "p" => p],
                    );
                }
                self.ship.built_wait = 1.5;
            }
        }
        // locked doors: open while what holds them shut is not working, or once the door itself is broken
        let n = self.map.as_ref().map_or(0, |m| m.doors.len());
        for k in 0..n {
            let d = &self.map.as_ref().unwrap().doors[k];
            if d.lock.is_none() {
                continue;
            }
            let (id, locked) = (d.id.clone(), d.locked);
            let open = self.door_should(d);
            if open == Some(true) && locked {
                self.unlock(&id);
            } else if open == Some(false) && !locked && self.door_clear(&self.map.as_ref().unwrap().doors[k]) {
                self.lock(&id);
            }
        }
    }
    /// Some(true): open it; Some(false): shut it; None: leave it as it is.
    pub fn door_should(&self, d: &Door) -> Option<bool> {
        let s = self.systems.as_ref()?;
        if self.ship.targets.iter().any(|t| t.id == d.id) && s.node(&d.id).is_some_and(|n| n.broken) {
            return Some(true);
        }
        let lock = d.lock.as_ref()?;
        if lock.kind != "power" || lock.node.is_empty() {
            return None;
        }
        let n = s.node(&lock.node)?;
        let w = if n.on == 0.0 { 0.0 } else { n.working }; // a switched-off breaker passes nothing, whatever its health
        if w < 0.5 {
            Some(true)
        } else if w > SHUT_ABOVE {
            Some(false)
        } else {
            None
        }
    }
    /// Nobody standing in the doorway.
    pub fn door_clear(&self, d: &Door) -> bool {
        let b = d.bx;
        let near = |p: V3| p.x > b.x0 - 0.7 && p.x < b.x1 + 0.7 && p.z > b.z0 - 0.7 && p.z < b.z1 + 0.7;
        if self.crew.iter().any(|c| near(c.f.pos)) {
            return false;
        }
        if self.mobs.alive().any(|z| near(z.pos)) {
            return false;
        }
        if self.monster.alive && near(self.monster.pos) {
            return false;
        }
        true
    }

    /// STAND-IN until mobs.rs lands `spawn_mob`: the JS called `this.spawnMob(false, p)` (awake, at p) and went on
    /// only if it made one. Then the body is `self.spawn_mob(false, Some(p)).is_some()`; until then the fabricator
    /// never sends a robot out.
    fn spawn_from_fabricator(&mut self, _p: V3) -> bool {
        false
    }
}

/// JS `HARM[mode] || 3`: what a sword strike in this mode does to a machine.
fn harm_or_3(mode: &str) -> f64 {
    crate::arms::harm_of(mode).filter(|&h| h != 0.0).unwrap_or(3.0)
}
