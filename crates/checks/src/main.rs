//! Headless checks, ported from tools/checks: cargo run -p checks -- <name> [<name>...]
fn main() {
    for name in std::env::args().skip(1) {
        println!("== {name}");
        eprintln!("unknown check: {name}");
        std::process::exit(1);
    }
}
