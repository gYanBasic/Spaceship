//! The magnetic pinch (design doc: "The magnetic pinch"; art: concepts/out/weapons/02-pinch.png). It replaces the
//! mallet: the same two-handed hammer, its swings, leap slam and crushing blow (arms.rs `mallet_pass`, `pound`;
//! mobs.rs `pound_mobs`), with a flat coil face in the head and a capacitor bank on the haft. The arm is still named
//! "mallet" in the sim, as the charges are still "mines".
//!
//! - The bank charges in PINCH::RECHARGE seconds. A hit with it full fires the coil: a current pulse crushes the metal
//!   under the face inward, and the joint or sensor beneath jams. A robot seizes where it stands for PINCH::JAM
//!   seconds, longer with each pinch on the same part, up to PINCH::JAM_MOST; a giant's limb goes numb (weak, its
//!   attack broken off). It disables; it never cuts.
//! - The PINCH::BREAK-th pinch on one part of a robot crushes it for good: that robot walks slower from then on. One
//!   more charged hit on it crushes the coupling's lock, and the part (with what hangs below it) drops off whole.
//! - A hit with the bank not full is the mallet's blunt blow with its knockback, nothing more.
use std::collections::BTreeMap;

use crate::core::{DT, MobId, PartId};
use crate::math::V3;
use crate::sim::Sim;

#[allow(non_snake_case)]
pub mod PINCH {
    /// seconds for the bank to charge from empty
    pub const RECHARGE: f64 = 1.5;
    /// a robot's jam from a first pinch on a part (s), what each more one on it adds, and the most
    pub const JAM: f64 = 4.0;
    pub const JAM_MORE: f64 = 2.0;
    pub const JAM_MOST: f64 = 8.0;
    /// the same for a giant's limb, which pulls free sooner
    pub const GIANT_JAM: f64 = 3.0;
    pub const GIANT_MORE: f64 = 1.5;
    pub const GIANT_MOST: f64 = 7.0;
    /// pinches on one part of a robot that crush it for good; the one after drops it whole
    pub const BREAK: u32 = 3;
    /// what a robot crushed for good keeps of its pace
    pub const CRUSHED_PACE: f64 = 0.6;
    /// harm a pinch adds to the blow (out of a robot's life and the giant's 200)
    pub const HARM: f64 = 2.0;
}

/// Every crew member's bank, and how many times each part has been pinched.
#[derive(Clone, Debug, Default)]
pub struct Pinch {
    /// 0 (spent) to 1 (charged), by crew index
    pub bank: Vec<f64>,
    pub pinched: BTreeMap<PartId, u32>,
}

impl Pinch {
    fn fit(&mut self, n: usize) {
        if self.bank.len() < n {
            self.bank.resize(n, 1.0);
        }
    }
    /// Crew member c's bank, 0 to 1.
    pub fn bank(&self, c: usize) -> f64 {
        self.bank.get(c).copied().unwrap_or(1.0)
    }
}

impl Sim {
    /// Every bank charges; one that is not on a pinch is kept full, so it is ready when taken up.
    pub fn step_pinch(&mut self) {
        let n = self.crew.len();
        self.pinch.fit(n);
        for c in 0..n {
            let b = &mut self.pinch.bank[c];
            *b = if self.crew[c].f.arm == "mallet" { (*b + DT / PINCH::RECHARGE).min(1.0) } else { 1.0 };
        }
    }

    /// The bound fighter's coil fires on this hit if its bank is full; the bank is spent. Called once a blow has
    /// found metal.
    fn pinch_fires(&mut self) -> bool {
        let w = self.who;
        self.pinch.fit(w + 1);
        if self.crew[w].f.arm != "mallet" || self.pinch.bank[w] < 1.0 {
            return false;
        }
        self.pinch.bank[w] = 0.0;
        true
    }

    /// A blow from the bound fighter's pinch has landed on a robot's part (or on the robot, part unknown). With the
    /// bank full the coil fires and the robot jams (true: no knockback, it seizes where it stands).
    pub fn pinch_mob(&mut self, zid: MobId, part: Option<PartId>, at: V3, dir: V3) -> bool {
        if !self.mobs.get(zid).alive || !self.pinch_fires() {
            return false;
        }
        let role = part.map(|p| self.parts[p].role.clone()).unwrap_or_else(|| "torso".into());
        let n = match part {
            Some(p) => {
                let n = self.pinch.pinched.entry(p).or_insert(0);
                *n += 1;
                *n
            }
            None => 1,
        };
        self.emit("pinch", ev!["p" => at, "n" => -dir, "what" => "robot", "part" => &role, "k" => n as f64]);
        self.hurt_mob(zid, PINCH::HARM, crate::mobs::MobHow::new("blunt", at, dir, 0.4));
        if !self.mobs.get(zid).alive {
            return true;
        }
        // past crushed for good: the coupling's lock gives, and the part drops off whole
        if n > PINCH::BREAK && crate::mobs::chain(&role).is_some() {
            if let Some(p) = part {
                self.pinch.pinched.remove(&p);
            }
            self.emit("unlocked", ev!["p" => at, "what" => &role]);
            // it comes off whole: not the blade's cut, its glowing end and its words
            let k = self.events.len();
            self.sever_mob(zid, &role, dir);
            let mut i = 0;
            self.events.retain(|e| {
                i += 1;
                i <= k || !matches!(e.kind, "zsever" | "melt")
            });
            return true;
        }
        if n == PINCH::BREAK {
            self.mobs.get_mut(zid).pace *= PINCH::CRUSHED_PACE;
            self.emit("crushed", ev!["p" => at, "what" => &role]);
        }
        let z = self.mobs.get(zid);
        if z.rag || z.crawl {
            return true;
        }
        let jam = (PINCH::JAM + PINCH::JAM_MORE * (n as f64 - 1.0)).min(PINCH::JAM_MOST);
        let z = self.mobs.get_mut(zid);
        z.jam = if z.mode == "pinched" { (z.jam - z.t).max(0.0).max(jam) } else { jam };
        z.grab = 0.0;
        z.jerk = 1.0;
        self.mob_set(zid, "pinched");
        true
    }

    /// A blow from the bound fighter's pinch has landed on the giant's part. With the bank full the coil fires and
    /// the limb goes numb.
    pub fn pinch_giant(&mut self, part: PartId, at: V3, dir: V3) -> bool {
        let Some(l) = self.parts[part].limb else { return false };
        if !self.pinch_fires() {
            return false;
        }
        let n = {
            let n = self.pinch.pinched.entry(part).or_insert(0);
            *n += 1;
            *n
        };
        let what = self.monster.limbs[l].name.to_string();
        self.emit("pinch", ev!["p" => at, "n" => -dir, "what" => "giant", "part" => &what, "k" => n as f64]);
        let jam = (PINCH::GIANT_JAM + PINCH::GIANT_MORE * (n as f64 - 1.0)).min(PINCH::GIANT_MOST);
        let limb = &mut self.monster.limbs[l];
        limb.numb = limb.numb.max(jam);
        if let Some(act) = &mut self.monster.act
            && act.limb == l
        {
            act.phase = "end";
            act.t = 0.0;
        }
        self.hurt(
            PINCH::HARM,
            crate::arms::How { kind: "blunt", at, dir, over: false, size: 0.6 },
        );
        true
    }
}
