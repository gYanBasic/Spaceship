# Porting VoxelClash to Rust: rules every agent follows

The JS in `src/` is the reference. It stays untouched until the Rust port matches it. Read `HANDOFF.md` (at the repo root) first: it explains the game, the files and the checks.

## Stack (pinned in the root Cargo.toml; do not change versions)

- Rust 1.99.1, edition 2024.
- Bevy 0.20.1 (only in `crates/game`).
- rapier3d 0.36.1 with `enhanced-determinism`, used directly (not bevy_rapier), only in `crates/sim`.
- renet 2.0.1 / bevy_renet 6.0.0, bevy_egui 0.43.2, serde_json.

## Crates

- `crates/sim`: the simulation, with no Bevy. Physics at 120 Hz, headless.
- `crates/game`: the Bevy app (a lib plus the `game` binary).
- `crates/checks`: the headless checks, run as `cargo run -p checks -- <name>`.

## Porting

- Port faithfully: the same constants, logic, order of operations, names (snake_case for functions and fields, CamelCase for types) and seeds. Keep the JS comments, adapted. They are plain sentences explaining why, so keep that voice.
- Sim maths in f64, as JS numbers are. Rapier is f32; convert at the boundary, as the JS does through rapier3d-compat.
- Randomness: port the JS generators exactly (for example mulberry32 in `src/hall.js` `rng`), never the `rand` crate, so the same seed gives the same world.
- Bit-identical results between JS and Rust are not the goal (sin, cos and float order differ). The goal is the same behaviour: the ported checks pass with the same thresholds, and the Rust sim is deterministic with itself (the same run twice gives byte-identical output).
- Comments and names: never the words "shattering" or "shards". The ship's AI was infected, never shattered.

## Working alongside other agents

- Edit only the files your brief gives you. If you need something from a file someone else owns, write what you need in your final report. Until it arrives, use a clearly marked, minimal stand-in in your own file (`// STAND-IN until <module> lands: ...`).
- Build with your own target folder so parallel builds don't wait on each other: `CARGO_TARGET_DIR=target/<your-agent-name> cargo build ...`
- Every build output stays on E: (inside your worktree's or the repo's `target/`). Never build into C: (no scratchpad, no Temp): new exes there set off the user's antivirus on every build script.
- Format only your own files: `rustfmt --edition 2024 <file>` (`rustfmt.toml` sets max_width 120). Don't run `cargo fmt` over the whole workspace.
- Don't commit or push: the lead commits. Don't touch `src/`, `tools/`, `index.html` or anything JS. Never run prettier on `src/page.html`.
- Never launch a web browser. Screenshots of the Bevy app come from the app itself (Bevy's screenshot API, saved to a file).
- Don't kill processes you didn't start.
- Finish with a short report: what is ported, what is not, what you need from other modules, and the exact commands you ran with their results.
