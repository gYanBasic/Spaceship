//! The shape of one swing, as the real blade moves: speed every 2 frames (tools/checks/arc.mjs). Prints only.
use sim::math::{V3, Z, wrap, yaw_of};

use crate::fkit::{round, sim, steer};

pub fn run() -> Result<(), String> {
    for (name, far) in [("in the air", true), ("into the monster", false)] {
        let mut s = sim(|c| c.foe = "none".into());
        for _ in 0..400 {
            let d = (s.monster.pos - s.f().pos).set_y(0.0);
            let aim = s.monster.pos.set_y(0.0);
            steer(
                &mut s,
                if far || d.length() < 2.7 {
                    V3::ZERO
                } else {
                    d.normalize()
                },
                aim,
            );
            s.step();
            s.events.clear();
        }
        s.use_skill("attack");
        let mut prev: Option<f64> = None;
        let mut row = Vec::new();
        let mut modes = Vec::new();
        for k in 0..110 {
            let aim = s.monster.pos.set_y(0.0);
            steer(&mut s, V3::ZERO, aim);
            s.step();
            s.events.clear();
            let y = yaw_of(Z.apply_quaternion(s.s().q));
            if k % 4 == 3 {
                row.push(prev.map_or(0.0, |p| round(wrap(y - p) * 30.0)));
                modes.push(s.f().mode[..1].to_string());
            }
            if k % 4 == 3 || k == 0 {
                prev = Some(y);
            }
        }
        println!("{:<17} one column = 1/30 s, rad/s", name);
        println!("{}", row.iter().map(|x| format!("{x:>4}")).collect::<String>());
        println!("{}", modes.iter().map(|x| format!("{x:>4}")).collect::<String>());
    }
    Ok(())
}
