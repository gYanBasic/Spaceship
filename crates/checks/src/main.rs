//! Headless checks, ported from tools/checks: cargo run -p checks -- <name> [<name>...]
//! Each check is a function in its own file, listed in CHECKS. It prints what it measured and returns Err with the
//! reason when something is wrong; the run ends with exit code 1 if any check failed. A panic inside a check counts as
//! a failure of that check, and the others still run.
//!
//! To add a check: put `pub fn run() -> Result<(), String>` in src/<name>.rs, add `mod <name>;` and one line to CHECKS.
mod boot;
mod conduits;
mod rooms;
mod same;
mod systems;

type Check = fn() -> Result<(), String>;

/// Every check by name, in the order `all` runs them.
const CHECKS: &[(&str, Check, &str)] = &[
    ("boot", boot::run, "every map builds and runs 10 s with no input"),
    (
        "same",
        same::run,
        "the same scripted fight twice gives the same fingerprint",
    ),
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
