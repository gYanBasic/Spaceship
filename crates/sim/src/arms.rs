//! What the fighter carries, how each weapon does its harm, and what a killing blow does to a body (src/arms.js).
//!
//! Ported in full: the tables (ARMS, HARM), equip, hurt and the three killing blows (one clean plane, broken to pieces,
//! a hole straight through), carving cubes out and what falls apart after, a ray through cubes (cast) and the bore it
//! burns, the gun (shoot, bolts, the beam) and the mallet (its pass, pound, bounce).
//!
//! What it calls in files other agents own (fighter.rs `quake`, mobs.rs `finish_mobs`, `shot_mob`, `hurt_mob`,
//! `scorch_mob`, `pound_mobs`, `knock_mob`, ship.rs `owner_of`, `hit_machine`, `beam_machine`, `blast_machines`) comes
//! through the `StandIn` trait at the bottom until those land.
use std::collections::BTreeMap;
use std::f64::consts::PI;

use rapier3d::prelude::*;

use crate::core::{DT, GROUP, MobId, Owner, Part, PartId, groups};
use crate::fighter::Beam;
use crate::map::Box3;
use crate::math::{UP, V3, Z, clamp, lerp, wrap, yaw_dir, yaw_of};
use crate::sim::Sim;
use crate::voxels::V;

/// One weapon. grip: how far the rear hand sits behind the weapon's balance point. front: the second hand. ends: the
/// stretch that can touch things. skills: what the buttons do with it.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub name: &'static str,
    pub hands: u32,
    pub mass: f64,
    pub grip: f64,
    pub front: f64,
    pub ends: [f64; 2],
    pub head: Option<f64>,
    pub muzzle: Option<f64>,
    pub draw: f64,
    pub gather: f64,
    /// held at the hip: no block, no leap slam
    pub hip: bool,
    pub skills: &'static [&'static str],
}

// Q is the thrust with the sword and the leap slam with the mallet; the gun has neither, and no block.
pub const ARMS: [Arm; 4] = [
    Arm {
        name: "sword",
        hands: 1,
        mass: 7.0,
        grip: 0.78,
        front: -0.8,
        ends: [-0.52, 0.98],
        head: None,
        muzzle: None,
        draw: 1.0,
        gather: 1.0,
        hip: false,
        skills: &["attack", "block", "thrust", "bash", "dodge", "jump"],
    },
    Arm {
        name: "mallet",
        hands: 2,
        mass: 13.0,
        grip: 0.82,
        front: -0.4,
        ends: [-0.6, 0.85],
        head: Some(0.72),
        muzzle: None,
        draw: 1.35,
        gather: 1.6,
        hip: false,
        skills: &["attack", "block", "slam", "bash", "dodge", "jump"],
    },
    Arm {
        name: "gun",
        hands: 2,
        mass: 9.0,
        grip: 0.42,
        front: 0.26,
        ends: [-0.4, 1.1],
        head: None,
        muzzle: Some(1.2),
        draw: 1.0,
        gather: 1.0,
        hip: true,
        skills: &["attack", "bash", "dodge", "jump"],
    },
    // mines: a short launcher held at the hip like the gun. Left click lobs a sticky mine, E sets them all off.
    Arm {
        name: "mines",
        hands: 2,
        mass: 8.0,
        grip: 0.4,
        front: 0.24,
        ends: [-0.35, 0.8],
        head: None,
        muzzle: Some(0.78),
        draw: 1.0,
        gather: 1.0,
        hip: true,
        skills: &["attack", "bash", "dodge", "jump"],
    },
];

/// A weapon by name (JS `ARMS[name]`). Unknown names get the sword, so a bad config never panics.
pub fn arm(name: &str) -> &'static Arm {
    ARMS.iter().find(|a| a.name == name).unwrap_or(&ARMS[0])
}
/// The weapon's name as the one static string the sim compares (`F.arm`, `S.kind`), or None if there is none.
pub fn arm_named(name: &str) -> Option<&'static str> {
    ARMS.iter().find(|a| a.name == name).map(|a| a.name)
}

/// Damage per attack, out of 200 (LIFE in monster.rs).
#[allow(non_snake_case)]
pub mod HARM {
    pub const SWING: f64 = 6.0;
    pub const CHOP: f64 = 3.0;
    pub const THRUST: f64 = 11.0;
    pub const LEAP: f64 = 12.0;
    pub const QUAKE: f64 = 4.0;
    pub const BASH: f64 = 3.0;
    pub const MALLET: f64 = 9.0;
    pub const BOLT: f64 = 1.7;
    pub const BEAM: f64 = 13.0;
    pub const MINE: f64 = 7.0;
}
/// JS `HARM[mode]` for a fighter's mode: None for modes that do no harm by themselves.
pub fn harm_of(mode: &str) -> Option<f64> {
    Some(match mode {
        "swing" => HARM::SWING,
        "chop" => HARM::CHOP,
        "thrust" => HARM::THRUST,
        "leap" => HARM::LEAP,
        "quake" => HARM::QUAKE,
        "bash" => HARM::BASH,
        "mallet" => HARM::MALLET,
        "bolt" => HARM::BOLT,
        "beam" => HARM::BEAM,
        "mine" => HARM::MINE,
        _ => return None,
    })
}

pub const BOLT: f64 = 42.0;
pub const REACH: f64 = 9.0;

/// How a blow lands: kind cut | blunt | pierce, where, which way, an overhead cut, and its size.
#[derive(Clone, Debug)]
pub struct How {
    pub kind: &'static str,
    pub at: V3,
    pub dir: V3,
    pub over: bool,
    /// 0 when not given (the JS then used its own default per kind)
    pub size: f64,
}

/// The blow that emptied the monster, carried out in full at the end of the step, and whose it was.
#[derive(Clone, Debug)]
pub struct Finish {
    pub how: How,
    pub by: usize,
}

/// A bolt from the gun.
#[derive(Clone, Debug)]
pub struct Bolt {
    pub id: u32,
    pub p: V3,
    pub pp: V3,
    pub v: V3,
    pub t: f64,
    pub by: usize,
    pub dead: bool,
}

/// The plane of a killing cut, for whatever else stands in it (JS `{ from, e, n, side, R }` passed to finishMobs).
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub from: V3,
    pub e: V3,
    pub n: V3,
    pub side: V3,
    /// `R` of the JS
    pub r: f64,
}

/// The first solid cube along a line: which part, how far along, and where (JS `{ part, t, p }`).
#[derive(Clone, Copy, Debug)]
pub struct Cast {
    pub part: PartId,
    pub t: f64,
    pub p: V3,
}

/// Where the bound fighter's beam runs this step, for the view (JS `F.beam.a`, `d`, `r`, `b`, `hit`). The count `n`
/// lives on `Fighter::beam`; this line is there exactly while that is Some.
#[derive(Clone, Copy, Debug)]
pub struct BeamLine {
    pub a: V3,
    pub d: V3,
    pub r: f64,
    pub b: V3,
    pub hit: bool,
}

