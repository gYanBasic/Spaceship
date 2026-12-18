//! Which stroke does the fighter pick, and does it hit what was pointed at? (tools/checks/stroke.mjs). Prints only.
//! A target the giant does not have (the giant's limbs are still a stub) is skipped, as the JS skipped a missing part.
use sim::Sim;
use sim::core::{Owner, PartId};
use sim::math::{V3, yaw_dir, yaw_of};

use crate::fkit::{put_root, root_y, sim};

type Pick = fn(&Sim) -> Option<PartId>;

fn seg(s: &Sim, l: Option<usize>, i: isize) -> Option<PartId> {
    let segs = &s.monster.limbs.get(l?)?.segs;
    let i = if i < 0 { segs.len() as isize + i } else { i };
    segs.get(usize::try_from(i).ok()?).copied()
}

fn run_one(name: &str, target: Pick, down: bool, stroke: &str) {
    let (mut over, mut hit, mut seen, mut fell, mut some) = (0, 0, 0, 0, 0);
    let n = 12;
    let mut hs = Vec::new();
    for i in 0..n {
        let mut s = sim(|c| {
            c.foe = "none".into();
            c.stroke = stroke.into();
        });
        for _ in 0..i * 9 + 20 {
            s.step();
        }
        if down {
            s.monster.daze = 9.0;
            for _ in 0..130 {
                s.step();
            }
            s.monster.down = 5.0;
        }
        s.events.clear();
        let Some(p) = target(&s) else { continue };
        seen += 1;
        let c = s.parts[p].mid();
        hs.push(c.y);
        let mut out = (c - s.monster.pos).set_y(0.0);
        if out.length() < 0.5 {
            out = yaw_dir(s.monster.yaw);
        }
        let sd = V3::new(out.z, 0.0, -out.x)
            .normalize()
            .scale(if i % 2 == 1 { 1.0 } else { -1.0 });
        let limb = s.parts[p].limb.is_some();
        let at = if limb && c.y < 3.4 {
            c.add_scaled((sd + out.normalize().scale(0.4)).normalize(), 1.9)
        } else if down {
            c.add_scaled(sd, 3.0)
        } else {
            s.monster.pos.add_scaled(out.normalize(), 2.7)
        };
        let y = root_y(&s);
        put_root(&mut s, at.x, y, at.z);
        let aim = if limb && c.y < 3.4 {
            c.set_y(0.0)
        } else {
            s.monster.pos.set_y(0.0)
        };
        let yaw = yaw_of((aim - at).set_y(0.0));
        s.f_mut().facing = yaw;
        s.f_mut().aim_yaw = yaw;
        let srb = s.s().rb;
        s.world.bodies[srb].set_translation(V3::new(at.x, 1.6, at.z).r(), true);
        for _ in 0..40 {
            let look = s.spot_on(p);
            s.steer(V3::ZERO, look, false, false, Some(p), None);
            s.step();
        }
        s.events.clear();
        s.use_skill("attack");
        let (mut touched, mut any) = (false, false);
        let mut o: Option<bool> = None;
        for _ in 0..90 {
            let look = s.spot_on(p);
            s.steer(V3::ZERO, look, false, false, Some(p), None);
            s.step();
            s.events.clear();
            if o.is_none() && s.f().mode == "swing" {
                o = Some(s.f().over);
            }
            if s.parts[p].grid.parted.iter().any(|&x| x != 0) {
                touched = true;
            }
            if s.f().mode == "swing"
                && s.parts
                    .iter()
                    .any(|(_, q)| q.owner == Owner::M && q.grid.parted.iter().any(|&x| x != 0))
            {
                any = true;
            }
        }
        if !s.f().up {
            fell += 1;
        }
        if o == Some(true) {
            over += 1;
        }
        if touched {
            hit += 1;
        }
        if any {
            some += 1;
        }
    }
    println!(
        "{:<28} {:<7} height {:.1} downward {over}/{seen} hit it {hit}/{seen} hit any part {some} fell {fell}",
        name,
        stroke,
        hs.iter().sum::<f64>() / hs.len() as f64,
    );
}

pub fn run() -> Result<(), String> {
    let leg: Pick = |s| seg(s, s.monster.leg.map(|p| p.get(1)), 1);
    let tail_tip: Pick = |s| seg(s, s.monster.tail, -1);
    let tail_mid: Pick = |s| seg(s, s.monster.tail, 2);
    let forearm: Pick = |s| seg(s, s.monster.arm.map(|p| p.get(1)), 1);
    let body: Pick = |s| Some(s.monster.body);
    for st in ["auto", "across"] {
        run_one("standing, body", body, false, st);
        run_one("standing, shin", leg, false, st);
        run_one("standing, tail tip", tail_tip, false, st);
        run_one("fallen, tail middle", tail_mid, true, st);
        run_one("fallen, tail tip", tail_tip, true, st);
        run_one("fallen, forearm", forearm, true, st);
        run_one("fallen, body", body, true, st);
    }
    Ok(())
}
