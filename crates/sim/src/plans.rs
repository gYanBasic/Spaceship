//! Posing the parts the upright bot's pose does not know (crate::body grows them, crate::fighter poses the upright's
//! thirteen and calls this after): a spider bot's six legs, a tracked bot's treads.
//!
//! The spider's feet keep their own places on the ground and step in two alternating sets of three, a set lifting
//! only while the other stands. Whatever is in a leg (a spider's leg, a robot's arm) is posed at its own length. The
//! treads ride flat on the ground under the hips.
use std::f64::consts::PI;

use crate::body::Foot;
use crate::core::DT;
use crate::math::{Q4, UP, V3, frame, knee, yaw_dir, yaw_q};
use crate::sim::Sim;
use crate::voxels::FighterGrids;

/// Every number of the posing, in one place (metres at medium size).
pub mod tune {
    /// each pair of spider legs, front to back: how far round from straight ahead it points (rad)
    pub const SPIDER_ANG: [f64; 3] = [0.65, 1.6, 2.45];
    /// the sockets: out from the hub's middle, and down from its coupling
    pub const SPIDER_OUT: f64 = 0.24;
    pub const SPIDER_DOWN: f64 = 0.12;
    /// a foot stands this share of the leg's length further out than its socket
    pub const SPIDER_SPAN: f64 = 0.55;
    /// a foot steps once this far from where it would stand; a step takes this long, lifts this high, and lands
    /// this many seconds of travel ahead
    pub const SPIDER_STEP: f64 = 0.28;
    pub const SPIDER_STEP_T: f64 = 0.16;
    pub const SPIDER_LIFT: f64 = 0.22;
    pub const SPIDER_LEAD: f64 = 0.22;
    /// the treads: out from the middle line
    pub const TREAD_OUT: f64 = 0.3;
}

/// Which of the two sets of three a spider leg steps with: front and back of one side with the middle of the other.
fn set_of(sfx: &str) -> usize {
    let j = sfx[1..].parse::<usize>().unwrap_or(1) - 1;
    (j + if sfx.starts_with('L') { 0 } else { 1 }) % 2
}

impl Sim {
    /// Poses fighter w's parts beyond the biped's (nothing for a biped). Call after the biped pose has placed the
    /// torso and the hips.
    pub fn pose_extras(&mut self, w: usize) {
        let Some(b) = self.body.get(w) else { return };
        if b.nodes.iter().all(|n| FighterGrids::ROLES.contains(&n.slot)) {
            return;
        }
        let f = &self.crew[w].f;
        let Some(pid) = f.parts.get("pelvis") else {
            return;
        };
        let pp = self.parts[pid].p;
        let vel = V3::from(self.world.bodies[f.root].linvel()).set_y(0.0);
        let (pos, ground, facing) = (f.pos, f.air, f.facing);
        let mut b = self.body.of[w].take().expect("a body");
        let bk = b.size();
        let hips = b.slot("pelvis");
        let hk = hips.map_or(bk, |i| b.len(i));
        let mut set: Vec<(&'static str, V3, Q4)> = Vec::new();
        let mut steps: Vec<V3> = Vec::new();
        // the spider's sets: which one has a foot in the air
        let lifting = |b: &crate::body::Body, set: usize| b.feet.iter().any(|(s, ft)| ft.t < 1.0 && set_of(&s[4..]) == set);
        for i in 0..b.nodes.len() {
            let n = b.nodes[i].clone();
            let s = n.side;
            let next = b.children(i).next();
            match n.kind {
                "sleg" => {
                    let j = n.sfx[1..].parse::<usize>().unwrap_or(1) - 1;
                    let dir = yaw_dir(facing + s * tune::SPIDER_ANG[j]);
                    let l1 = 0.76 * b.len(i);
                    let l2 = 1.02 * next.map_or(bk, |c| b.len(c));
                    let root = pp + dir.scale(tune::SPIDER_OUT * hk) - V3::new(0.0, tune::SPIDER_DOWN * hk, 0.0);
                    let home = V3::new(pos.x, ground, pos.z) + dir.scale(tune::SPIDER_OUT * hk + tune::SPIDER_SPAN * (l1 + l2));
                    let want = home + vel.scale(tune::SPIDER_LEAD);
                    let mine = set_of(n.sfx);
                    let other_up = lifting(&b, 1 - mine);
                    let fi = match b.feet.iter().position(|(sl, _)| *sl == n.slot) {
                        Some(fi) => fi,
                        None => {
                            b.feet.push((n.slot, Foot { p: home, from: home, to: home, t: 1.0 }));
                            b.feet.len() - 1
                        }
                    };
                    let ft = &mut b.feet[fi].1;
                    if ft.p.distance_to(home) > 3.0 * (l1 + l2) {
                        *ft = Foot { p: home, from: home, to: home, t: 1.0 }; // moved too far at once: stand anew
                    }
                    if ft.t >= 1.0 && !other_up && ft.p.distance_to(want) > tune::SPIDER_STEP * hk {
                        ft.from = ft.p;
                        ft.t = 0.0;
                    }
                    if ft.t < 1.0 {
                        ft.to = want;
                        ft.t = (ft.t + DT / tune::SPIDER_STEP_T).min(1.0);
                        let e = ft.t * ft.t * (3.0 - 2.0 * ft.t);
                        ft.p = ft.from.lerp(ft.to, e) + UP.scale((ft.t * PI).sin() * tune::SPIDER_LIFT * hk);
                        if ft.t >= 1.0 {
                            ft.p = ft.to;
                            steps.push(ft.p);
                        }
                    }
                    let foot = ft.p;
                    let (kmid, kend) = knee(root, foot, l1, l2, UP.add_scaled(dir, 0.4), None);
                    set.push((n.slot, root, frame((root - kmid).normalize(), dir)));
                    if let Some(c) = next {
                        set.push((b.nodes[c].slot, kmid, frame((kmid - kend).normalize(), dir)));
                    }
                }
                "tread" => {
                    let side = yaw_dir(facing + PI / 2.0).scale(s * tune::TREAD_OUT * hk);
                    set.push((n.slot, V3::new(pos.x, ground, pos.z) + side, yaw_q(facing)));
                }
                _ => {}
            }
        }
        self.body.of[w] = Some(b);
        for (slot, p, q) in set {
            if let Some(id) = self.crew[w].f.parts.get(slot) {
                self.parts[id].place(p, q);
            }
        }
        let pace = vel.length() * 0.5;
        for p in steps {
            self.emit("step", ev!["p" => p, "v" => pace]);
        }
    }
}
