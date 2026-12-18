# crates/sim: how the simulation is shaped

The JS simulation is one class, `Sim`, with seven mixins copied onto it (`Object.assign(Sim.prototype, MonsterMixin, FighterMixin, ContactMixin, ArmsMixin, MobsMixin, MinesMixin, ShipMixin)`). They all share `this`. This crate keeps that shape, so a JS line still has one obvious place in Rust, and it splits the shared state so that each subsystem can be ported in its own file without touching `sim.rs`.

## The shape

- **One `Sim` struct** (`sim.rs`) holds everything the JS kept on `this`.
- **One `impl Sim` block per JS file.** `fighter.rs` holds the fighter's methods, `monster.rs` the giant's, and so on. Rust allows any number of `impl Sim` blocks across the crate, so `self.step_monster()` in `sim.rs` and `self.struck(...)` in `contact.rs` work exactly like `this.stepMonster()` and `this.struck(...)`.
- **One state struct per subsystem, in its own file.** `sim.rs` only declares the field.

| `Sim` field | type (file) | JS |
|---|---|---|
| `cfg` | `Cfg` (sim.rs) | `this.cfg` (DEFAULTS merged). `seed` is new: the dice |
| `events` | `Vec<Event>` (sim.rs) | `this.events` |
| `world` | `rapier3d::PhysicsWorld` | `this.world` |
| `time`, `tick`, `g_now`, `lid` | sim.rs | the same |
| `rng` | `math::Rng` | `Math.random` (see Randomness) |
| `parts` | `core::Parts` | `this.parts` (Set) |
| `by_col` | `HashMap<ColliderHandle, PartId>` | `this.byCol` |
| `log` | `Log` (sim.rs) | `this.log`, with every field the JS added later already declared |
| `place`, `deep`, `deep_solids` | sim.rs | `this.place`, `this.deep`, `this.deepSolids` |
| `ground`, `ground_body`, `fixed_body`, `statics` | rapier handles | the same |
| `map` | `Option<map::ShipMap>` | `this.map` |
| `machines` | `Vec<map::Machine>` (with `col`) | `this.machines` (Map by id, data order) |
| `door_cols` | `BTreeMap<String, ColliderHandle>` | `this.doorCols` |
| `systems` | `Option<systems::Systems>` | `this.systems` |
| `crew`, `me`, `who`, `arm` | `Vec<fighter::Crew>` and indices | `this.crew`, `this.me`, `this.who`, `this.arm` |
| `monster` | `monster::Monster` | `this.M` |
| `arms` | `arms::Arms` | `this.bolts`, `boltN`, `finish`, `solidAt`, `hang`, `hangAt` |
| `mines` | `mines::Mines` | `this.mines`, `this.waves`, `mineN` |
| `mobs` | `mobs::Mobs` | `this.mobs`, `this.corpses`, `this.mobWait`, the module-level `made` |
| `ship` | `ship::Ship` | `this.targets`, `boxOwner`, `dose`, `haulT`, `wrecks`, `built`, `builtWait` |

A subsystem that needs more shared state adds a field to **its own** struct, never to `Sim`. If something truly needs a new `Sim` field, ask the lead.

## The bound fighter (JS `bind`, `this.F`, `this.S`)

`this.F` and `this.S` became an index: `sim.who` is the crew member being handled, and `crew[who]` holds that fighter's state (`f: Fighter`, which carries the shield as `f.sh`), its weapon (`s: Sword`) and `before` (the root's speed before the physics step).

| JS | Rust |
|---|---|
| `this.bind(c)` | `self.bind(i)` (sets `who` and `arm`; returns `i`) |
| `this.F.x` (read) | `self.f().x` |
| `this.F.x = v` | `self.f_mut().x = v`, or `let w = self.who; self.crew[w].f.x = v` |
| `this.S` | `self.s()` / `self.s_mut()` |
| `F.sh` | `self.f().sh` |
| `this.who` | `self.who` (also stamped on every event by `emit`) |
| `sim.crew[sim.me]` | `self.crew[self.me]` |
| `this.foeOf(o)` | `self.foe_of(pos, &mut foe, grab) -> usize`; `self.monster_foe()` for the giant |

**Borrowing.** `self.f_mut()` borrows the whole `Sim`, so you cannot call another method while you hold it. The pattern used in `sim.rs` and `contact.rs`:

