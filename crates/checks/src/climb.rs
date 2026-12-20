//! Climbing, in the test place (map 'climb', sim::climb::place): a bot fighter tries every ledge with the jump button
//! (1.0, 1.6, 2.2 standing, 2.8 only with the jump, 3.6 never), the noclimb block (never) and the machine housing,
//! climbs the ladder up the 6 m tower and back down, is knocked off it, walks off the tower (the 6 m drop), and walks
//! at single steps to see what walking alone gets up. It reports the reach heights it measured. Then the ship's own
//! getting-up pieces, each onto the 4 m deck: the lift tube, a carrier car, and the pulse pad's throw.
//!
//! The bot plays as a remote player does: its input goes through `net::read_intent` and `Driver`, as the host takes
//! it, and every 4 steps the state is encoded and read into a mirror, whose fighter must stand where the real one does
//! (host and client agree). The whole run is done twice and must leave the same fingerprint.
use sim::climb::place::{CARRIER, DECK, HOUSING, LEDGES, LIFT, NOCLIMB, PULSE, STEPS, TOWER};
use sim::climb::{How, REACH};
use sim::drive::Driver;
use sim::fighter::STAND;
use sim::math::V3;
use sim::net::{Intent, Mirror, Seen, by_id, encode_state, read_intent};
use sim::{Cfg, Event, Sim};

const NORTH: V3 = V3::new(0.0, 0.0, -1.0);
const STILL: V3 = V3::ZERO;
const SOUTH: V3 = V3::new(0.0, 0.0, 1.0);

/// The host, the bot's driver, and one player's mirror of it.
struct Run {
    sim: Sim,
    drive: Driver,
    seen: Seen,
    mirror: Mirror,
    k: u64,
    news: Vec<Event>,
    events: Vec<Event>,
    /// steps at which the mirror's fighter was not where the host's was, and the worst gap (m)
    net_bad: usize,
    net_worst: f64,
    /// the fighter was off its feet at some point
    fell: bool,
}

impl Run {
    fn new() -> Run {
        let sim = Sim::new(Cfg {
            map: "climb".into(),
            mobs: 0,
            foe: "none".into(),
            ..Cfg::default()
        });
        let mut r = Run {
            sim,
            drive: Driver::new(),
            seen: Seen::new(),
            mirror: Mirror::new(),
            k: 0,
            news: Vec::new(),
            events: Vec::new(),
            net_bad: 0,
            net_worst: 0.0,
            fell: false,
        };
        r.wait(0.25);
        r
    }
    fn feet(&self) -> f64 {
        V3::from(self.sim.world.bodies[self.sim.f().root].translation()).y - STAND
    }
    fn climbing(&self) -> Option<How> {
        self.sim.f().climb.now.map(|c| c.how)
    }
    /// One step with the walk held as a player's page sends it.
    fn step(&mut self, wish: V3) {
        let p = self.sim.f().pos;
        let aim = p.add_scaled(wish, 4.0);
        let o = read_intent(
            &Intent {
                wish: Some(wish.to_array()),
                aim: Some([aim.x, 0.0, aim.z]),
                on: 0,
                at: None,
                mark: 0,
                hover: 0,
                rmb: false,
                lmb: false,
                held: false,
                q: false,
            },
            &by_id(&self.sim),
        );
        self.sim.bind(0);
        self.drive.steer(&mut self.sim, &o);
        self.sim.step();
        self.fell |= !self.sim.f().up;
        self.news.extend(self.sim.events.iter().cloned());
        self.events.append(&mut self.sim.events);
        self.k += 1;
        if self.k.is_multiple_of(4) {
            let buf = encode_state(&mut self.sim, 0, &mut self.seen, &self.news);
            self.news.clear();
            if self.mirror.apply(&buf).is_err() {
                self.net_bad += 1;
                return;
            }
            self.mirror.events.clear();
            let f = &self.sim.f();
            let mut off = 0.0f64;
            for (_, id) in f.parts.iter() {
                let p = &self.sim.parts[id];
                off = off.max(self.mirror.by_id.get(&p.id).map_or(9.0, |q| q.p.distance_to(p.p)));
            }
            if self.mirror.f().mode != f.mode {
                off = 9.0;
            }
            self.net_worst = self.net_worst.max(off);
            if off > 3e-3 {
                self.net_bad += 1;
            }
        }
    }
    fn walk(&mut self, wish: V3, secs: f64) {
        for _ in 0..(secs * 120.0) as usize {
            self.step(wish);
        }
    }
    fn wait(&mut self, secs: f64) {
        self.walk(STILL, secs);
    }
    fn press(&mut self, k: &str) {
        self.sim.bind(0);
        self.drive.press(&mut self.sim, k, Some(false));
    }
    /// Stands the fighter at (x, y, z), still, facing north (the check's own hand, not a player's).
    fn put(&mut self, x: f64, y: f64, z: f64) {
        let s = &mut self.sim;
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
        self.wait(0.3);
    }
}

