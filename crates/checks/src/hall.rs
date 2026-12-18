//! The great hall (map 'hall', the launch bay): the fighter starts on the control balcony and walks the route the
//! robots use (sim::places::hall::route): down their catwalk along the end wall to their settlement, down the freight
//! ramps terrace by terrace, over the bridge across the void and in through the opening they cut into the vehicle's
//! habitat. A scripted driver steers along the route; the check reports the time and fails on a fall or a stall.
use sim::math::V3;
use sim::places::hall;

use crate::fkit::{root_y, sim};

/// How long the walk may take, in simulated seconds.
const LIMIT: f64 = 400.0;

pub fn run() -> Result<(), String> {
    let mut bad = Vec::new();
    let mut fail = |msg: String| {
        println!("  FAIL {msg}");
        bad.push(msg);
    };
    let cfg = |c: &mut sim::Cfg| {
        c.map = "hall".into();
        c.foe = "none".into();
        c.mobs = 0;
    };
    let y = |s: &sim::Sim| root_y(s) - 1.05;
    let mut s = sim(cfg);
    for _ in 0..60 {
        s.step();
    }
    let f = s.f();
    println!(
        "start {:.1}, {:.1}: y {:.2} on ground {:.2}, standing {}",
        f.pos.x,
        f.pos.z,
        y(&s),
        f.gy,
        f.up
    );
    if !f.up || f.gy.abs() > 0.05 {
        fail("not standing on the balcony".into());
    }

    // the route, and how far along it each point is
    let route = hall::route();
    let mut along = vec![0.0];
    for w in route.windows(2) {
        along.push(along.last().unwrap() + w[0].distance_to(w[1]));
    }
    let total = *along.last().unwrap();
    println!("the route: {} points, {total:.0} m, from {:.1} down to {:.1}", route.len(), route[0].y, route.last().unwrap().y);
    let point_at = |d: f64| {
        let i = along.partition_point(|&a| a < d).clamp(1, route.len() - 1);
        let t = ((d - along[i - 1]) / (along[i] - along[i - 1]).max(1e-6)).clamp(0.0, 1.0);
        route[i - 1].lerp(route[i], t)
    };

    // walk it: keep to the point a little ahead of the nearest one, never going back
    let t0 = s.time;
    let mut done = 0.0f64;
    let mut worst = 0.0f64;
    let mut last_gain = s.time;
    let mut fell = None;
    let mut marks = Vec::new();
    let mut next_mark = 0.0;
    while s.time - t0 < LIMIT {
        let p = s.f().pos;
        let gy = s.f().gy;
        // the nearest point of the route ahead of what is done (within a stretch), by plan and height
        let mut best = (f64::MAX, done);
        let mut d = done;
        while d < (done + 25.0).min(total) {
            let q = point_at(d);
            let e = (q.x - p.x).hypot(q.z - p.z) + (q.y - gy).abs() * 2.0;
            if e < best.0 {
                best = (e, d);
            }
            d += 0.5;
        }
        if best.1 > done + 0.2 {
            last_gain = s.time;
        }
        done = done.max(best.1);
        let q = point_at(done);
        worst = worst.max((q.x - p.x).hypot(q.z - p.z));
        if gy < q.y - 4.0 {
            fell = Some((p, gy, q));
            break;
        }
        if done >= total - 1.0 {
            break;
        }
        if s.time - last_gain > 8.0 {
            break;
        }
        if done >= next_mark {
            marks.push(format!("{:.0} m at {:.0} s (y {:.1})", done, s.time - t0, gy));
            next_mark += 150.0;
        }
        let aim = point_at((done + 3.0).min(total));
        let wish = V3::new(aim.x - p.x, 0.0, aim.z - p.z).normalize();
        s.steer(wish, p.add_scaled(wish, 4.0), false, false, None, None);
        s.step();
        s.events.clear();
    }
    let f = s.f();
    let took = s.time - t0;
    println!("  {}", marks.join(", "));
    println!(
        "walked {done:.0} of {total:.0} m in {took:.1} s ({:.1} m/s): now at {:.1}, {:.1}, {:.1} on ground {:.2}, \
         standing {}; strayed at most {worst:.1} m from the route",
        done / took.max(1e-6),
        f.pos.x,
        y(&s),
        f.pos.z,
        f.gy,
        f.up
    );
    if let Some((p, gy, q)) = fell {
        fail(format!("fell off at {:.1}, {:.1} (ground {gy:.1}, the route is at {:.1})", p.x, p.z, q.y));
    } else if done < total - 1.0 {
        fail(format!("stalled {done:.0} m along the route, at {:.1}, {:.1}, {:.1}", f.pos.x, f.gy, f.pos.z));
    }
    let end = *route.last().unwrap();
    if (f.gy - end.y).abs() > 0.5 {
        fail(format!("ended on ground {:.2}, not the deck inside the vehicle ({:.2})", f.gy, end.y));
    }
    if !f.up {
        fail("fell over on the way".into());
    }
    if bad.is_empty() {
        println!("\nall great hall checks passed: balcony to the inside of the vehicle in {took:.0} s");
        Ok(())
    } else {
        println!("\n{} FAILED", bad.len());
        Err(bad.join("; "))
    }
}