```rust
let w = self.who;
let f = &mut self.crew[w].f;   // borrows only self.crew
f.mode = "recover";
self.log.cut += 1;              // fine: another field
// self.emit(...) needs all of self: let go of f first (copy out what you need)
let p = self.crew[w].f.pos;
self.emit("meet", ev!["p" => p]);
```

Rapier bodies are reached through `self.world.bodies[handle]`, which only borrows `self.world`, so it can sit next to a borrow of `self.crew` or `self.parts`.

The HANDOFF trap still holds: never keep a `&Fighter` (or its index, assuming it is still bound) across a call that may bind another fighter. Bind, do the work, bind back.

## Parts, ids and rapier handles

- `core::Parts` is a slab: every part made in a game, named by `PartId` (its index). "In the fight" (`sim.parts.has(p)` in JS) is an insertion-ordered set inside it: `add`, `delete`, `has`, `len`, `ids()` (a copy, the JS `[...sim.parts]`), `iter()`. A removed part keeps its id and data, as a JS reference to a removed part could still be read. `reset` empties it.
- Fields JS added to parts later (`limb`, `attached`, `next`, `prev`, `joint`, `rest`, `len`, `full`, `z`, `gone`, `fi`, `twitch`, `was`, `dens`, `limbish`, `me`, `hits`, `mass`, `inertia`, `about`) are all declared on `Part`, with "unset" as `None`, `false` or 0.
- References between JS objects became ids: `part.limb: Option<LimbId>` (index into `monster.limbs`), `part.z: Option<MobId>` (index into `mobs.all`), `part.next/prev: Option<PartId>`. Robots are never removed from `mobs.all`; `mobs.live` is the JS `sim.mobs` list.
- `p.rb: Option<RigidBodyHandle>`, `p.col: Option<ColliderHandle>`, `p.joint: Option<ImpulseJointHandle>`. `by_col` maps a collider to its part. A robot's capsule maps to a bare stand-in part (`Mob::stand_in`: no cubes, not in the fight, `owner Z`, `role "robot"`, `rb` the root, `mass ROBOT_KG`, `z` set), the Rust form of JS `z.ref`.
- `body_for(id, me, hits, lin, ang)` returns the new body; the caller stores it in `p.rb`, as in JS. `fit_collider(id, rb)` replaces the part's collider and keeps `by_col` in step.
- `Part.id` is the JS id (counts from 1). It is per game here, not global: the JS `nextId` and robot counter `made` ran on across games in one process, which would make two runs in one process differ.
- Collision groups: `core::groups(me, hits)` gives rapier `InteractionGroups` (membership `me`, filter `hits`). The JS packed both into one number.
- Maths: `math::V3` / `Q4` are `Copy` f64 values with three.js behaviour (`apply_quaternion`, `from_unit_vectors`, `slerp`... step for step). Methods return new values: `a.clone().addScaledVector(d, s)` is `a.add_scaled(d, s)`. `From` converts to and from rapier's f32 types (`V3::from(rb.linvel())`, `v.r()`).
- `part.world(v)` returns the point rather than changing `v`.

## Events

`self.emit("melt", ev!["pts" => pts, "v" => v, "s" => s])`. An `Event` is its kind, `who`, and a list of named `Val`s (`N`, `B`, `S`, `V`, `Pts`), read back with `e.num("s")`, `e.v3("p")`, `e.text("what")`, `e.flag("air")`. No enum of every event type, so no phase-2 agent has to edit a shared list.

## Randomness

Every `Math.random()` is `self.random()`: mulberry32 seeded from `cfg.seed` (default 12345, the seed `same.mjs` installs), the same generator and numbers as the JS check. Never use the `rand` crate or anything global. Gait, ragdoll, map and contact use no randomness.

## Who owns what in phase 2

| Agent | Files |
|---|---|
| fighter (with arms, plasma, mines) | `fighter.rs`, `arms.rs`, `mines.rs` |
| giant | `monster.rs` |
| robots and ship | `mobs.rs` (zombies.js), `machines.rs`, `systems.rs`, `conduits.rs`, `ship.rs` |
| net | `net.rs` |
| sim (this foundation) | `lib.rs`, `math.rs`, `core.rs`, `sim.rs`, `map.rs`, `contact.rs`, `ragdoll.rs`, `gait.rs`, `drive.rs`, `crates/checks/src/main.rs` |