/// What arms.js kept on the sim: bolts in flight, the killing blow waiting for the end of the step, the pieces held
/// still after a bore, and when cut halves may meet the fighter again.
#[derive(Clone, Debug, Default)]
pub struct Arms {
    pub bolts: Vec<Bolt>,
    /// bolts fired so far, for their ids (JS boltN)
    pub bolt_n: u32,
    pub finish: Option<Finish>,
    /// JS solidAt: 0 when nothing is waiting
    pub solid_at: f64,
    pub hang: Option<Vec<RigidBodyHandle>>,
    pub hang_at: f64,
    /// each crew member's beam as last drawn, by crew index (see BeamLine)
    pub beams: BTreeMap<usize, BeamLine>,
}

/// JS `x || 1`: a side or direction that was never set counts as 1.
fn or1(x: f64) -> f64 {
    if x != 0.0 && !x.is_nan() { x } else { 1.0 }
}
/// JS `Math.sign(x) || 1`.
fn sign_or1(x: f64) -> f64 {
    if x < 0.0 { -1.0 } else { 1.0 }
}
/// What a killing blow takes with it: anything not the fighter's and not a robot's.
fn mine(p: &Part) -> bool {
    p.owner != Owner::F && p.z.is_none()
}

impl Sim {
    /// Takes up another weapon, if the fighter is free to.
    pub fn equip(&mut self, kind: &str) -> bool {
        let Some(kind) = arm_named(kind) else { return false };
        let a = arm(kind);
        let w = self.who;
        {
            let c = &self.crew[w];
            if c.f.arm == kind && c.s.kind == kind {
                return false;
            }
            if !c.f.up || !["guard", "recover", "windup", "charge", "brace", "fire", "draw"].contains(&c.f.mode) {
                return false;
            }
        }
        self.arm = kind;
        let sword_mass = self.cfg.sword_mass;
        let c = &mut self.crew[w];
        c.f.arm = kind;
        c.s.kind = kind;
        c.s.mass = if kind == "sword" { sword_mass } else { a.mass };
        c.s.inertia = c.s.mass * 0.26;
        let (m, i, rb) = (c.s.mass, c.s.inertia, c.s.rb);
        self.world.bodies[rb].set_additional_mass_properties(
            MassProperties::new(
                Vector::ZERO,
                m as f32,
                Vector::new(i as f32, i as f32, (i * 0.3) as f32),
            ),
            true,
        );
        let c = &mut self.crew[w];
        c.s.tp = None;
        c.s.td = None;
        let f = &mut c.f;
        f.mode = "guard";
        f.t = 0.0;
        f.load = 0.0;
        f.beam = None;
        f.queued = None;
        f.plan = None;
        f.block = f.block && a.skills.contains(&"block");
        let p = f.pos.set_y(1.2);
        self.arms.beams.remove(&w);
        self.emit("equip", ev!["kind" => kind, "p" => p]);
        true
    }

