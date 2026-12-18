# Voxel Clash: handoff

State as of 18 December 2026. Read this, then `README.md`. The code is about 1,600 long lines in `src/`.

## What it is

A standalone browser demo in `E:\VoxelClash`. It asks: what if a Path of Exile 2 style fight had bodies and weapons that really collide? One player-controlled robot fights one giant and a pack of small zombie robots in an arena.

- It is **separate from `E:\RPG`**. Do not edit the RPG repo for it. That repo's AGENTS.md art and process rules do not apply here.
- **There is no version control.** The user has been asked about `git init` and has not answered. `backup/2026-12-17-before-weapons/` holds the version before the weapons were added, `backup/2026-12-18-before-small-robots/` the one before the robots, thrust and colour change.
- The last build was opened for the user. They have not yet commented on the newest changes (listed under "Latest changes").

## What the user has asked for

Treat these as standing decisions.

**Look**
- Real 3D, high tilted PoE-style camera, robots made of voxel cubes in the style of Clone Drone in the Danger Zone. Simple but deliberate; "not shitty amateur Blender work".
- Fire and plasma are never cubes. They are effects around a solid metal weapon. The shield is solid, semi-transparent laser.
- Colours carry meaning: red with a white middle is heat (fire, plasma, laser), cyan is the shield only, violet the monster, bone the fighter, rust and grime the small robots.
- The monster is upright on two legs like Godzilla, and big (already doubled once on request).

**Physics**
- Contact must be **general**. Never special-case a tail, wing or attack; one rule handles every meeting.
- The fighter handles contact by itself: it notices incoming limbs and shields or chops.
- A strong slam carries on through a limb and throws it aside. A weak one is knocked off course.
- Cutting pieces off must be very rare.
- Ragdolls must bend naturally.
- How easily someone is pushed depends on facing: front sturdiest, side softer, back softest. Blocking a side makes it as sturdy as the front. Applies to both fighters.
- The weapon does no damage unless the player is actively attacking.