/// What one try at a ledge came to.
struct Try {
    top: f64,
    /// the mantle: in the air or not, the lip above the feet when it began, how long it took
    air: Option<bool>,
    rise: f64,
    took: f64,
}

/// Walks at the face north of (x, 1.2), presses jump against it and holds on, stopping once up there.
fn ledge(r: &mut Run, x: f64) -> Try {
    r.put(x, 0.0, 1.2);
    r.walk(NORTH, 0.6);
    r.press("jump");
    let (mut air, mut rise, mut took) = (None, 0.0, 0.0);
    for _ in 0..360 {
        let up = air.is_some() && r.climbing().is_none();
        r.step(if up { STILL } else { NORTH });
        if let Some(c) = r.sim.f().climb.now {
            air = air.or(Some(c.air));
            rise = c.rise;
            took = c.dur;
        }
    }
    Try {
        top: r.feet(),
        air,
        rise,
        took,
    }
}

/// The whole climb, one way; the lines it found wrong, and its fingerprint.
fn script(r: &mut Run, say: bool) -> (Vec<String>, u64) {
    let mut bad = Vec::new();
    let out = |l: String| {
        if say {
            println!("{l}");
        }
    };

    // ---- walking alone: which single steps does the gait get up?
    let mut walks = 0.0f64;
    for (x, h) in STEPS {
        r.put(x, 0.0, 1.2);
        // until up on it (walking on would only walk off its back)
        let mut up = false;
        for _ in 0..120 {
            r.step(if up { STILL } else { NORTH });
            up |= (r.feet() - h).abs() < 0.03 && r.sim.f().lift < 0.03;
        }
        let up = up && (r.feet() - h).abs() < 0.05;
        if up {
            walks = walks.max(h);
        }
        out(format!(
            "step {h:.2} m: {}",
            if up { "walked up" } else { "stopped at it" }
        ));
    }

    // ---- the jump on flat floor: how high the feet go
    r.put(0.0, 0.0, 6.0);
    r.press("jump");
    let mut apex = 0.0f64;
    for _ in 0..120 {
        r.step(STILL);
        apex = apex.max(r.feet());
    }
    out(format!(
        "jump: feet {apex:.2} m up at the top, so a jump reaches lips up to {:.2} m",
        apex + REACH
    ));

    // ---- the ledges, the noclimb block and the machine housing
    for (x, h) in LEDGES {
        let t = ledge(r, x);
        let got = (t.top - h).abs() < 0.1;
        let how = match t.air {
            Some(true) => format!(
                "pulled up from the jump (lip {:.2} m above the feet), {:.2} s",
                t.rise, t.took
            ),
            Some(false) => format!("pulled up standing, {:.2} s", t.took),
            None => "no hold".into(),
        };
        out(format!("ledge {h:.1} m: feet end at {:.2}: {how}", t.top));
        let want_air = match h {
            1.0 | 1.6 | 2.2 => Some(false),
            2.8 => Some(true),
            _ => None,
        };
        if want_air.is_some() != got || t.air != want_air {
            bad.push(format!("ledge {h} m: feet at {:.2}, mantle {:?}", t.top, t.air));
        }
    }
    let t = ledge(r, NOCLIMB.0);
    out(format!("noclimb block {:.1} m: feet end at {:.2}", NOCLIMB.1, t.top));
    if t.top > 0.1 || t.air.is_some() {
        bad.push(format!("climbed the noclimb block (feet at {:.2})", t.top));
    }
    let t = ledge(r, HOUSING.0);
    out(format!(
        "machine housing {:.1} m: feet end at {:.2}, {:.2} s",
        HOUSING.1, t.top, t.took
    ));
    if (t.top - HOUSING.1).abs() > 0.1 {
        bad.push(format!("not onto the machine housing (feet at {:.2})", t.top));
    }

    // ---- the ladder: up, off onto the top, back onto it from the top, down
    let (x, h) = TOWER;
    r.put(x, 0.0, 1.5);
    let t0 = r.sim.time;
    let mut held = false;
    let mut top_at = None;
    for _ in 0..(8.0 * 120.0) as usize {
        let up = held && r.climbing().is_none();
        r.step(if up { STILL } else { NORTH });
        held |= r.climbing() == Some(How::Ladder);
        if up && top_at.is_none() {
            top_at = Some(r.sim.time - t0);
        }
    }
    out(format!(
        "ladder up: {} the top ({:.2} m) after {:.1} s",
        if (r.feet() - h).abs() < 0.1 { "on" } else { "NOT on" },
        r.feet(),
        top_at.unwrap_or(f64::NAN)
    ));
    if !held || (r.feet() - h).abs() > 0.1 {
        bad.push(format!("ladder up: feet at {:.2}", r.feet()));
    }
    let t0 = r.sim.time;
    let mut on = false;
    let mut down_at = None;
    for _ in 0..(8.0 * 120.0) as usize {
        r.step(NORTH.negate());
        on |= r.climbing().is_some();
        if on && r.climbing().is_none() && down_at.is_none() {
            down_at = Some(r.sim.time - t0);
            break;
        }
    }
    r.wait(0.5);
    out(format!(
        "ladder down: feet {:.2} after {:.1} s",
        r.feet(),
        down_at.unwrap_or(f64::NAN)
    ));
    if !on || r.feet().abs() > 0.1 {
        bad.push(format!("ladder down: feet at {:.2}", r.feet()));
    }

    // ---- knocked off halfway up
    r.put(x, 0.0, 1.5);
    r.walk(NORTH, 1.6);
    let was = r.feet();
    let climbing = r.climbing() == Some(How::Ladder);
    r.sim.bind(0);
    r.sim.shocked(V3::new(1.5, 0.0, 1.5), 1.0);
    r.step(STILL);
    let off = r.climbing().is_none();
    r.wait(1.5);
    out(format!(
        "hit on the ladder at {was:.2} m: {}, now on the floor ({:.2}), standing {}",
        if off { "knocked off" } else { "STILL ON" },
        r.feet(),
        r.sim.f().up
    ));
    if !climbing || !off || r.feet().abs() > 0.1 {
        bad.push(format!(
            "hit on the ladder: climbing {climbing}, knocked off {off}, feet {:.2}",
            r.feet()
        ));
    }

    // ---- the 6 m drop: walk off the tower's east side
    r.put(x + 1.0, h, -2.0);
    r.fell = false;
    let mut fastest = 0.0f64;
    for _ in 0..(2.5 * 120.0) as usize {
        let v = V3::from(r.sim.world.bodies[r.sim.f().root].linvel());
        fastest = fastest.max(-v.y);
        let east = r.sim.f().pos.x < x + 4.0;
        r.step(if east { V3::new(1.0, 0.0, 0.0) } else { STILL });
    }
    out(format!(
        "6 m drop: landed at {:.2} at {fastest:.1} m/s, {}",
        r.feet(),
        if r.fell { "FELL OVER" } else { "on its feet throughout" }
    ));
    if r.fell || r.feet().abs() > 0.1 || fastest < 15.0 {
        bad.push(format!(
            "6 m drop: feet {:.2}, fell {}, {fastest:.1} m/s",
            r.feet(),
            r.fell
        ));
    }
    out(format!("walking gets up steps of {walks:.2} m"));

    // ---- the getting-up pieces, each onto the deck
    let (top, face) = DECK;
    let on_deck = |r: &Run| (r.feet() - top).abs() < 0.1 && r.sim.f().pos.z > face + 0.2 && r.sim.f().lift < 0.08;
    // the lift: walk in, float up, step out onto the deck
    r.put(LIFT.0, 0.0, 7.4);
    let t0 = r.sim.time;
    let (mut floated, mut at) = (false, None);
    for _ in 0..(8.0 * 120.0) as usize {
        r.step(if at.is_some() { STILL } else { SOUTH });
        floated |= r.sim.f().climb.float;
        if at.is_none() && on_deck(r) {
            at = Some(r.sim.time - t0);
        }
    }
    out(format!(
        "lift: {} the deck ({:.2} m) after {:.1} s",
        if on_deck(r) { "on" } else { "NOT on" },
        r.feet(),
        at.unwrap_or(f64::NAN)
    ));
    if !floated || !on_deck(r) {
        bad.push(format!("lift: floated {floated}, feet at {:.2}", r.feet()));
    }
    // a carrier: stand in its rising half, ride a car up, step off onto the deck
    r.put(CARRIER.0 - 0.75, 0.0, 7.4);
    let t0 = r.sim.time;
    let (mut rode, mut at) = (false, None);
    for _ in 0..(20.0 * 120.0) as usize {
        let f = r.sim.f();
        let wish = if at.is_some() {
            STILL
        } else if f.pos.z < CARRIER.1 || r.feet() > top - 0.15 {
            SOUTH
        } else {
            STILL
        };
        r.step(wish);
        rode |= r.feet() > 1.0;
        if at.is_none() && on_deck(r) {
            at = Some(r.sim.time - t0);
        }
    }
    out(format!(
        "carrier: {} the deck ({:.2} m) after {:.1} s",
        if on_deck(r) { "on" } else { "NOT on" },
        r.feet(),
        at.unwrap_or(f64::NAN)
    ));
    if !rode || !on_deck(r) {
        bad.push(format!("carrier: rode {rode}, feet at {:.2}", r.feet()));
    }
    // the pulse pad: step on, and it throws onto the deck
    r.put(PULSE.0, 0.0, 2.6);
    let t0 = r.sim.time;
    let (mut flew, mut at) = (false, None);
    for _ in 0..(4.0 * 120.0) as usize {
        r.step(if flew { STILL } else { SOUTH });
        flew |= r.sim.f().climb.fly.is_some();
        if at.is_none() && flew && on_deck(r) {
            at = Some(r.sim.time - t0);
        }
    }
    out(format!(
        "pulse pad: {} the deck ({:.2} m, z {:.2}) after {:.1} s",
        if on_deck(r) { "on" } else { "NOT on" },
        r.feet(),
        r.sim.f().pos.z,
        at.unwrap_or(f64::NAN)
    ));
    if !flew || !on_deck(r) {
        bad.push(format!("pulse pad: flew {flew}, feet at {:.2}", r.feet()));
    }
    let fp = r.sim.fingerprint(&r.events);
    (bad, fp)
}

pub fn run() -> Result<(), String> {
    let mut a = Run::new();
    let (mut bad, fa) = script(&mut a, true);
    println!(
        "host and mirror: {} of {} looks apart, worst {:.4} m",
        a.net_bad,
        a.k / 4,
        a.net_worst
    );
    if a.net_bad > 0 {
        bad.push(format!("the mirror's fighter was off the host's {} times", a.net_bad));
    }
    let mut b = Run::new();
    let (_, fb) = script(&mut b, false);
    println!("fingerprints: {fa:016x} {fb:016x}");
    if fa != fb {
        bad.push("two runs differ".into());
    }
    if bad.is_empty() {
        println!("\nall climbing checks passed");
        Ok(())
    } else {
        for l in &bad {
            println!("  FAIL {l}");
        }
        Err(bad.join("; "))
    }
}
