//! Climbing in the test place: ledges in and out of reach, the ladder both ways, knocks, no attacks, the same twice.
use super::place::{HOUSING, LEDGES, NOCLIMB, TOWER};
use crate::fighter::STAND;
use crate::math::V3;
use crate::sim::{Cfg, Sim};

fn place() -> Sim {
    let mut s = Sim::new(Cfg {
        map: "climb".into(),
        mobs: 0,
        foe: "none".into(),
        ..Cfg::default()
    });
    for _ in 0..30 {
        s.step();
    }
    s
}

/// Stands the fighter at (x, y, z), still, facing north.
fn put(s: &mut Sim, x: f64, y: f64, z: f64) {
    let root = s.f().root;
    let b = &mut s.world.bodies[root];
    b.set_translation(V3::new(x, y + STAND, z).r(), true);
    b.set_linvel(V3::ZERO.r(), true);
    let f = s.f_mut();
    f.pos = V3::new(x, 0.0, z);
    f.facing = std::f64::consts::PI;
    f.gy = y;
    f.gait.floor = y;
    f.gait.place(f.pos, f.facing, 0.27, 0.0);
    for _ in 0..30 {
        walk(s, V3::ZERO);
    }
}

fn walk(s: &mut Sim, wish: V3) {
    let p = s.f().pos;
    s.steer(wish, p.add_scaled(wish, 4.0).set_y(0.0), false, false, None, None);
    s.step();
}

fn feet(s: &Sim) -> f64 {
    V3::from(s.world.bodies[s.f().root].translation()).y - STAND
}

const NORTH: V3 = V3::new(0.0, 0.0, -1.0);

/// Walks at a ledge, presses jump against it, keeps walking: where the feet end up, and whether a mantle began in
/// the air.
fn try_ledge(s: &mut Sim, x: f64) -> (f64, Option<bool>) {
    put(s, x, 0.0, 1.2);
    for _ in 0..90 {
        walk(s, NORTH);
    }
    s.use_skill("jump");
    let mut air = None;
    for _ in 0..300 {
        // walking on once up would only walk off the back
        let up = air.is_some() && s.f().climb.now.is_none();
        walk(s, if up { V3::ZERO } else { NORTH });
        if let Some(c) = s.f().climb.now {
            air = air.or(Some(c.air));
        }
    }
    (feet(s), air)
}

#[test]
fn ledges_in_reach_are_climbed_and_the_rest_are_not() {
    let mut s = place();
    for (x, h) in LEDGES {
        let (y, air) = try_ledge(&mut s, x);
        match h {
            1.0 | 1.6 | 2.2 => {
                assert!((y - h).abs() < 0.1, "ledge {h}: feet at {y:.2}");
                assert_eq!(air, Some(false), "ledge {h} is reached standing");
            }
            2.8 => {
                assert!((y - h).abs() < 0.1, "ledge {h}: feet at {y:.2}");
                assert_eq!(air, Some(true), "ledge 2.8 only with the jump");
            }
            _ => assert!(
                y < 0.1 && air.is_none(),
                "ledge {h} is out of reach, yet feet at {y:.2}"
            ),
        }
        assert!(s.f().up, "fell over at ledge {h}");
    }
    let (y, air) = try_ledge(&mut s, NOCLIMB.0);
    assert!(y < 0.1 && air.is_none(), "climbed the noclimb block: feet at {y:.2}");
    let (y, _) = try_ledge(&mut s, HOUSING.0);
    assert!(
        (y - HOUSING.1).abs() < 0.1,
        "not on the machine housing: feet at {y:.2}"
    );
}

#[test]
fn standing_reach_is_2_2_m() {
    let mut s = place();
    for (x, h) in LEDGES {
        put(&mut s, x, 0.0, 0.5);
        let root = V3::from(s.world.bodies[s.f().root].translation());
        assert_eq!(s.ledge(root, NORTH).is_some(), h <= 2.2, "ledge {h} from standing");
    }
}

#[test]
fn up_the_ladder_and_down_again() {
    let mut s = place();
    let (x, h) = TOWER;
    put(&mut s, x, 0.0, 1.5);
    let mut held = false;
    for _ in 0..600 {
        let up = held && s.f().climb.now.is_none();
        walk(&mut s, if up { V3::ZERO } else { NORTH });
        held |= s.f().climb.now.is_some_and(|c| c.how == super::How::Ladder);
    }
    assert!(held, "never took hold of the ladder");
    assert!(
        s.f().climb.now.is_none() && (feet(&s) - h).abs() < 0.1,
        "not on the top: feet {:.2}",
        feet(&s)
    );
    // back out over the ladder's head, and down
    let south = NORTH.negate();
    let mut mounted = false;
    for _ in 0..720 {
        walk(&mut s, south);
        mounted |= s.f().climb.now.is_some();
    }
    assert!(mounted, "never swung onto the ladder from the top");
    assert!(
        s.f().climb.now.is_none() && feet(&s).abs() < 0.1,
        "not down: feet {:.2}",
        feet(&s)
    );
    assert!(s.f().up);
}

#[test]
fn a_hit_knocks_a_climber_off_and_nothing_attacks_on_a_ladder() {
    let mut s = place();
    put(&mut s, TOWER.0, 0.0, 1.5);
    for _ in 0..200 {
        walk(&mut s, NORTH);
    }
    assert!(s.f().climb.now.is_some(), "not on the ladder");
    s.use_skill("attack");
    for _ in 0..30 {
        walk(&mut s, V3::ZERO);
        assert_eq!(s.f().mode, "climb", "an attack on the ladder");
    }
    s.shocked(V3::new(2.0, 0.0, 1.0), 1.0);
    walk(&mut s, V3::ZERO);
    assert!(s.f().climb.now.is_none(), "still on the ladder after a hit");
    for _ in 0..240 {
        walk(&mut s, V3::ZERO);
    }
    assert!(feet(&s).abs() < 0.1, "did not come down: {:.2}", feet(&s));
}