Each stub says at its top what is already ported and what is a no-op. Keep the signatures that `sim.rs`, `contact.rs` and `drive.rs` call (listed below); add anything else freely in your own file.

| Called from the foundation | Lives in |
|---|---|
| `make_fighter(i, n)` (pushes the crew member and binds it), `steer(wish, aim, block, holding, mark, point)`, `use_skill(skill)`, `spot_on(part) -> V3`, `step_fighter()`, `pose_fighter()`, `blocking()`, `shocked(dv, k)`, `spring_off(p)`, `fall()` | fighter.rs |
| `equip(kind)`, `hurt(amount, How)`, `finish_now()`, `settled()`, `mallet_pass()`, `step_bolts()`, `step_beam()`, `arm(name)`, `harm_of(mode)`, `HARM` | arms.rs |
| `make_monster(spot, yaw)`, `pose_monster()`, `step_monster()`, `kill_monster()`, `loosen(part)`, `acting(limb)` | monster.rs |
| `make_mobs()`, `step_mobs()`, `mobs_after()`, `blade_mobs(a, b, live)`, `Mobs::get`, `Mob::root` | mobs.rs |
| `step_mines()` | mines.rs |
| `make_ship()`, `step_ship()`, `strike_machines()` | ship.rs |
| `Systems::node(id) -> Option<Node>` (`strength`, `level`), `Systems::set(id, key, value)` | systems.rs |

Things the foundation already provides that phase 2 should use, not redo: `cut_part`, `meeting`, `settle`, `break_off`, `sever`, `link`/`unlink`, `drop`, `heal`, `vel_of`, `body_for`, `fit_collider`, `density`, `blade`, `striking`, `brushes`, `what_is` (sim.rs); `struck`, `driven_home`, `contacts`, `contest`, `drive`, `monster_give`, `fighter_give`, `guard_power` (contact.rs); `ground_at`, `solid_ray`, `route`, `room_at`, `giant_spot`, `lock`/`unlock`, `pull`, `set_gravity`; `ShipMap` (map.rs); `Gait` (gait.rs); `ragdoll::ease`, `SKELETON`, `range_of`; `Driver` (drive.rs).

Notes for porting:

- **Gait landings.** `Gait::step` returns `[bool; 2]`, the feet that landed this step, where the JS called `landed(f)` during the step. Handle them after the call, left foot first.
- **Ragdoll.** `ragdoll::ease(&mut self.world.bodies, Parent::Part(&self.parts[a]) or Parent::Body(root), &self.parts[b], rest, lo, hi, tone, grip)`. It borrows `world.bodies` and `parts` separately, so it fits in one statement.
- **Strings.** Modes, phases, kinds and weapon names are `&'static str`, compared as in JS. `what` and roles are `String`.
- **JS `undefined`.** A field the JS read before it was ever set (`F.jab || 0`) starts at 0 or `None` here.
- **Places.** `sim.rs` uses a marked STAND-IN for `places::deep` / `places::hall` until the hall agent's versions land (one plain floor each).
- **Voxel model builders.** `fighter.rs` and `monster.rs` call STAND-INs for `fighter_grids` / `monster_grids` (none, or two plain blocks). Switch to `crate::voxels::*` when the voxels agent lands them.

## Checks

`crates/checks` is a registry: `CHECKS` in `src/main.rs` lists `(name, fn, about)`, one file per check. Run `cargo run -p checks -- boot same`, or `all`. A check prints what it measured and returns `Err(reason)` on failure. A panic counts as that check's failure, and the others still run. Ported checks keep the JS file's name and thresholds.

- `boot`: every map (arena, ship, deep, hall) builds and runs 10 s with no input. It prints bodies, colliders, parts and the time per step.
- `same`: the `same.mjs` script, per weapon, run twice in one process. The two runs must match byte for byte. It prints the same.mjs line and an FNV fingerprint of every part, body and event (`Sim::fingerprint`). It also drops soft blocks on the giant, sweeps a blade through them and splits them, so cutting is covered while the fighter is a stub. Compare the printed fingerprint before and after a change that should alter nothing.