    // ================================================================ health, and the blow that ends it
    /// The monster takes harm. The blow that empties it is carried out in full at the end of this step.
    pub fn hurt(&mut self, amount: f64, how: How) {
        if !self.monster.alive || self.arms.finish.is_some() {
            return;
        }
        let k = self.monster_give(yaw_of(self.f().pos - self.monster.pos)).k;
        self.monster.hp -= amount * k;
        self.log.harm += amount * k;
        self.emit("hurt", ev!["p" => how.at, "amount" => amount * k]);
        if self.monster.hp <= 0.0 {
            let dir = how.dir.normalize();
            self.arms.finish = Some(Finish {
                how: How { dir, ..how },
                by: self.who,
            });
        }
    }
    pub fn finish_now(&mut self) {
        let Some(f) = self.arms.finish.take() else { return };
        if !self.monster.alive {
            return;
        }
        self.monster.hp = 0.0;
        let w = self.who;
        let (mark, aim_yaw, fpos, fair, fdir) = {
            let ff = &self.crew[w].f;
            (ff.mark, ff.aim_yaw, ff.pos, ff.air, or1(ff.dir))
        };
        let aimed = mark.filter(|&m| self.parts[m].limb.is_some() && self.parts.has(m) && self.parts[m].attached);
        let heart = self.parts[aimed.unwrap_or(self.monster.body)].mid();
        self.kill_monster();
        self.log.finish = Some(f.how.kind.to_string());
        let how = f.how;
        if how.kind == "cut" {
            // one clean plane, far past the tip of the blade, through everything in it
            let u = yaw_dir(aim_yaw);
            let from = fpos.set_y(1.25 + fair);
            let to = if aimed.is_some() {
                heart
            } else {
                heart.set_y((heart.y * 0.9).max(1.2))
            };
            let e0 = to - from;
            let flat = e0.x.hypot(e0.z);
            let mut e = V3::new(u.x * flat, clamp(e0.y, -flat * 0.8, flat * 1.3), u.z * flat).normalize();
            let mut side = yaw_dir(aim_yaw + PI / 2.0);
            if how.over {
                e = u.set_y(0.35).normalize();
                // (JS: side.copy(UP) runs before its argument side.clone() is read, so this comes out as UP)
                side = UP.add_scaled(UP, 0.12).normalize();
            } else {
                side = side.add_scaled(UP, fdir * 0.16).normalize();
            }
            let n = e.cross(side).normalize();
            side = n.cross(e).normalize();
            let keep = |p: V3| {
                let d = p - from;
                let r = d.length();
                r > REACH || d.dot(e) < 0.1 * r
            };
            for id in self.parts.ids() {
                let p = &self.parts[id];
                if !mine(p) {
                    continue;
                }
                let g = &p.grid;
                let mut gone = Vec::new();
                g.each(|x, y, z, _, _| {
                    let w = p.world(V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64)));
                    if (w - from).dot(n).abs() < 0.075 && !keep(w) {
                        gone.push((x, y, z, w));
                    }
                });
                if !gone.is_empty() {
                    self.carve(id, &gone, how.dir, "cut");
                }
            }
            for id in self.parts.ids() {
                let p = &self.parts[id];
                let Some(rb) = p.rb.filter(|_| mine(p)) else { continue };
                let c = p.mid();
                let s = sign_or1((c - from).dot(n));
                let b = &mut self.world.bodies[rb];
                let v = V3::from(b.linvel()).add_scaled(n, s * 1.5).add_scaled(
                    if how.over { u } else { side },
                    (if s > 0.0 { 1.6 } else { 0.3 }) * if how.over { 0.5 } else { fdir },
                );
                b.set_linvel(v.r(), true);
            }
            let plane = Plane {
                from,
                e,
                n,
                side,
                r: REACH,
            };
            self.finish_mobs(&how, Some(&plane));
            self.emit(
                "finish",
                ev![
                    "kind" => "cut",
                    "p" => from,
                    "e" => e,
                    "side" => side,
                    "R" => REACH,
                    "dir" => if how.over { -1.0 } else { fdir },
                    "at" => how.at
                ],
            );
        } else if how.kind == "blunt" {
            // broken to pieces where it was hit, and the pieces leave on the far side
            let r = if how.size != 0.0 { how.size } else { 1.6 };
            let mut c = how.at.add_scaled(how.dir, r * 0.45);
            if aimed.is_none() && c.y < heart.y - 0.6 {
                c.y = lerp(c.y, heart.y, 0.45);
            }
            let mut seeds = Vec::with_capacity(30);
            for _ in 0..30 {
                let o = self.random_v3();
                seeds.push(c + o.scale(r * 1.7));
            }
            for id in self.parts.ids() {
                let p = &self.parts[id];
                if mine(p) && p.p.distance_to(c) < p.rad + r {
                    self.shatter(id, c, r, &seeds, how.dir);
                }
            }
            for id in self.parts.ids() {
                let p = &self.parts[id];
                let Some(rb) = p.rb.filter(|_| mine(p) && p.role != "shard") else {
                    continue;
                };
                let b = &mut self.world.bodies[rb];
                let v = V3::from(b.linvel()).add_scaled(how.dir, 3.0);
                b.set_linvel(v.set_y(v.y + 1.0).r(), true); // (JS: setY reads v after the add)
            }
            self.finish_mobs(
                &How {
                    at: c,
                    size: r,
                    ..how.clone()
                },
                None,
            );
            self.emit("finish", ev!["kind" => "blunt", "p" => c, "dir" => how.dir, "R" => r]);
        } else {
            // a hole straight through
            let r = if how.size != 0.0 { how.size } else { 0.55 };
            self.bore(how.at.add_scaled(how.dir, -0.8), how.dir, r, 14.0, true);
            for id in self.parts.ids() {
                let p = &self.parts[id];
                let Some(rb) = p.rb.filter(|_| mine(p)) else { continue };
                let b = &mut self.world.bodies[rb];
                let v = V3::from(b.linvel()).add_scaled(how.dir, 1.1);
                b.set_linvel(v.r(), true);
            }
            let mut hang = Vec::new();
            for id in self.parts.ids() {
                let p = &self.parts[id];
                let Some(rb) = p.rb.filter(|_| mine(p) && p.grid.count > 200) else {
                    continue;
                };
                hang.push(rb);
                self.world.bodies[rb].set_body_type(RigidBodyType::Fixed, true);
            }
            self.arms.hang = Some(hang);
            self.arms.hang_at = self.time + 0.5; // it stands there with a hole in it for a moment before it knows it is dead
            self.finish_mobs(&how, None);
            self.emit(
                "finish",
                ev!["kind" => "pierce", "p" => how.at, "dir" => how.dir, "R" => r],
            );
        }
        for id in self.parts.ids() {
            let p = &mut self.parts[id];
            if mine(p) && p.rb.is_some() {
                p.hits = GROUP::GROUND | GROUP::RAG;
                let (me, hits) = (p.me, p.hits);
                if let Some(col) = p.col
                    && let Some(c) = self.world.colliders.get_mut(col)
                {
                    c.set_collision_groups(groups(me, hits));
                }
            }
        }
        self.arms.solid_at = self.time + 1.6; // halves start out inside each other's boxes: let them part first
    }
    pub fn settled(&mut self) {
        if self.arms.hang.is_some() && self.time > self.arms.hang_at {
            for rb in self.arms.hang.take().unwrap_or_default() {
                if let Some(b) = self.world.bodies.get_mut(rb) {
                    b.set_body_type(RigidBodyType::Dynamic, true);
                }
            }
        }
        if self.arms.solid_at == 0.0 || self.time < self.arms.solid_at {
            return;
        }
        self.arms.solid_at = 0.0;
        for id in self.parts.ids() {
            let p = &mut self.parts[id];
            if p.owner != Owner::F
                && p.z.is_none()
                && p.rb.is_some()
                && !p.attached
                && let Some(col) = p.col
            {
                p.hits |= GROUP::FIGHTER;
                let (me, hits) = (p.me, p.hits);
                if let Some(c) = self.world.colliders.get_mut(col) {
                    c.set_collision_groups(groups(me, hits));
                }
            }
        }
    }
    /// Three dice, each less a half: JS `new V3(Math.random() - 0.5, Math.random() - 0.5, Math.random() - 0.5)`.
    fn random_v3(&mut self) -> V3 {
        let x = self.random() - 0.5;
        let y = self.random() - 0.5;
        let z = self.random() - 0.5;
        V3::new(x, y, z)
    }

    /// Take cubes out of a part for good, heat what is left around the edge, and let whatever hung on them go.
    /// gone: (x, y, z, where in the world).
    pub fn carve(&mut self, id: PartId, gone: &[(usize, usize, usize, V3)], dir: V3, why: &str) {
        for &(x, y, z, _) in gone {
            self.parts[id].grid.set(x, y, z, 0);
        }
        if why != "chip" {
            for &(x, y, z, _) in gone {
                for a in -1i64..=1 {
                    for b in -1i64..=1 {
                        for c in -1i64..=1 {
                            let (qx, qy, qz) = (x as i64 + a, y as i64 + b, z as i64 + c);
                            if self.parts[id].grid.get(qx, qy, qz) != 0 {
                                let h = self.time + self.random() * 0.5;
                                let g = &mut self.parts[id].grid;
                                let i = g.i(qx as usize, qy as usize, qz as usize);
                                g.heat[i] = h as f32;
                            }
                        }
                    }
                }
            }
        }
        self.log.cut += gone.len();
        let pts: Vec<V3> = gone.iter().map(|x| x.3).collect();
        self.emit(
            if why == "chip" { "chips" } else { "melt" },
            ev!["pts" => pts, "v" => dir.scale(3.0), "dir" => dir, "s" => 9.0],
        );
        self.apart(id);
    }
    pub fn apart(&mut self, id: PartId) {
        self.parts[id].version += 1; // cubes are gone: draw it again (a robot's parts settle elsewhere, but must still be redrawn)
        if self.parts[id].z.is_some() {
            return;
        }
        if id == self.monster.body && self.parts[id].rb.is_some() {
            self.cleave();
        } else if self.parts.has(id) {
            let what = match self.parts[id].limb {
                Some(l) => self.monster.limbs[l].name.to_string(),
                None => self.parts[id].role.clone(),
            };
            self.settle(id, &what);
        }
    }
    /// The trunk is in pieces: each limb goes with the piece its root is in.
    pub fn cleave(&mut self) {
        let id = self.monster.body;
        let v = self.vel_of(id);
        let loose = |sim: &Sim, l: usize| -> Option<PartId> {
            let s = sim.monster.limbs[l].all[0];
            let p = &sim.parts[s];
            (p.joint.is_some() && p.prev.is_none() && p.rb.is_some()).then_some(s)
        };
        let comps = self.parts[id].grid.components();
        let (label, sizes) = (comps.label, comps.sizes);
        let keep: i64 = match sizes.iter().copied().max() {
            Some(mx) => sizes.iter().position(|&s| s == mx).unwrap_or(0) as i64,
            None => -1,
        };
        let mut root: Vec<(usize, i64)> = Vec::new();
        for l in 0..self.monster.limbs.len() {
            if loose(self, l).is_some() {
                let a = self.monster.limbs[l].anchor;
                let i = self.parts[id].grid.nearest(a.x, a.y, a.z, 1.0);
                root.push((l, i.map_or(-1, |i| label[i] as i64)));
            }
        }
        let mut of: BTreeMap<i64, Option<PartId>> = BTreeMap::new();
        for (cid, &size) in sizes.iter().enumerate() {
            if cid as i64 != keep {
                of.insert(cid as i64, self.break_off(id, &label, cid as i16, size, v));
            }
        }
        for (l, cid) in root {
            if cid == keep {
                continue;
            }
            let s = loose(self, l).expect("still loose");
            let to = of.get(&cid).copied().flatten();
            if let Some(j) = self.parts[s].joint.take() {
                self.world.remove_impulse_joint(j);
            }
            // STAND-IN until monster.rs has Limb.home and Limb.adrift (read by limbPose):
            // self.monster.limbs[l].home = None;
            if let Some(to) = to
                && let Some(trb) = self.parts[to].rb
            {
                let srb = self.parts[s].rb.expect("loose root has a body");
                let joint = SphericalJointBuilder::new()
                    .local_anchor1(self.monster.limbs[l].anchor.r())
                    .local_anchor2(Vector::ZERO);
                self.parts[s].joint = Some(self.world.insert_impulse_joint(trb, srb, joint));
                // self.monster.limbs[l].home = Some(to);
            } else {
                // self.monster.limbs[l].adrift = true;
            }
        }
        if keep < 0 {
            if let Some(rb) = self.parts[id].rb.take() {
                self.world.remove_body(rb);
            }
            if let Some(col) = self.parts[id].col.take() {
                self.by_col.remove(&col);
            }
            self.parts[id].on = false;
            self.parts.delete(id);
            return;
        }
        self.parts[id].refresh();
        self.fit_collider(id, None);
    }
    /// Break what lies within r of c into chunks, one per seed, thrown along dir.
    pub fn shatter(&mut self, id: PartId, c: V3, r: f64, seeds: &[V3], dir: V3) {
        let mut label = vec![-1i16; self.parts[id].grid.mat.len()];
        let mut n = vec![0usize; seeds.len()];
        let mut chips: Vec<(usize, usize, usize, V3)> = Vec::new();
        let mut any = false;
        {
            let p = &self.parts[id];
            let g = &p.grid;
            g.each(|x, y, z, _, i| {
                let w = p.world(V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64)));
                let d = w.distance_to(c);
                if d > r * (0.86 + (((x * 7) ^ (y * 13) ^ (z * 5)) % 9) as f64 * 0.03) {
                    return;
                }
                let (mut a, mut b, mut k) = (1e9, 1e9, 0);
                for (j, s) in seeds.iter().enumerate() {
                    let q = s.distance_to_sq(w);
                    if q < a {
                        b = a;
                        a = q;
                        k = j;
                    } else if q < b {
                        b = q;
                    }
                }
                any = true;
                if b.sqrt() - a.sqrt() < 0.05 {
                    chips.push((x, y, z, w));
                } else {
                    label[i] = k as i16;
                    n[k] += 1;
                }
            });
        }
        if !any {
            return;
        }
        let v = self.vel_of(id);
        let mut out = Vec::new();
        for (k, &nk) in n.iter().enumerate() {
            if nk == 0 {
                continue;
            }
            if nk < 14 || self.parts.len() > 130 {
                let p = &self.parts[id];
                let g = &p.grid;
                g.each(|x, y, z, _, i| {
                    if label[i] == k as i16 {
                        chips.push((
                            x,
                            y,
                            z,
                            p.world(V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64))),
                        ));
                    }
                });
                continue;
            }
            let gr = self.parts[id].grid.extract(&label, k as i16).crop();
            out.push(gr);
        }
        let (pp, pq, ppp, ppq) = {
            let p = &self.parts[id];
            (p.p, p.q, p.pp, p.pq)
        };
        for gr in out {
            let q = self.parts.make(gr, Owner::D, "shard");
            let qp = &mut self.parts[q];
            qp.p = pp;
            qp.q = pq;
            qp.pp = ppp;
            qp.pq = ppq;
            let off = qp.mid() - c;
            let a = 5.0 + self.random() * 7.0;
            let b = 2.0 + self.random() * 2.0;
            let y = 1.0 + self.random() * 3.0;
            let vel = v.l.add_scaled(dir, a).add_scaled(off.normalize(), b) + V3::new(0.0, y, 0.0);
            let spin = self.random_v3().scale(14.0);
            let rb = self.body_for(q, GROUP::DEBRIS, GROUP::GROUND | GROUP::RAG, Some(vel), Some(spin));
            self.parts[q].rb = Some(rb);
            self.world.bodies[rb].enable_ccd(true);
            self.parts.add(q);
        }
        for &(x, y, z, _) in &chips {
            self.parts[id].grid.set(x, y, z, 0);
        }
        if !chips.is_empty() {
            let pts: Vec<V3> = chips.iter().map(|x| x.3).collect();
            let rust = self.parts[id].z.is_some();
            self.emit("chips", ev!["pts" => pts, "dir" => dir, "s" => 8.0, "rust" => rust]);
        }
        if self.parts[id].grid.count == 0 && id != self.monster.body {
            if let Some(l) = self.parts[id].limb {
                let name = self.monster.limbs[l].name;
                self.drop(id, name);
            } else {
                if let Some(rb) = self.parts[id].rb.take() {
                    self.world.remove_body(rb);
                }
                if let Some(col) = self.parts[id].col.take() {
                    self.by_col.remove(&col);
                }
                self.parts[id].on = false;
                self.parts.delete(id);
            }
        } else {
            self.apart(id);
        }
    }

    // ================================================================ a ray through cubes
    /// The cube of a part at a world point, if one is there and not pushed aside.
    pub fn hit_cell(&self, id: PartId, w: V3) -> Option<(i64, i64, i64)> {
        let p = &self.parts[id];
        let g = &p.grid;
        let l = (w - p.p).apply_quaternion(p.q.invert()) / V;
        let x = (l.x + g.ox).floor() as i64;
        let y = (l.y + g.oy).floor() as i64;
        let z = (l.z + g.oz).floor() as i64;
        (g.seen(x, y, z) != 0).then_some((x, y, z))
    }
    /// The first solid cube along a line.
    pub fn cast(&self, from: V3, dir: V3, len: f64) -> Option<Cast> {
        let mut best: Option<Cast> = None;
        for (id, p) in self.parts.iter() {
            if p.owner == Owner::F {
                continue;
            }
            let c = p.p - from;
            let along = c.dot(dir);
            if along < -p.rad || along > len + p.rad || c.add_scaled(dir, -along).length() > p.rad {
                continue;
            }
            let iq = p.q.invert();
            let o = (from - p.p).apply_quaternion(iq);
            let d = dir.apply_quaternion(iq);
            let (half, mid) = (p.b.half, p.b.mid);
            let mut t0: f64 = 0.0;
            let mut t1: f64 = best.map_or(len, |b| b.t);
            for i in 0..3 {
                let (oi, di) = (o.get_component(i), d.get_component(i));
                let a = mid[i] - half[i] - oi;
                let b = mid[i] + half[i] - oi;
                if di.abs() < 1e-6 {
                    if a > 0.0 || b < 0.0 {
                        t1 = -1.0;
                    }
                    continue;
                }
                let u = a / di;
                let w = b / di;
                t0 = t0.max(u.min(w));
                t1 = t1.min(u.max(w));
            }
            let g = &p.grid;
            let mut t = t0;
            while t <= t1 {
                if g.seen(
                    ((o.x + d.x * t) / V + g.ox).floor() as i64,
                    ((o.y + d.y * t) / V + g.oy).floor() as i64,
                    ((o.z + d.z * t) / V + g.oz).floor() as i64,
                ) != 0
                {
                    best = Some(Cast {
                        part: id,
                        t,
                        p: from.add_scaled(dir, t),
                    });
                    break;
                }
                t += V * 0.5;
            }
        }
        best
    }
    /// Burn out a round channel. In a living monster the cubes only give way for a moment; in dead matter, or when it
    /// is the killing shot, they are gone. Returns how many cubes were in it.
    pub fn bore(&mut self, from: V3, dir: V3, r: f64, len: f64, for_good: bool) -> usize {
        let mut n = 0;
        for id in self.parts.ids() {
            let (stay, cells) = {
                let p = &self.parts[id];
                if p.owner == Owner::F || (p.z.is_some_and(|z| self.mobs.get(z).alive) && !p.gone) {
                    continue;
                }
                let c = p.p - from;
                let along = clamp(c.dot(dir), 0.0, len);
                if c.add_scaled(dir, -along).length() > p.rad + r {
                    continue;
                }
                let stay = !for_good && self.monster.alive && p.owner == Owner::M && (p.limb.is_none() || p.attached);
                let mut cells = Vec::new();
                p.grid.each(|x, y, z, _, i| cells.push((x, y, z, i)));
                (stay, cells)
            };
            let mut gone = Vec::new();
            let mut any = false;
            for (x, y, z, i) in cells {
                let w = {
                    let p = &self.parts[id];
                    let g = &p.grid;
                    if g.parted[i] != 0 && stay {
                        continue;
                    }
                    p.world(V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64)))
                };
                let rel = w - from;
                let a = rel.dot(dir);
                if !(0.0..=len).contains(&a) {
                    continue;
                }
                let d = (rel.length_sq() - a * a).max(0.0).sqrt();
                if d > r + V * 1.3 {
                    continue;
                }
                if d > r {
                    let h = self.time - 0.3 + self.random() * 0.4;
                    self.parts[id].grid.heat[i] = h as f32;
                    any = true;
                    continue;
                }
                n += 1;
                if stay {
                    let until = self.time + 0.35 + self.random() * 0.5;
                    self.parts[id].grid.part(i, until);
                    any = true;
                } else {
                    gone.push((x, y, z, w));
                }
            }
            if !gone.is_empty() {
                self.carve(id, &gone, dir, "bore");
            } else if any {
                self.parts[id].version += 1;
            }
        }
        n
    }

    // ================================================================ the gun
    /// Where the bound fighter's muzzle is, and which way it points (JS `{ p, d }`).
    pub fn muzzle(&self) -> (V3, V3) {
        let s = self.s();
        let d = Z.apply_quaternion(s.q);
        let at = arm(self.f().arm).muzzle.or(arm("gun").muzzle).unwrap_or(1.2);
        (s.p.add_scaled(d, at), d)
    }
    pub fn shoot(&mut self) {
        let (p, mut d) = self.muzzle();
        let to = (self.gun_aim() - p).normalize();
        if to.dot(d) > 0.9 {
            d = to;
        }
        self.arms.bolt_n += 1;
        let id = self.arms.bolt_n;
        self.arms.bolts.push(Bolt {
            id,
            p,
            pp: p,
            v: d.scale(BOLT),
            t: 0.0,
            by: self.who,
            dead: false,
        });
        self.emit("shot", ev!["p" => p, "d" => d]);
        let w = self.who;
        let (srb, root, air) = (self.crew[w].s.rb, self.crew[w].f.root, self.crew[w].f.air);
        self.world.bodies[srb].apply_impulse(d.scale(-26.0).r(), true);
        if air < 0.06 {
            self.world.bodies[root].apply_impulse(d.set_y(0.0).scale(-55.0).r(), true);
        }
    }
    pub fn gun_aim(&self) -> V3 {
        let f = self.f();
        match f.point {
            Some(p) => p,
            None => f.aim.set_y(f.aim.y.max(1.15)),
        }
    }
    pub fn step_bolts(&mut self) {
        for bi in 0..self.arms.bolts.len() {
            let (bp, bv, by) = {
                let b = &self.arms.bolts[bi];
                (b.p, b.v, b.by)
            };
            let dir = bv.normalize();
            let len = BOLT * DT;
            let h = self.cast(bp, dir, len);
            {
                let b = &mut self.arms.bolts[bi];
                b.t += DT;
                b.pp = b.p;
            }
            let wall = self.solid_ray(bp, dir, len); // in the ship: walls, machines and shut doors stop a bolt; in the deep room its floors
            if let Some(wall) = wall
                && h.is_none_or(|h| wall.t < h.t)
            {
                self.arms.bolts[bi].dead = true;
                self.emit("scorch", ev!["p" => wall.p, "n" => wall.n, "ground" => true]);
                if let Some(id) = self.owner_of(wall.bx.as_ref()) {
                    // a machine or a locked door takes the hit
                    if by < self.crew.len() {
                        self.bind(by);
                    }
                    self.hit_machine(&id, HARM::BOLT, wall.p, "bolt");
                }
                continue;
            }
            let Some(h) = h else {
                let deep = self.deep;
                let b = &mut self.arms.bolts[bi];
                b.p = b.p.add_scaled(dir, len);
                let mut scorch = None;
                if b.p.y < 0.03 && !deep {
                    b.dead = true;
                    scorch = Some(b.p.set_y(0.03));
                }
                if b.t > 1.2 {
                    b.dead = true;
                }
                if let Some(p) = scorch {
                    self.emit("scorch", ev!["p" => p, "n" => UP, "ground" => true]);
                }
                continue;
            };
            self.arms.bolts[bi].dead = true;
            if by < self.crew.len() {
                self.bind(by); // what the bolt does, its shooter did
            }
            let p = h.part;
            let (z, gone) = (self.parts[p].z, self.parts[p].gone);
            if z.is_some_and(|z| self.mobs.get(z).alive) && !gone {
                self.emit("scorch", ev!["p" => h.p, "n" => -dir]);
                self.shot_mob(p, h.p, dir, HARM::BOLT, 0.11);
                continue;
            }
            let live = self.live_part(p);
            self.emit("scorch", ev!["p" => h.p, "n" => -dir]);
            if let Some(rb) = self.parts[p].rb {
                let j = dir.scale(70f64.min(self.parts[p].mass * 3.0));
                self.world.bodies[rb].apply_impulse_at_point(j.r(), h.p.r(), true);
            }
            if live {
                self.struck(Some(p), 60.0);
                self.hurt(
                    HARM::BOLT,
                    How {
                        kind: "pierce",
                        at: h.p,
                        dir,
                        over: false,
                        size: 0.55,
                    },
                );
                if self.arms.finish.is_some() {
                    let b = &mut self.arms.bolts[bi];
                    b.dead = false;
                    b.p = h.p;
                    continue;
                }
            }
            self.bore(h.p.add_scaled(dir, -0.1), dir, 0.15, 0.4, false);
        }
        self.arms.bolts.retain(|b| !b.dead);
    }
    /// A part of the living giant, still on it.
    fn live_part(&self, p: PartId) -> bool {
        let q = &self.parts[p];
        self.monster.alive && q.owner == Owner::M && (q.limb.is_none() || q.attached)
    }
    /// One unbroken line of light, drilling deeper the longer it stays on a spot.
    pub fn step_beam(&mut self) {
        let w = self.who;
        {
            let f = &mut self.crew[w].f;
            if f.mode != "beam" || !f.up {
                f.beam = None;
                self.arms.beams.remove(&w);
                return;
            }
        }
        let (p, d) = self.muzzle();
        let load = self.crew[w].f.load;
        let r = 0.1 + 0.18 * load;
        let n = {
            let beam = self.crew[w].f.beam.get_or_insert_with(Beam::default);
            beam.n += 1;
            beam.n
        };
        let h0 = self.cast(p, d, 40.0);
        let wall = self.solid_ray(p, d, h0.map_or(40.0, |h| h.t)); // in the ship the beam ends on a wall
        let h = if wall.is_some() { None } else { h0 };
        let mut end = match (&h, &wall) {
            (Some(h), _) => h.p,
            (None, Some(wall)) => wall.p,
            _ => p.add_scaled(d, 40.0),
        };
        if d.y < -0.01 && !self.deep {
            let t = -p.y / d.y;
            if t < p.distance_to(end) {
                end = p.add_scaled(d, t);
            }
        }
        self.arms.beams.insert(
            w,
            BeamLine {
                a: p,
                d,
                r,
                b: end,
                hit: h.is_some() || wall.is_some(),
            },
        );
        let root = self.crew[w].f.root;
        self.world.bodies[root].apply_impulse(d.set_y(0.0).scale(-420.0 * (0.5 + load) * DT).r(), true);
        let Some(h) = h else {
            if let Some(wall) = &wall
                && n.is_multiple_of(4)
            {
                self.emit("burn", ev!["p" => wall.p, "n" => wall.n]);
            }
            if let Some(wall) = wall
                && let Some(id) = self.owner_of(wall.bx.as_ref())
            {
                self.beam_machine(&id, HARM::BEAM * (0.6 + load) * DT, wall.p);
            }
            return;
        };
        let q = h.part;
        let (z, gone) = (self.parts[q].z, self.parts[q].gone);
        if let Some(z) = z
            && self.mobs.get(z).alive
            && !gone
        {
            let mob = self.mobs.get(z);
            if !mob.rag {
                let root = mob.root;
                self.world.bodies[root].apply_impulse(d.set_y(0.0).scale(500.0 * (0.4 + load) * DT).r(), true);
            }
            self.hurt_mob(
                z,
                HARM::BEAM * (0.6 + load) * DT,
                How {
                    kind: "pierce",
                    at: h.p,
                    dir: d,
                    over: false,
                    size: 0.3,
                },
                Some(q),
            );
            if n.is_multiple_of(4) {
                self.scorch_mob(q, h.p, r * 1.4);
                self.emit("burn", ev!["p" => h.p, "n" => -d]);
            }
            return;
        }
        let live = self.live_part(q);
        if let Some(rb) = self.parts[q].rb {
            let j = d.scale(self.parts[q].mass * 6.0 * DT);
            self.world.bodies[rb].apply_impulse_at_point(j.r(), h.p.r(), true);
        }
        if live {
            let mr = self.monster.root;
            self.world.bodies[mr].apply_impulse(d.set_y(0.0).scale(1500.0 * (0.4 + load) * DT).r(), true);
            self.struck(Some(q), 14.0);
            self.hurt(
                HARM::BEAM * (0.6 + load) * DT,
                How {
                    kind: "pierce",
                    at: h.p,
                    dir: d,
                    over: false,
                    size: 0.55 + 0.3 * load,
                },
            );
        }
        if n.is_multiple_of(4) {
            self.bore(h.p.add_scaled(d, -0.15), d, r * 1.15, 0.36, false);
            self.emit("burn", ev!["p" => h.p, "n" => -d]);
        }
    }

    // ================================================================ the mallet
    /// The mallet's head against everything it meets.
    pub fn mallet_pass(&mut self) {
        let w = self.who;
        let head = arm("mallet").head.unwrap_or(0.72);
        let (sp, spq, sp1, sq1) = {
            let s = &self.crew[w].s;
            (s.pp, s.pq, s.p, s.q)
        };
        let a = sp.add_scaled(Z.apply_quaternion(spq), head);
        let b = sp1.add_scaled(Z.apply_quaternion(sq1), head);
        let mv = b - a;
        let speed = mv.length() / DT;
        if !self.striking() {
            let blade = self.blade(sp1, sq1);
            for (id, p) in self.parts.iter() {
                if p.owner != Owner::F
                    && !p.z.is_some_and(|z| self.mobs.get(z).alive)
                    && p.p.distance_to(sp1) < p.rad + 1.0
                    && self.brushes(id, blade)
                {
                    self.crew[w].f.tuck = 0.3;
                    break;
                }
            }
            return;
        }
        if speed < 3.5 {
            return;
        }
        let load = self.crew[w].f.load;
        self.pound_mobs(a, b, 1.0 + 1.6 * load);
        if self.crew[w].f.met {
            return;
        }
        const R: f64 = 0.27;
        for i in 1..=3 {
            let c = a.add_scaled(mv, i as f64 / 3.0);
            for id in self.parts.ids() {
                if !self.parts.has(id) {
                    continue;
                }
                let p = &self.parts[id];
                if p.owner == Owner::F
                    || (p.z.is_some_and(|z| self.mobs.get(z).alive) && !p.gone)
                    || p.p.distance_to(c) > p.rad + R
                {
                    continue;
                }
                if let Some(at) = self.touch(id, c, R) {
                    return self.pound(id, at, speed);
                }
            }
        }
        let f = &self.crew[w].f;
        if f.over && b.y < 0.3 && f.mode == "swing" {
            self.crew[w].f.met = true;
            self.emit("land", ev!["p" => b.set_y(0.0), "hard" => true]);
            self.quake(b.set_y(0.0), 0.25 + load * 0.8);
            self.bounce();
        }
    }
    /// The middle of a part's cubes within R of c, if any (it is solid there).
    pub fn touch(&self, id: PartId, c: V3, r: f64) -> Option<V3> {
        let p = &self.parts[id];
        let g = &p.grid;
        let l = (c - p.p).apply_quaternion(p.q.invert()) / V;
        let k = (r / V).ceil() as i64;
        let xx = (l.x + g.ox).floor() as i64;
        let yy = (l.y + g.oy).floor() as i64;
        let ww = (l.z + g.oz).floor() as i64;
        let mut sum = V3::ZERO;
        let mut n = 0;
        for z in ww - k..=ww + k {
            for y in yy - k..=yy + k {
                for x in xx - k..=xx + k {
                    if g.seen(x, y, z) != 0 && (x - xx).pow(2) + (y - yy).pow(2) + (z - ww).pow(2) <= k * k {
                        sum += V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64));
                        n += 1;
                    }
                }
            }
        }
        (n > 0).then(|| p.world(sum / n as f64))
    }
    pub fn bounce(&mut self) {
        let w = self.who;
        let f = &mut self.crew[w].f;
        f.struck = true;
        f.flat = !f.over && f.mode == "swing";
        f.w *= -0.22;
        let s = wrap(f.phi - f.facing);
        if s != 0.0 && !s.is_nan() {
            f.rest = s.signum();
        }
        if f.mode != "leap" {
            f.mode = "recover";
            f.t = 0.0;
        }
        let srb = self.crew[w].s.rb;
        let b = &mut self.world.bodies[srb];
        let (lv, av) = (V3::from(b.linvel()), V3::from(b.angvel()));
        b.set_linvel(lv.scale(0.1).r(), true);
        b.set_angvel(av.scale(0.1).r(), true);
    }
    /// All of it goes in at once: a crater that swells back out, and a shove that does not care what was in the way.
    pub fn pound(&mut self, id: PartId, at: V3, _speed: f64) {
        let w = self.who;
        let force = self.cfg.force;
        let live = self.live_part(id);
        let (load, mode, aim_yaw, over, fdir) = {
            let f = &self.crew[w].f;
            (f.load, f.mode, f.aim_yaw, f.over, or1(f.dir))
        };
        let power = 1.0 + 1.6 * load;
        let slam = mode == "leap";
        let u = yaw_dir(aim_yaw);
        let dir = if slam || over {
            u
        } else {
            u.add_scaled(yaw_dir(aim_yaw + PI / 2.0), fdir * 0.6).normalize()
        };
        self.crew[w].f.met = true;
        let what = if live {
            match self.parts[id].limb {
                Some(l) => self.monster.limbs[l].name.to_string(),
                None => self.parts[id].role.clone(),
            }
        } else {
            "debris".to_string()
        };
        self.log.met.push(format!("{mode} {what}"));
        self.emit("pound", ev!["p" => at, "dir" => dir, "power" => power, "what" => &what]);
        self.emit("meet", ev!["what" => &what, "mode" => mode, "p" => at]);
        if !live {
            let mut s = Vec::with_capacity(9);
            for _ in 0..9 {
                let o = self.random_v3();
                s.push(at + o.scale(1.3));
            }
            if let Some(rb) = self.parts[id].rb {
                let j = dir.set_y(0.3).scale((self.parts[id].mass * 6.0).min(1400.0));
                self.world.bodies[rb].apply_impulse_at_point(j.r(), at.r(), true);
            }
            self.shatter(id, at, 0.75, &s, dir);
            return self.bounce();
        }
        let r = 0.34 + 0.2 * load;
        let mut cells = Vec::new();
        {
            let p = &self.parts[id];
            let g = &p.grid;
            g.each(|x, y, z, _, i| {
                let wp = p.world(V3::new(g.lx(x as f64), g.ly(y as f64), g.lz(z as f64)));
                if g.parted[i] == 0 && wp.distance_to(at) < r {
                    cells.push(i);
                }
            });
        }
        for i in cells {
            let until = self.time + 0.5 + self.random() * 0.5;
            self.parts[id].grid.part(i, until);
        }
        self.parts[id].version += 1;
        let pts = vec![at; (10.0 + 14.0 * load) as usize];
        self.emit("chips", ev!["pts" => pts, "dir" => -dir, "s" => 5.0]);
        if let Some(l) = self.parts[id].limb {
            let limb = &mut self.monster.limbs[l];
            limb.numb = limb.numb.max(0.35 + load * 0.5);
            if let Some(rb) = self.parts[id].rb {
                let j = dir.set_y(0.15).scale(self.parts[id].mass * 7.0 * power);
                self.world.bodies[rb].apply_impulse_at_point(j.r(), at.r(), true);
            }
            if let Some(act) = &mut self.monster.act
                && act.limb == l
                && act.phase != "cock"
            {
                act.phase = "end";
                act.t = 0.0;
            }
        }
        self.driven_home(
            (if slam { 3600.0 } else { 1650.0 }) * (1.0 + 2.7 * load) * force.sqrt(),
            dir,
            at,
        );
        self.hurt(
            (if slam { HARM::LEAP * 1.2 } else { HARM::MALLET }) * power,
            How {
                kind: "blunt",
                at,
                dir: dir.set_y(0.12),
                over: false,
                size: 1.9 + 0.5 * load,
            },
        );
        self.bounce();
    }
}