**Feel**
- PoE2 controls: WASD, mouse aim, skills on buttons, right mouse to block. Hovering outlines the monster and attacks lock onto it.
- The player has no health and cannot die. The monster has health (added so there can be killing blows) and respawns on demand.
- A natural block stops only small hits. A block held on purpose and aimed at the blow is much stronger.
- Three weapons: sword and shield, big two-handed mallet, big two-handed laser gun. The gun fires separate Star Wars bolts; loading it gives a thick continuous beam.
- Killing blows: the sword cuts right through with reach far past the blade, the mallet breaks what it hits into pieces, the laser leaves a hole.
- Long natural strides, shield held away from the body, fast and long dodge.
- Holding bash loads it; a full load knocks the monster down.
- Strikes draw back, pause, speed up toward the end, then stop.
- The fighter picks a sideways or downward swing to suit the target. A key overrides it.
- Leap slam is the mallet's only. Sword and shield have shield bash and a forward thrust. The laser gun has no block and no leap slam.
- Hands must not twist wildly in any stroke (the mallet's overhead blow used to).
- Small enemies: slow, character-sized, evil, half-conscious zombie robots.
- A fourth weapon, sticky mines: they stick to enemies, explode, and the shockwave kicks each enemy in the right direction (straight away from the blast).

## Controls

WASD move, mouse aim, 1/2/3/4 or X weapon, left click attack (hold to repeat), right click block (not the gun), Q thrust (sword) or leap slam (mallet), E loaded move (bash, crushing blow, beam) or, with mines, set them all off, F stroke direction (auto, sideways, downward), Space dodge, Shift slow motion, T new monster, R reset, P pause, L fighter look (mature or classic), Tab tuning panel, wheel zoom.

## Where things are

| File | Holds |
|---|---|
| `src/sim.js` | The simulation: settings (`DEFAULTS`), step order, blade cutting (`cutPart`), when the blade is live (`striking`), healing, `sim.log` counters |
| `src/contact.js` | The contact rule: `struck`, `drivenHome` (a committed body's momentum, once per move), `contacts`, `contest` (through, deflected or stopped), and facing (`GIVE`, `giveAt`, `monsterGive`, `fighterGive`) |
| `src/fighter.js` | The fighter: noticing limbs (`foresee`), moves as modes (`stepMoves`), stroke choice (`pickStroke`), aiming at real cubes (`spotOn`), shield, sword arm, falling, pose |
| `src/arms.js` | The weapons (`ARMS`), damage (`HARM`), monster health, bolts, beam, mallet blows, and the three killing blows (`cleave`, `shatter`, `bore`, run by `finishNow`) |
| `src/armsview.js` | Mallet and gun shapes, bolts, beam, and the finishing effects |
| `src/mines.js` | Sticky mines: `lob`, flight and sticking (`stepMines`), `detonate`, and the shockwave (`blast`, `stepWaves`): one push rule for the giant, robots, loose pieces, other mines and the fighter |
| `src/zombies.js` | The small robots: spawning, thinking (`thinkMob`), grabs and swipes (`mobHits`), the knockdown rule (`mobsAfter`, `KNOCK`), ragdoll and getting up, wounds, severed limbs, crawling, deaths (`killMob`), how each weapon reaches them (`bladeMobs`, `poundMobs`, `shotMob`, `quakeMobs`), pose |
| `src/monster.js` | The giant: balance, limbs, attacks (`strike`, `stepMonster`), decisions (`choose`), side guard, getting up |
| `src/gait.js`, `src/ragdoll.js`, `src/voxels.js` | Walking, limp joints, cube shapes |
| `src/view.js`, `src/plasma.js`, `src/sound.js` | Drawing, fire and shield, sound. They only react to events from the simulation |
| `matureGrids` in `src/voxels.js`, `shape` and `bendArm` in `src/view.js` | The fighter's mature look (key L, the default): finer drawing-only shapes and narrower drawn shoulders. The simulation never sees them, so `same` is unchanged |
| `src/main.js`, `src/page.html` | Input, target lock, text lines, panels, freeze on impact; in a shared game, sends input and draws the mirror |
| `src/drive.js` | `Driver`: one player's keys and mouse turned into orders for their fighter. The page and the host both use it, so they decide alike |
| `src/net.js` | A shared game: `encodeState` (host: state to bytes, only what each player lacks, kept in a `Seen`), `readIntent`, and `Mirror` (page: a stand-in for the simulation that the view draws) |
| `tools/host.mjs`, `tools/host-run.mjs` | The host of a shared game: serves the page, runs the one fight, sends it 30 times a second |

Several fighters: `sim.crew` holds `{ i, F, S }` for each. Fighter code works on `this.F` and `this.S`, so the simulation binds each one in turn (`sim.bind(c)`) and ends each step bound to `sim.crew[sim.me]`. The giant and the robots hunt the nearest standing fighter (`foeOf`). Events, bolts, mines and blasts carry `who` or `by`: which fighter they belong to.

`sim.js` runs at 120 steps per second with no graphics, so almost everything can be tested in Node. `fighter.js`, `monster.js` and `contact.js` are object mixins (commas between methods); `sim.js` is a class (no commas).

## Numbers worth knowing

| Want to change | Where |
|---|---|
| Swing timing: draw back, hold, start and peak speed, braking, settle | `DRAW, GATHER, SLOW, FAST, BRAKE, SETTLE` in `src/fighter.js` |
| How much softer side and back are | `GIVE` in `src/contact.js` |
| Monster health | `LIFE` in `src/monster.js`, or the Tab panel |
| Damage per attack | `HARM` in `src/arms.js` |
| How good each block is | `guardPower` and `soak` in `src/contact.js` |
| How fast the monster turns | `TURN` in `src/monster.js` |
| Chance of a side guard | the `0.5` in `choose` in `src/monster.js` |
| Stagger and knockdown | `m.daze` above 0.8 and 1.9 in `stepMonster` |
| Robot toughness, knockdown speed, weight | `ROBOT_LIFE` (9), `KNOCK` (2.4 m/s change in one step), `ROBOT_KG` at the top of `src/zombies.js` |
| Robot look | `robotGrids` in `src/voxels.js` |
| Mine fuse, blast reach, shockwave speed, push, how many at once | `MINE` in `src/mines.js`; damage `HARM.mine` (7) in `src/arms.js`; time between throws, the `0.5` in the `fire` mode in `src/fighter.js` |
| Which skills each weapon has | `skills` in `ARMS` (`src/arms.js`) and `KIT`/`Q` in `src/main.js` |
| How rarely limbs come off | `unit` in `cutPart`, and material toughness in `src/voxels.js` |

## Build, test, look

```
npm run -s build                          makes index.html (about 5 MB, opens with a double-click)
node tools/check.mjs face idle stroke     fight checks without graphics, see below
node tools/play.mjs                       presses the real keys and mouse in the built page
node tools/checks/film-strike.mjs         saves frames to tools/out/shots
node tools/checks/film-arms.mjs           films the three weapons and their killing blows
node tools/checks/film-robots.mjs         close-ups of each weapon against one robot, and the pack
node tools/checks/film-mines.mjs          a mine on a robot, on the giant from behind, and three set off by E in front of a pack
node tools/check.mjs same                 the same seeded fight with each weapon: compare with an earlier run to prove a change altered nothing
node tools/check.mjs duo net netsize      two fighters; a shared game encoded and read back; where its bytes go
node tools/host.mjs                       host a shared game at http://localhost:8080 (build first)
node tools/netplay.mjs                    with a host running: a real page and a bot play together, with screenshots
```

| Check | Answers | Last result |
|---|---|---|
| `face` | How far is the monster pushed from each side? Can you get behind it? | Slam: front 1.2 m, side 2.5, guarded side 1.5, back 4 to 5. Behind it in 2.0 s at 3 m |
| `idle` | Does it get marked when the player isn't attacking? | Zero cubes for standing, running, blocking, dodging, bashing |
| `stroke` | Is the right stroke chosen, and does it land? | Fallen tail: downward; legs and bodies: sideways |
| `arc` | Blade speed through one swing | Draws back, holds near 0, rises 3 to 24 rad/s, stops |
| `hug` | Swings while pressed against the monster | 1.2 per second, full sweeps, no disarms |
| `rate` | Nonstop attacking, 12 one-minute fights | 1 wing lost in 12 minutes, 2.8 knockdowns and 1.75 falls per minute |
| `top` | What knocks the monster down | Nearly all from behind or the side |
| `arms` | How long does each weapon take to kill, and with which ending? | Sword 24 s, mallet 18, gun 31; slam 9 to 79; every kill used the right ending |
| `block` | Same blow against natural, badly aimed and well aimed blocks | Tail, shield: 2.1, 2.6, 0.5. Tail, mallet: 3.5, 2.7, 0.6 |
| `hyper` | Bash by hold time, and ragdoll joints | Knocks down from 0.9 s |
| `hands` | Hand and arm turn per step in every stroke | Worst 20 degrees per step (was up to 177 in the mallet overhead) |
| `thrust` | Does the sword thrust land, and which weapons have which skills? | 12/12 at 3, 4.5 and 6 m; gun has no Q and no block |
| `robots` | Robot kills per minute for each weapon and skill, 6 robots | 16 to 23 a minute for attacks, thrust, slam, beam; bash 5 to 7 (sword) or about 20 (mallet); 0.5 ms a step |
| `mines` | Which way the blast throws things, sticking, chains, E, the fighter's own safety, kill times | Robots thrown within 1 to 3 degrees of straight away from the blast, destroyed within about 1.2 m; giant pushed straight away (0 degrees), down from a mine on a leg or arm, not from one on the tail tip; own mine fells the fighter within 1 m, not at 1.8; giant killed in 20 to 28 s; about 22 robots a minute |
| `same` | Seeded 30 s fight per weapon, printed as numbers | Unchanged by the crew refactor, the Driver and the shared game |
| `duo` | Two fighters, 60 s | Sword and gun: 19 robots killed, 0.57 ms a step; the giant and robots split between the two |
| `net` | Encode every 4 steps, read back into a mirror, compare | No mismatches in parts, places or cubes over six 40 s fights |
| `pack` | Fighter standing still in a pack | Sword reflex blocks nearly every swipe; mallet about 4 falls a minute, gun 6 |

Results vary a little between runs because the fights use random choices. For trials with changed settings, bundle and call directly, because npm on Windows mangles the JSON:

```
npx esbuild tools/trial.mjs --bundle --format=esm --platform=node --outdir=tools/out --out-extension:.js=.mjs --log-level=warning
node tools/out/trial.mjs slam tail '{"force":0.2}'
```

`tools/out` is scratch and can be ignored.

## Traps

- **Screenshots:** a hook on this PC blocks launching Edge, Chrome or puppeteer. Use `tools/page.mjs`, which goes through the shared shot service in `E:/ai3d/tools/edge_service`. It mutes the test page; keep that, the user once heard fights from a hidden window.
- **Opening the game for the user** is done with `powershell -NoProfile -Command "Start-Process 'E:\VoxelClash\index.html'"`. Remind them to close the old tab.
- **Long lines:** many statements share a line, so a `//` comment in the middle disables the rest. That froze the whole game once while all Node checks still passed. Always run `play.mjs` before handing over.
- **Line endings:** some files use CRLF, so multi-line search and replace can silently fail to match.
- `part.world(v)` changes `v` in place.
- Yaw values wrap at ±π. Never clamp an unwrapped angle against a wrapped one; that made swings drag.
- The monster can now die in a check. Pass `life: 99999` to `new Sim` for long measurements.
- Contact speeds must be read from before the physics step (`part.was`). Afterwards the limb has already bounced.
- The shared shot service drops a page after its time limit (`PAGE_MS`, 4 minutes by default).
- In checks, moving the fighter by hand must move the sword too (`sim.S.rb`), then wait about 40 steps.
- `foe: 'none'` makes the monster passive, `foe: 'guard'` makes it only guard its sides.
- The page starts with `mobs: 6` (`PLAY` in `src/main.js`) but `new Sim()` defaults to 0, so old checks are unchanged. Set `__demo.sim.cfg.mobs = 0` before `reset()` in page tests that need a quiet field.
- The gun and the mine launcher are both held at the hip: `hip: true` in `ARMS`. Code that used to ask for the gun asks for `ARMS[arm].hip`.
- **Two fighters:** never keep `this.F` across a call that may bind another fighter; use `sim.bind(c)` and bind back. A part's `fi` says whose it is.
- **Shapes travel by `version`:** any code that changes a part's cubes must bump `part.version` (or call `refresh()`), or a shared game never sends the change and the page never redraws it.
- The `same` baseline lives only in the scratchpad of the session that made it; rerun `same` before a change to get a fresh one.
- Robot parts have `owner: 'Z'` and `p.z`; most giant-only code skips them with `!p.z`. Living robots are burned (`scorchMob`), not bored, by bolts, so bolts do not tunnel through their own holes.

## Latest changes

- Side experiment (18 December 2026): a **mature look** for the fighter, drawing only (key L; default mature). `node tools/check.mjs film-look` (with `LOOK=classic` or `LOOK=mature`) films matched shots. `same` is unchanged. The robots still use the classic fighter shape.
- Newest (18 December 2026): **two players** (Alpha 0.1, step 1). The simulation holds a crew of fighters. `tools/host.mjs` runs the fight in Node and serves the page; each player's page sends input and draws what the host sends. Pieces of a robot that lose cubes to a laser or mine are now redrawn (they kept their old cubes before). Git set up here (local only, no remote).
- Before that, the same day: sticky mines, the fourth weapon (`src/mines.js`, key 4). Robot debris now flies off rust coloured, not violet.
- Before that, the same day: small zombie robots (`src/zombies.js`); Q is now thrust for the sword and leap slam only for the mallet; the gun has no block and no Q; fire, plasma and laser are red with a white core; arms follow smoothly (elbow memory in `knee`, `follow` in `src/math.js`, a fixed wrist lead in over strokes), so the overhead mallet no longer twists the hands. The thrust lines up on the nearest body ahead (`lineUp`), so it no longer passes between the giant's legs.
- Before that: three weapons, blocking levels, monster health and killing blows. Pushing or leaning on a limb that is not attacking no longer counts as being hit; before that, a blocking fighter wore down their own guard and fell over.

Before that:

1. Push distance depends on facing for both fighters. The monster turns slower, guards its open side about half the time, and swings its tail if you stay behind it.
2. The blade is live only during an ordered strike, and is tucked away otherwise. The fighter chops limbs only within a second of an attack order.
3. New strike timing, stepping into the blow, a short freeze on impact, and a downward stroke chosen automatically, with F to override.

## Known limits

- Shared game: about 150 to 230 KB/s to each player (30 messages a second; roughly 120 moving parts at 19 bytes each, plus a 1.4 KB JSON head). Fine on a home network; to cut it, send poses of whole bodies instead of every part, or fewer messages for still debris.
- Shared game: the page draws between the last two messages it has, with no buffer, so a late message shows as a small jump.
- Shared game: an empty player slot still has a fighter standing in the arena. The giant may go for it.
- Shared game: slow motion, freeze on impact, pause and the tuning sliders are off; the host's settings rule.
- A giant limb sometimes falls through the floor about 30 s into a fight with sticky mines (alone, too). Found by `duo`; not fixed.
- Attacks are slower than before (1.2 a second, was 1.8). The user was offered a shorter hold if it feels slow.
- A standing monster's tail tip is nearly impossible to hit: it whips away as the monster turns.
- A fallen forearm is often missed when the body is in the way.
- A normal slam into a raised wing is usually deflected, though it still staggers the monster.
- Standing next to the monster without attacking gets the fighter knocked down about 3 times a minute.
- With sword and shield, a block held 70 degrees the wrong way turns the back to the claw, and a square hit there often knocks the fighter down.
- Mines go off on their fuse or on E only; a mine on the floor is not set off by something walking over it. A mine stuck to cubes that are cut away drops and keeps its fuse.
- The giant's own shove ring (after a hard bash or slam) is pale cyan, which bends the colour rule; it is left off for mine blasts.
- With the sword, the reflex shield blocks nearly all robot swipes, so the pack is mostly a threat to the mallet and gun.
- Robots shatter and fly apart in a big way when the mallet lands; they are lighter than the fighter (80 kg).
- The stroke choice should work with a tall and a short monster together, but only one monster exists, so it is untested.
- The new strike timing covers the fighter only. The monster's claw was not changed.

## Open with the user

- Feedback on the robots, thrust, colours and the mallet hand fix (opened for them on 18 December 2026), and on the sticky mines.
- Git: local repository only. Do not create a remote (GitHub or other) without a yes.
- The game is heading toward a ship ARPG; the design is in the Claude Docs doc "VoxelClash game design" (https://claude.ai/artifact/SGLx1JW2T23S9CU1BsC7Tr). Alpha 0.1 build order is there; step 1 (two players) is done, step 2 is rooms and the systems graph.

## Ideas mentioned, not requested

A "never fall over" switch, more than one giant, more kinds of small enemies. Ask before building any of them.
