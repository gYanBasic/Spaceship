//! What the fighter carries, how each weapon does its harm, and what a killing blow does to a body (src/arms.js).
//!
//! PHASE-2 STUB, owned by the fighter agent. Ported already: the tables (ARMS, HARM), the state (Arms, Bolt, How,
//! Finish), `equip`, `hurt` and `settled`. Stubs: `finish_now` (only kills the giant), `mallet_pass`, `step_bolts`,
//! `step_beam` (no-ops), and everything else in arms.js (the three killing blows, cast, shoot, pound...).
use rapier3d::prelude::*;

use crate::core::{GROUP, groups};
use crate::math::{V3, yaw_of};
use crate::sim::Sim;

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
    /// The killing blow. STUB: the giant only drops; the cut, the broken body and the hole come with the port.
    pub fn finish_now(&mut self) {
        let Some(f) = self.arms.finish.take() else { return };
        if !self.monster.alive {
            return;
        }
        self.monster.hp = 0.0;
        self.kill_monster();
        self.log.finish = Some(f.how.kind.to_string());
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
            if p.owner != crate::core::Owner::F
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
    /// The mallet's head against everything it meets. STUB: no-op.
    pub fn mallet_pass(&mut self) {}
    /// Bolts in flight. STUB: they vanish.
    pub fn step_bolts(&mut self) {
        self.arms.bolts.clear();
    }
    /// The bound fighter's loaded beam. STUB: no-op.
    pub fn step_beam(&mut self) {}
}