// ================================================================ stand-ins
/// STAND-IN until fighter.rs, mobs.rs and ship.rs land these (JS fighter.js `quake`; zombies.js `finishMobs`,
/// `shotMob`, `hurtMob`, `scorchMob`, `poundMobs`, `knockMob`; ship.js `ownerOf`, `hitMachine`, `beamMachine`,
/// `blastMachines`). It is a trait so that the real methods take over by themselves: Rust picks an inherent
/// `impl Sim` method before a trait method of the same name. Once all of them exist, delete this trait and its
/// impl (and the `use crate::arms::StandIn` in mines.rs). If a real one takes other arguments, the call sites here and
/// in mines.rs will not compile: change them to match.
///
/// `hurt_mob` takes the part that was hit apart from `How` (JS `how.part`), as How has no such field.
pub(crate) trait StandIn {
    fn quake(&mut self, at: V3, scale: f64);
    fn finish_mobs(&mut self, f: &How, plane: Option<&Plane>);
    fn shot_mob(&mut self, p: PartId, at: V3, dir: V3, amount: f64, r: f64);
    fn hurt_mob(&mut self, z: MobId, amount: f64, how: How, part: Option<PartId>);
    fn scorch_mob(&mut self, p: PartId, at: V3, r: f64);
    fn pound_mobs(&mut self, a: V3, b: V3, power: f64);
    fn knock_mob(&mut self, z: MobId, v: V3);
    fn owner_of(&self, bx: Option<&Box3>) -> Option<String>;
    fn hit_machine(&mut self, id: &str, amount: f64, at: V3, how: &str);
    fn beam_machine(&mut self, id: &str, amount: f64, at: V3);
    fn blast_machines(&mut self, at: V3);
}
impl StandIn for Sim {
    fn quake(&mut self, _at: V3, _scale: f64) {}
    fn finish_mobs(&mut self, _f: &How, _plane: Option<&Plane>) {}
    fn shot_mob(&mut self, _p: PartId, _at: V3, _dir: V3, _amount: f64, _r: f64) {}
    fn hurt_mob(&mut self, _z: MobId, _amount: f64, _how: How, _part: Option<PartId>) {}
    fn scorch_mob(&mut self, _p: PartId, _at: V3, _r: f64) {}
    fn pound_mobs(&mut self, _a: V3, _b: V3, _power: f64) {}
    fn knock_mob(&mut self, _z: MobId, _v: V3) {}
    /// A solid box hit by a ray: whose it is, if anyone's (ship.box_owner is already filled in by the ship).
    fn owner_of(&self, bx: Option<&Box3>) -> Option<String> {
        let bx = bx?;
        self.ship
            .box_owner
            .iter()
            .find(|(o, _)| *o == bx.of)
            .map(|(_, id)| id.clone())
    }
    fn hit_machine(&mut self, _id: &str, _amount: f64, _at: V3, _how: &str) {}
    fn beam_machine(&mut self, _id: &str, _amount: f64, _at: V3) {}
    fn blast_machines(&mut self, _at: V3) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Q4;
    use crate::sim::Cfg;

