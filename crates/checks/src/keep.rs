//! The weapon stays in the hand: knock the fighter off their feet with each arm and follow the weapon while they lie
//! there and get back up. Fails if it leaves the hand by more than a hand's width while down, if it is not back in
//! the grip soon after they stand, or if anything is disarmed.
use sim::{Cfg, Sim};
use sim::math::V3;

pub fn run() -> Result<(), String> {
    let mut bad = Vec::new();
    for arm in ["sword", "mallet", "gun", "mines"] {
        let mut s = Sim::new(Cfg { map: "arena".into(), mobs: 0, ..Cfg::default() });
        s.bind(0);
        s.equip(arm);
        for _ in 0..120 {
            s.step();
        }
        s.fall();
        let farm = s.f().parts.0.iter().find(|(k, _)| k == "farmR").map(|&(_, id)| id).expect("farmR");
        let gap = |s: &Sim| {
            let rb = s.crew[0].s.rb;
            let p = V3::from(s.world.bodies[rb].translation());
            p.distance_to(s.parts[farm].p)
        };
        let start = gap(&s);
        let (mut worst, mut down, mut back, mut disarms) = (0.0f64, 0.0, None, 0);
        for k in 0..120 * 8 {
            s.step();
            disarms += s.events.iter().filter(|e| e.kind == "disarm").count();
            s.events.clear();
            let f = s.f();
            if !f.up {
                down += 1.0 / 120.0;
                worst = worst.max((gap(&s) - start).abs());
            } else if back.is_none() && f.grip >= 1.0 {
                back = Some(k as f64 / 120.0);
            }
        }
        let up = s.f().up;
        println!(
            "  {arm:<7} down {down:.2} s | weapon moved off the hand by at most {worst:.3} m | back in the grip at {} | up {up} | disarms {disarms}",
            back.map_or("never".into(), |t| format!("{t:.2} s"))
        );
        if worst > 0.1 {
            bad.push(format!("{arm}: weapon left the hand by {worst:.2} m while down"));
        }
        if back.is_none() {
            bad.push(format!("{arm}: weapon never back in the grip"));
        }
        if disarms > 0 {
            bad.push(format!("{arm}: disarmed"));
        }
    }
    if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
}