#[test]
fn the_same_climb_twice_is_the_same() {
    let run = || {
        let mut s = place();
        let mut events = Vec::new();
        for (x, _) in LEDGES.iter().take(4) {
            try_ledge(&mut s, *x);
            events.append(&mut s.events);
        }
        s.fingerprint(&events)
    };
    assert_eq!(run(), run());
}

#[test]
fn steps_up_to_0_45_m_are_walked_up() {
    let mut s = place();
    for (x, h) in super::place::STEPS {
        put(&mut s, x, 0.0, 1.2);
        let mut up = false;
        for _ in 0..120 {
            walk(&mut s, if up { V3::ZERO } else { NORTH });
            up |= (feet(&s) - h).abs() < 0.03 && s.f().lift < 0.03;
        }
        assert!(up && (feet(&s) - h).abs() < 0.05, "step {h}: feet at {:.2}", feet(&s));
    }
}

#[test]
fn a_lift_floats_up_and_holding_block_floats_down() {
    let mut s = place();
    let (x, z) = super::place::LIFT;
    put(&mut s, x, 0.0, z);
    for _ in 0..360 {
        walk(&mut s, V3::ZERO);
    }
    let top = feet(&s);
    assert!(
        s.f().climb.float && (top - super::place::DECK.0).abs() < 0.3,
        "hovering at the top: feet {top:.2}"
    );
    for _ in 0..120 {
        let p = s.f().pos;
        s.steer(V3::ZERO, p.add_scaled(NORTH, 4.0), true, false, None, None);
        s.step();
    }
    assert!(feet(&s) < top - 1.5, "floated down: feet {:.2} from {top:.2}", feet(&s));
}

/// Up the ladder, the hands and feet hold real rungs: a fist that has stopped moving is within 3 cm of a rung's middle
/// (and within the arm's reach of its shoulder), and a foot that has stopped has the ball of the foot on one, its
/// sole on top. Both ways: up, and back down from the top.
#[test]
fn hands_and_feet_hold_real_rungs() {
    use super::{RUNG, top_rung};
    let mut s = place();
    let (x, _) = TOWER;
    put(&mut s, x, 0.0, 1.5);
    let (mut last, mut still) = (None::<([V3; 2], [V3; 2])>, [[0; 2]; 2]);
    let (mut held, mut checked, mut bad) = (0, 0, Vec::new());
    for k in 0..1400 {
        let up = k < 600 && !(held > 0 && s.f().climb.now.is_none());
        walk(
            &mut s,
            if k < 600 {
                if up { NORTH } else { V3::ZERO }
            } else {
                NORTH.negate()
            },
        );
        let Some(c) = s.f().climb.now.filter(|c| c.how == super::How::Ladder) else {
            last = None;
            continue;
        };
        held += 1;
        let mid = c.face.add_scaled(c.n, -c.thick);
        let near = |p: V3| {
            let k = ((p.y - c.foot) / RUNG)
                .round()
                .clamp(1.0, top_rung(c.foot, c.lip) as f64);
            let r = mid.set_y(c.foot + k * RUNG);
            let off = p - r;
            (off - c.w.scale(off.dot(c.w))).length() // across the rung, not along it
        };
        if let Some((h0, f0)) = last {
            for i in 0..2 {
                still[0][i] = if c.hands[i].distance_to(h0[i]) < 1e-4 {
                    still[0][i] + 1
                } else {
                    0
                };
                still[1][i] = if c.feet[i].distance_to(f0[i]) < 1e-4 {
                    still[1][i] + 1
                } else {
                    0
                };
                let top = c.foot + top_rung(c.foot, c.lip) as f64 * RUNG;
                if still[0][i] > 4 && c.hands[i].y > top + 0.1 {
                    // on the top past the last rung
                    checked += 1;
                    if (c.hands[i].y - c.lip - 0.05).abs() > 0.01 {
                        bad.push(format!("step {k} hand {i}: at {:.2} past the last rung", c.hands[i].y));
                    }
                } else if still[0][i] > 4 {
                    checked += 1;
                    let torso = s.parts[s.f().parts.get("torso").unwrap()].q;
                    let sh = s.parts[s.f().parts.get("torso").unwrap()].p
                        + V3::new(if i == 0 { 0.47 } else { -0.47 }, 0.56, 0.0).apply_quaternion(torso);
                    let (d, r) = (near(c.hands[i]), c.hands[i].distance_to(sh));
                    if d > 0.03 || r > 1.07 {
                        bad.push(format!(
                            "step {k} hand {i}: {d:.3} off a rung, {r:.2} from the shoulder"
                        ));
                    }
                }
                if still[1][i] > 4 && c.feet[i].y > c.foot + 0.1 {
                    checked += 1;
                    let ball = c.feet[i].add_scaled(c.n, -0.15).set_y(c.feet[i].y - 0.022);
                    let d = near(ball);
                    if d > 0.03 {
                        bad.push(format!("step {k} foot {i}: ball {d:.3} off a rung"));
                    }
                }
            }
        }
        last = Some((c.hands, c.feet));
    }
    assert!(held > 200 && checked > 200, "held {held} steps, checked {checked}");
    assert!(
        bad.is_empty(),
        "{} of {checked}: {:?}",
        bad.len(),
        &bad[..bad.len().min(8)]
    );
}