    fn sim(arm: &str) -> Sim {
        let mut s = Sim::new(Cfg {
            arm: Some(arm.into()),
            foe: "none".into(),
            ..Cfg::default()
        });
        for _ in 0..30 {
            s.step();
        }
        s
    }
    fn sane(s: &Sim) {
        for (_, p) in s.parts.iter() {
            assert!(
                p.p.x.is_finite() && p.p.y.is_finite() && p.p.z.is_finite(),
                "{} not finite",
                p.role
            );
        }
    }

    #[test]
    fn a_bolt_scorches_and_hurts_the_giant() {
        let mut s = sim("gun");
        let target = s.parts[s.monster.body].mid();
        s.f_mut().point = Some(target);
        s.shoot();
        let p = s.arms.bolts[0].p;
        s.arms.bolts[0].v = (target - p).normalize().scale(BOLT);
        let full = s.monster.hp;
        for _ in 0..60 {
            s.step();
        }
        assert!(s.arms.bolts.is_empty());
        assert!(s.events.iter().any(|e| e.kind == "scorch"));
        assert!(s.monster.hp < full);
        sane(&s);
    }

    #[test]
    fn every_killing_blow_ends_the_giant() {
        for kind in ["cut", "blunt", "pierce"] {
            let mut s = sim("sword");
            let at = s.parts[s.monster.body].mid();
            let dir = (at - s.f().pos.set_y(1.2)).normalize();
            s.monster.hp = 0.5;
            s.hurt(
                1.0,
                How {
                    kind,
                    at,
                    dir,
                    over: false,
                    size: 0.0,
                },
            );
            assert!(s.arms.finish.is_some());
            s.step();
            assert!(!s.monster.alive, "{kind}");
            assert_eq!(s.log.finish.as_deref(), Some(kind));
            if kind != "blunt" {
                assert!(s.log.cut > 0, "{kind} took no cubes"); // a blunt end breaks pieces off: chips, not cuts
            }
            assert!(s.events.iter().any(|e| e.kind == "finish"));
            for _ in 0..300 {
                s.step();
            }
            assert!(s.arms.hang.is_none() && s.arms.solid_at == 0.0);
            sane(&s);
            if kind == "blunt" {
                assert!(
                    s.parts.iter().any(|(_, p)| p.role == "shard"),
                    "blunt broke nothing off"
                );
            }
        }
    }

