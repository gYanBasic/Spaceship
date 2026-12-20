//! Headless checks, ported from tools/checks: cargo run -p checks -- <name> [<name>...]
//! Each check is a function in its own file, listed in CHECKS. It prints what it measured and returns Err with the
//! reason when something is wrong; the run ends with exit code 1 if any check failed. A panic inside a check counts as
//! a failure of that check, and the others still run.
//!
//! To add a check: put `pub fn run() -> Result<(), String>` in src/<name>.rs, add `mod <name>;` and one line to CHECKS.
mod arms;
mod boot;
mod keep;
mod face;
mod giant;
mod hug;
mod idle;
mod mobwalk;
mod pack;
mod robots;
mod charges;
mod whip;
mod pinch;
mod laser;
mod same;
// the fighter's checks
mod arc;
mod block;
mod climb;
mod deep;
mod duo;
mod fkit;
mod gravity;
mod hall;
mod hands;
mod hyper;
mod rate;
mod stroke;
mod thrust;
mod top;
mod conduits;
mod rooms;
mod systems;
// the shared game
mod net;
mod netsize;

type Check = fn() -> Result<(), String>;

/// Every check by name, in the order `all` runs them.
const CHECKS: &[(&str, Check, &str)] = &[
    ("boot", boot::run, "every map builds and runs 10 s with no input"),
    ("keep", keep::run, "the weapon stays in the hand through a fall"),
    (
        "same",
        same::run,
        "the same scripted fight twice gives the same fingerprint",
    ),
    ("face", face::run, "how far the monster is pushed from each side; getting behind it"),
    ("hug", hug::run, "swings while pressed against the monster"),
    ("idle", idle::run, "the monster is never marked unless the player attacks"),
    ("giant", giant::run, "the giant alone: walks to a still target, faces it and attacks, 20 s"),
    ("robots", robots::run, "a minute against six robots: kills per minute by weapon and skill"),
    ("pack", pack::run, "six awake robots and a fighter who does not fight back"),
    ("mobwalk", mobwalk::run, "six robots woken around a still fighter: do they come, and what do they do"),
    (
        "arms",
        arms::run,
        "each weapon: time to kill, what it does, what the killing blow leaves",
    ),
    (
        "charges",
        charges::run,
        "lightning charges: groups, seizing without cutting, wear, no air, the rack, E, kill rates",
    ),
    (
        "pinch",
        pinch::run,
        "the magnetic pinch: the coil jams what it hits, a spent bank only knocks, crushed for good, dropped whole, the giant",
    ),
    (
        "laser",
        laser::run,
        "the ablation laser: pulses shove, a second throws, loaded throws, the floor launches you, heat shuts it off, the giant",
    ),
    (
        "whip",
        whip::run,
        "the whip: lashes landing, cuts that wear before they take a limb, grabs that yank and throw, the giant, cost",
    ),
    // the fighter's checks
    ("arc", arc::run, "blade speed through one swing"),
    ("hands", hands::run, "hand and arm turn per step in every stroke"),
    ("stroke", stroke::run, "is the right stroke chosen, and does it land"),
    ("thrust", thrust::run, "does the sword thrust land; which weapons have which skills"),
    ("block", block::run, "the same blow against natural, badly aimed and well aimed blocks"),
    ("hyper", hyper::run, "bash by hold time, and ragdoll joints past their range"),
    ("gravity", gravity::run, "jumps at each gravity, and fights in weak, no and strong gravity"),
    ("deep", deep::run, "the deep room: the spiral down, into the pit, the stepping stones"),
    ("hall", hall::run, "the great hall: balcony, terraces, bridge, into the vehicle"),
    ("climb", climb::run, "ledges in and out of reach, the ladder both ways, noclimb, the 6 m drop, host = mirror"),
    ("duo", duo::run, "two fighters, 60 s"),
    ("top", top::run, "what knocks the monster down"),
    ("rate", rate::run, "nonstop attacking, 12 one-minute fights"),
    (
        "systems",
        systems::run,
        "the ship's systems on their own: cascades, answers, the mirror, breaking in",
    ),
    (
        "conduits",
        conduits::run,
        "where each link's pipe, tray or belt runs; nothing in machines, laid the same twice",
    ),
    (
        "rooms",
        rooms::run,
        "the ship: starts, the way through doors, walls, locks, weapons on machines, step time",
    ),
    ("net", net::run, "a shared game encoded every 4 steps and read back into a mirror"),
    ("netsize", netsize::run, "where a shared game's bytes go"),
];

fn main() {
    let mut names: Vec<String> = std::env::args().skip(1).collect();
    if names.is_empty() {
        eprintln!("usage: cargo run -p checks -- <name>... | all\n");
        for (n, _, about) in CHECKS {
            eprintln!("  {n:<8} {about}");
        }
        std::process::exit(2);
    }
    if names.iter().any(|n| n == "all") {
        names = CHECKS.iter().map(|c| c.0.to_string()).collect();
    }
    let mut bad = 0;
    for name in names {
        println!("== {name}");
        let Some((_, check, _)) = CHECKS.iter().find(|c| c.0 == name) else {
            eprintln!("unknown check: {name}");
            bad += 1;
            continue;
        };
        match std::panic::catch_unwind(check) {
            Ok(Ok(())) => println!("ok: {name}"),
            Ok(Err(why)) => {
                println!("FAILED: {name}: {why}");
                bad += 1;
            }
            Err(_) => {
                println!("FAILED: {name}: panicked");
                bad += 1;
            }
        }
    }
    if bad > 0 {
        std::process::exit(1);
    }
}
