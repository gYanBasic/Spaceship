//! One player's wishes for this moment, turned into orders for their fighter (src/drive.js). The page uses this when it
//! plays alone, and the host uses it for every player in a shared game, so both make exactly the same decisions.
use crate::core::PartId;
use crate::math::V3;
use crate::sim::Sim;

/// Held at the hip: no block, no leap.
pub fn hip(arm: &str) -> bool {
    matches!(arm, "gun" | "mines" | "whip")
}
/// What Q does with each weapon; None does nothing.
pub fn q_skill(arm: &str) -> Option<&'static str> {
    match arm {
        "sword" => Some("thrust"),
        "mallet" => Some("slam"),
        "whip" => Some("grab"),
        _ => None,
    }
}

/// What is held down this moment.
#[derive(Clone, Debug, Default)]
pub struct Held {
    /// where to walk
    pub wish: V3,
    /// where the mouse meets the floor
    pub aim: V3,
    /// the part the next blow goes for
    pub on: Option<PartId>,
    /// the exact point under the mouse on what it hovers
    pub at: Option<V3>,
    /// the part to keep in mind
    pub mark: Option<PartId>,
    pub hover: bool,
    pub rmb: bool,
    pub lmb: bool,
    /// E (or both buttons with the sword)
    pub held: bool,
    /// Q (the whip keeps hold of what it grabbed while it is down)
    pub q: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Driver {
    /// a bash or loaded blow asked for, waiting for the fighter to be ready
    pub want_bash: bool,
    pub rmb: bool,
}

impl Driver {
    pub fn new() -> Driver {
        Driver::default()
    }
    /// A key or button pressed once: attack | q | bash | dodge, and whether the right button is down (None: as last
    /// seen). The fighter must already be bound (Sim::bind).
    pub fn press(&mut self, sim: &mut Sim, k: &str, rmb: Option<bool>) {
        let rmb = rmb.unwrap_or(self.rmb);
        let arm = sim.f().arm;
        if k == "bash" {
            self.want_bash = arm != "mines" && arm != "whip";
        }
        if k == "attack" {
            self.want_bash = rmb && arm == "sword";
        }
        let skill = if k == "q" { q_skill(arm) } else { Some(k) };
        if let Some(skill) = skill {
            sim.use_skill(skill);
        }
    }
    /// What is held down this moment.
    pub fn steer(&mut self, sim: &mut Sim, o: &Held) {
        let arm = sim.f().arm;
        let mut aim = o.aim;
        self.rmb = o.rmb;
        if let Some(on) = o.on {
            aim = if arm == "gun" || arm == "whip" {
                o.at.unwrap_or(aim)
            } else {
                sim.spot_on(on)
            };
        }
        let point = if hip(arm) && o.hover { o.at } else { None };
        sim.steer(o.wish, aim, o.rmb, o.held, o.mark, point);
        if arm == "whip" {
            sim.whip_hold(o.q);
        }
        let (queued, mode) = (sim.f().queued.is_some(), sim.f().mode);
        if o.held && self.want_bash && !queued {
            if mode == "guard" {
                sim.use_skill("bash");
            }
            if mode == "brace" || mode == "charge" {
                self.want_bash = false;
            }
        } else if !o.held {
            self.want_bash = false;
        }
        let (queued, mode) = (sim.f().queued.is_some(), sim.f().mode);
        // held down, the gun fires again and again; the whip lashes once a click
        if o.lmb && !o.rmb && !queued && arm != "whip" && (mode == "recover" || (hip(arm) && mode == "guard")) {
            sim.use_skill("attack");
        }
    }
}