    #[test]
    fn the_beam_drills_and_hurts() {
        let mut s = sim("gun");
        let target = s.parts[s.monster.body].mid();
        let w = s.who;
        s.crew[w].f.mode = "beam";
        s.crew[w].f.load = 1.0;
        let full = s.monster.hp;
        let mut hits = 0;
        for _ in 0..16 {
            let sw = s.s_mut();
            sw.q = Q4::from_unit_vectors(Z, (target - sw.p).normalize());
            s.step_beam();
            hits += s.arms.beams.get(&w).expect("a beam line").hit as u32;
        }
        // the channel it bores in the living giant stays open until the body heals (in Sim::step), so later shots
        // may pass through it
        assert!(hits > 0);
        assert_eq!(s.f().beam.as_ref().map(|b| b.n), Some(16));
        assert!(s.monster.hp < full);
        assert!(s.events.iter().any(|e| e.kind == "burn"));
        s.crew[w].f.mode = "guard";
        s.step_beam();
        assert!(s.f().beam.is_none() && s.arms.beams.is_empty());
    }

    #[test]
    fn the_mallet_pounds_the_living_and_breaks_the_dead() {
        let mut s = sim("mallet");
        let body = s.monster.body;
        let at = s.parts[body].mid();
        let full = s.monster.hp;
        s.pound(body, at, 10.0);
        assert!(s.monster.hp < full);
        assert!(!s.parts[body].grid.wounds.is_empty(), "a crater that swells back out");
        assert_eq!(s.f().mode, "recover");
        s.kill_monster();
        s.crew[s.who].f.met = false;
        let n = s.parts[body].grid.count;
        s.pound(body, at, 10.0);
        assert!(s.parts[body].grid.count < n, "dead matter breaks");
        for _ in 0..120 {
            s.step();
        }
        sane(&s);
    }

    #[test]
    fn cast_finds_the_first_cube() {
        let s = sim("sword");
        let target = s.parts[s.monster.body].mid();
        let from = target + V3::new(0.0, 0.0, 6.0);
        let h = s.cast(from, V3::new(0.0, 0.0, -1.0), 12.0).expect("hit");
        assert_eq!(h.part, s.monster.body);
        assert!(h.t > 5.0 && h.t < 6.0, "{}", h.t);
        assert!(s.cast(from, V3::new(0.0, 0.0, 1.0), 12.0).is_none());
    }
}
