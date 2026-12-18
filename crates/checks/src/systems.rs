//! The ship's systems on their own (no Sim): does the cascade unfold in an order and at a pace a player can follow?
//! Ported from tools/checks/systems.mjs; it prints the same lines. Like the JS it measures and prints; it fails only
//! if a snapshot loaded on the other player's side gives a different picture, or makes events.
use sim::sim::Val;
use sim::systems::{Snapshot, SysEvent, Systems, js_num};

/// the simulation's step rate
const HZ: f64 = 120.0;

/// JS `v.toFixed(n)`: the exact value, rounded half up at the n-th decimal.
pub fn fixed(v: f64, n: usize) -> String {
    if !v.is_finite() {
        return js_num(v);
    }
    let neg = v < 0.0;
    let exact = format!("{:.1080}", v.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut digits: Vec<u8> = int.bytes().chain(frac.bytes().take(n)).collect();
    if frac.as_bytes().get(n).is_some_and(|&d| d >= b'5') {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let s = String::from_utf8(digits).unwrap();
    let (a, b) = s.split_at(s.len() - n);
    let body = if n > 0 { format!("{a}.{b}") } else { a.to_string() };
    if neg { format!("-{body}") } else { body }
}
/// a fraction as a percentage, three wide
fn pc(v: f64) -> String {
    format!("{:>3}%", fixed(v * 100.0, 0))
}
fn vec3(g: [f64; 3]) -> String {
    let c: Vec<String> = g
        .iter()
        .map(|&c| if c.abs() < 0.005 { "0".into() } else { fixed(c, 2) })
        .collect();
    format!("[{}]", c.join(", "))
}
/// One event's extra value as JS would print it in a template string.
fn val(v: &Val) -> String {
    match v {
        Val::N(x) => js_num(*x),
        Val::B(b) => b.to_string(),
        Val::S(s) => s.clone(),
        Val::V(p) => format!("{},{},{}", js_num(p.x), js_num(p.y), js_num(p.z)),
        Val::Pts(_) => "[pts]".into(),
    }
}

/// What one event says, in a line.
fn say(e: &SysEvent) -> String {
    let more: Vec<String> = e.more.iter().map(|(k, v)| format!("{k} {}", val(v))).collect();
    let more = if more.is_empty() {
        String::new()
    } else {
        format!("  ({})", more.join(", "))
    };
    format!("{:<16} {}{}", e.kind, e.id, more)
}
/// A line about the whole ship at this moment.
fn status(s: &Systems) -> String {
    let r = s.node("reactor").unwrap();
    let rooms: Vec<String> = s.rooms().iter().map(|o| format!("{} {}", o.id, pc(o.power))).collect();
    let shaft = s.room("shaft");
    format!(
        "heat {} output {} coolant {} | {} | shaft g {}",
        fixed(r.heat, 2),
        pc(r.output),
        pc(r.coolant),
        rooms.join("  "),
        vec3(shaft.gravity)
    )
}

type Act = Box<dyn Fn(&mut Systems)>;

/// An action at a time: [when, what, do].
fn at(when: f64, what: &str, f: impl Fn(&mut Systems) + 'static) -> (f64, String, Act) {
    (when, what.to_string(), Box::new(f))
}

struct Opts {
    at: Vec<(f64, String, Act)>,
    every: f64,
    show: f64,
    quiet: Vec<&'static str>,
    line: fn(&Systems) -> String,
}
impl Default for Opts {
    fn default() -> Self {
        Opts {
            at: Vec::new(),
            every: 4.0,
            show: 2.0,
            quiet: Vec::new(),
            line: status,
        }
    }
}

/// Run a scenario: seconds long, with actions at given times, scrap delivered every `every` seconds (0: never), a
/// status line every `show` seconds, and every event printed as it happens.
fn scenario(title: &str, seconds: f64, o: Opts) -> (Systems, u32) {
    println!("\n-- {title}");
    let mut s = Systems::new();
    let mut todo = o.at;
    todo.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut todo = std::collections::VecDeque::from(todo);
    let mut robots = 0;
    let mut last_show = -1.0;
    let mut last_deliver = 0.0;
    let mut k = 0.0;
    while k <= seconds * HZ {
        let t = k / HZ;
        while todo.front().is_some_and(|a| a.0 <= t + 1e-9) {
            let (when, what, f) = todo.pop_front().unwrap();
            f(&mut s);
            println!("{:>6} s  >> {what}", fixed(when, 1));
        }
        if o.every != 0.0 && t - last_deliver >= o.every - 1e-9 {
            last_deliver = t;
            let got = s.take("scrap_hold", 5.0);
            s.deliver("fabricator", got);
        }
        s.step(1.0 / HZ);
        for e in &s.events {
            if e.kind == "robot_ready" {
                robots += 1;
            }
            if !o.quiet.contains(&e.kind) {
                println!("{:>6} s  {}", fixed(e.t, 1), say(e));
            }
        }
        s.events.clear();
        if o.show != 0.0 {
            let tick = (t / o.show + 1e-9).floor();
            if tick != last_show {
                last_show = tick;
                println!("{:>6} s  {}", fixed(t, 1), (o.line)(&s));
            }
        }
        k += 1.0;
    }
    (s, robots)
}

/// Every number in the rooms and links, in the order JSON.stringify([rooms, links]) writes them.
fn nums(s: &Systems) -> Vec<f64> {
    let mut v = Vec::new();
    for r in s.rooms() {
        v.push(r.power);
        v.extend(r.gravity);
        v.push(r.strength);
        v.push(r.field);
    }
    for l in s.links() {
        v.push(l.capacity);
        v.push(l.amount);
    }
    v
}

/// Breaking in: hits in the weapons' own units at each weapon's pace, on one machine.
struct Blow {
    id: &'static str,
    size: f64,
    every: f64,
    from: f64,
    to: Option<f64>,
    /// [cycle, seconds off]: off to fight the guards
    pause: Option<[f64; 2]>,
}
fn blow(id: &'static str, size: f64, every: f64) -> Blow {
    Blow {
        id,
        size,
        every,
        from: 0.0,
        to: None,
        pause: None,
    }
}

/// When does its shield fall, and when does it break, if ever?
fn siege(title: &str, plan: &[Blow]) {
    let seconds = 120.0;
    let mut s = Systems::new();
    let mut down: Option<f64> = None;
    let mut broken: Option<f64> = None;
    let (mut stopped, mut soaked, mut dealt, mut hits) = (0, 0.0, 0.0, 0);
    let last = plan.last().unwrap().id;
    let mut k = 0.0;
    while k <= seconds * HZ {
        let t = k / HZ;
        for p in plan {
            let on = p.pause.is_none_or(|[c, off]| t % c < c - off);
            let every = sim::systems::js_round(p.every * HZ);
            if on && t >= p.from && t < p.to.unwrap_or(seconds) && k % every == 0.0 {
                s.damage(p.id, p.size);
                let h = &s.last_hit;
                hits += 1;
                soaked += h.shield;
                dealt += h.dealt;
                if h.armor || h.sealed {
                    stopped += 1;
                }
            }
        }
        s.step(1.0 / HZ);
        for e in &s.events {
            if e.kind == "shield_down" && down.is_none() {
                down = Some(e.t);
            }
            if e.kind == "broken" && e.id == last && broken.is_none() {
                broken = Some(e.t);
            }
        }
        s.events.clear();
        k += 1.0;
    }
    let n = s.node(last).unwrap();
    println!(
        "{:<58} shield down {}, {}; {hits} hits, {stopped} stopped by armour, {} soaked, {} dealt",
        title,
        down.map_or("never".into(), |d| format!("{} s", fixed(d, 1))),
        broken.map_or(format!("not broken (health {})", pc(n.health)), |b| format!(
            "broken at {} s",
            fixed(b, 1)
        )),
        fixed(soaked, 0),
        fixed(dealt, 0)
    );
}

pub fn run() -> Result<(), String> {
    // 1. Nothing goes wrong: everything powered, robots built while haulers bring scrap, gravity normal.
    {
        let (s, robots) = scenario(
            "steady: 30 s, scrap delivered every 4 s",
            30.0,
            Opts {
                show: 10.0,
                ..Opts::default()
            },
        );
        let f = s.node("fabricator").unwrap();
        println!(
            "   robots built {robots}; fabricator scrap {}, hold pile {}; ship gravity {}",
            fixed(f.scrap.unwrap_or(0.0), 0),
            fixed(s.node("scrap_hold").unwrap().scrap.unwrap_or(0.0), 0),
            js_num(s.node("throttle").unwrap().strength)
        );
    }

    // 2. The pump is broken at 5 s and nobody answers.
    let break_pump = || at(5.0, "pump broken", |s| _ = s.damage("pump", 1000.0));
    scenario(
        "pump broken at 5 s, no answer",
        40.0,
        Opts {
            at: vec![break_pump()],
            quiet: vec!["robot_ready"],
            ..Opts::default()
        },
    );

    // 3. The ship answers: a stopgap at 12 s; separately, the bypass through the hold opened at 15 s; then a late
    // answer after the cascade has begun (stopgap at 26 s, bypass at 30 s).
    let patch_pump = || at(12.0, "repair robots patch the pump (stopgap)", |s| s.patch("pump"));
    let open_bypass = || {
        at(15.0, "robots open the bypass through the cargo hold", |s| {
            s.set("bypass_hold", "open", 1.0);
        })
    };
    let quiet = || vec!["robot_ready"];
    scenario(
        "pump broken at 5 s, stopgap at 12 s (lasts 30 s)",
        50.0,
        Opts {
            at: vec![break_pump(), patch_pump()],
            quiet: quiet(),
            show: 4.0,
            ..Opts::default()
        },
    );
    scenario(
        "pump broken at 5 s, bypass opened at 15 s",
        30.0,
        Opts {
            at: vec![break_pump(), open_bypass()],
            quiet: quiet(),
            show: 3.0,
            ..Opts::default()
        },
    );
    scenario(
        "pump broken at 5 s, late answer: stopgap at 26 s, bypass at 30 s",
        45.0,
        Opts {
            at: vec![
                break_pump(),
                at(26.0, "repair robots patch the pump (stopgap)", |s| s.patch("pump")),
                at(30.0, "robots open the bypass through the cargo hold", |s| {
                    s.set("bypass_hold", "open", 1.0);
                }),
            ],
            quiet: quiet(),
            show: 3.0,
            ..Opts::default()
        },
    );
    scenario(
        "pump broken at 5 s, bypass at 15 s, then the player breaks the bypass line at 25 s",
        45.0,
        Opts {
            at: vec![
                break_pump(),
                open_bypass(),
                at(25.0, "player breaks the bypass line", |s| {
                    _ = s.damage("bypass_hold", 1000.0)
                }),
            ],
            quiet: quiet(),
            show: 5.0,
            ..Opts::default()
        },
    );

    // The player goes for the breaker instead: each blow costs the least important rooms their power.
    scenario(
        "breaker hit for 25 hp at 3 s, 6 s and 9 s, then repaired at 14 s",
        18.0,
        Opts {
            at: vec![
                at(3.0, "breaker hit", |s| _ = s.damage("breaker", 25.0)),
                at(6.0, "breaker hit", |s| _ = s.damage("breaker", 25.0)),
                at(9.0, "breaker hit", |s| _ = s.damage("breaker", 25.0)),
                at(14.0, "breaker repaired", |s| _ = s.repair("breaker", 80.0)),
            ],
            quiet: quiet(),
            show: 3.0,
            ..Opts::default()
        },
    );

    // 4. Full recovery once the pump is repaired.
    scenario(
        "pump broken at 5 s, repaired in steps from 28 s",
        50.0,
        Opts {
            at: vec![
                break_pump(),
                at(28.0, "repair +20 hp", |s| _ = s.repair("pump", 20.0)),
                at(30.0, "repair +20 hp", |s| _ = s.repair("pump", 20.0)),
                at(32.0, "repair +20 hp", |s| _ = s.repair("pump", 20.0)),
            ],
            quiet: vec!["robot_ready"],
            ..Opts::default()
        },
    );

    // 5. The haulers stop: the fabricator works through its stock and starves; a late delivery wakes it.
    {
        fn fab(s: &Systems) -> String {
            let f = s.node("fabricator").unwrap();
            format!(
                "fabricator scrap {}, {}{}",
                fixed(f.scrap.unwrap_or(0.0), 0),
                if f.building {
                    format!("building {}", pc(f.progress))
                } else {
                    "idle".into()
                },
                if f.starved { " (starved)" } else { "" }
            )
        }
        let (_, robots) = scenario(
            "no scrap delivered; then 10 scrap at 40 s",
            60.0,
            Opts {
                every: 0.0,
                show: 5.0,
                line: fab,
                at: vec![at(40.0, "a hauler finally delivers 10 scrap", |s| {
                    s.deliver("fabricator", 10.0);
                })],
                ..Opts::default()
            },
        );
        println!("   robots built {robots}");
    }

    // 6. Gravity: throttle to 0, then 1.5; the shaft stays sideways while its device has power; then the device is
    // switched off.
    {
        fn g(s: &Systems) -> String {
            let ship = s.room("cargo_hold");
            let shaft = s.room("shaft");
            format!(
                "throttle {}  ship strength {}  hold g {}  shaft g {}",
                js_num(s.node("throttle").unwrap().level),
                fixed(ship.strength, 2),
                vec3(ship.gravity),
                vec3(shaft.gravity)
            )
        }
        scenario(
            "gravity: throttle 0 at 2 s, 1.5 at 8 s, gravity device off at 16 s, back on at 22 s",
            28.0,
            Opts {
                show: 1.0,
                line: g,
                quiet: vec!["robot_ready"],
                at: vec![
                    at(2.0, "throttle to 0", |s| _ = s.set("throttle", "level", 0.0)),
                    at(8.0, "throttle to 1.5", |s| _ = s.set("throttle", "level", 1.5)),
                    at(16.0, "gravity device switched off", |s| {
                        _ = s.set("gravity_device", "on", 0.0)
                    }),
                    at(22.0, "gravity device back on", |s| {
                        _ = s.set("gravity_device", "on", 1.0)
                    }),
                ],
                ..Opts::default()
            },
        );
    }

    // 7. The other player's mirror: snapshot size, and a load gives the same picture.
    let mut bad = Vec::new();
    {
        let (s, _) = scenario(
            "snapshot during a cascade (pump broken, breaker hit and patched)",
            20.0,
            Opts {
                show: 0.0,
                quiet: vec![
                    "robot_ready",
                    "overheating",
                    "throttled",
                    "unpowered",
                    "powered",
                    "shed",
                    "restored",
                    "gravity_lost",
                    "gravity_restored",
                    "broken",
                    "damaged",
                    "patched",
                ],
                at: vec![
                    break_pump(),
                    at(6.0, "breaker hit", |s| _ = s.damage("breaker", 60.0)),
                    at(8.0, "breaker patched", |s| s.patch_with("breaker", 0.6, 20.0)),
                ],
                ..Opts::default()
            },
        );
        let text = s.snapshot().to_json();
        let mut copy = Systems::new();
        copy.load(&Snapshot::from_text(&text)?);
        // the largest difference between the two pictures, over every number in rooms and links
        let (a, b) = (nums(&s), nums(&copy));
        let worst = if a.len() == b.len() {
            a.iter()
                .zip(&b)
                .map(|(x, y)| (x - y).abs())
                .fold(f64::NEG_INFINITY, f64::max)
        } else {
            f64::INFINITY
        };
        println!("   snapshot {} bytes: {text}", text.len());
        println!(
            "   mirror after load: largest difference {} ({}); events from load: {}",
            fixed(worst, 4),
            if worst < 0.01 { "fine" } else { "TOO BIG" },
            copy.events.len()
        );
        println!("   links now:");
        for l in s.links() {
            println!(
                "     {:<8} {} -> {}  {} of {}",
                l.flow,
                l.from,
                l.to,
                pc(l.amount),
                js_num(l.capacity)
            );
        }
        if worst >= 0.01 {
            bad.push("the mirror's picture differs after a load".to_string());
        }
        if !copy.events.is_empty() {
            bad.push("loading a snapshot made events".to_string());
        }
    }

    // 8. Breaking in is hard. Hits in the weapons' own units (HARM in arms.rs: swing 6, thrust 11, mallet 9, slam 12,
    // bolt 1.7), at each weapon's pace, on one machine: when does its shield fall, and when does it break, if ever?
    println!("\n-- breaking in: one player hitting nonstop unless noted, for up to 120 s");
    siege("reactor, slam (12) every second", &[blow("reactor", 12.0, 1.0)]);
    siege("pump, laser bolts (1.7, four a second)", &[blow("pump", 1.7, 0.25)]);
    siege("pump, sword swings (6, every 0.83 s)", &[blow("pump", 6.0, 0.83)]);
    siege("pump, sword thrusts (11, every 1.2 s)", &[blow("pump", 11.0, 1.2)]);
    siege("pump, mallet blows (9, every second)", &[blow("pump", 9.0, 1.0)]);
    siege(
        "pump, mallet, 3 s off in every 8 to fight guards",
        &[Blow {
            pause: Some([8.0, 3.0]),
            ..blow("pump", 9.0, 1.0)
        }],
    );
    siege(
        "pump, two players: mallet and thrusts",
        &[blow("pump", 9.0, 1.0), blow("pump", 11.0, 1.2)],
    );
    siege(
        "shield machine first (mallet, 0 to 12 s), then the pump",
        &[
            Blow {
                to: Some(12.0),
                ..blow("shield_reactor", 9.0, 1.0)
            },
            Blow {
                from: 12.0,
                ..blow("pump", 9.0, 1.0)
            },
        ],
    );
    siege("breaker, mallet", &[blow("breaker", 9.0, 1.0)]);
    siege("gravity device, mallet", &[blow("gravity_device", 9.0, 1.0)]);
    if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
}
