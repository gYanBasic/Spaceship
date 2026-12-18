# Voxel Clash: handoff

State as of 18 December 2026. Read this, then `README.md`. The code is about 1,600 long lines in `src/`.

## What it is

A standalone browser demo in `E:\VoxelClash`. It asks: what if a Path of Exile 2 style fight had bodies and weapons that really collide? One player-controlled robot fights one giant and a pack of small zombie robots in an arena.

- It is **separate from `E:\RPG`**. Do not edit the RPG repo for it. That repo's AGENTS.md art and process rules do not apply here.
- **Git:** branch `main`, remote https://github.com/gYanBasic/Spaceship.git. Commit only as gYanBasic <8878604+gYanBasic@users.noreply.github.com>; never use the name CopyyyCattt for anything. Older copies: `backup/2026-12-17-before-weapons/`, `backup/2026-12-18-before-small-robots/`.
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

WASD move, mouse aim, 1/2/3/4 or X weapon, left click attack (hold to repeat), right click block (not the gun), Q thrust (sword) or leap slam (mallet), E loaded move (bash, crushing blow, beam) or, with mines, set them all off, F stroke direction (auto, sideways, downward), O ship systems overlay (in the ship), Space jump (again in the air: booster down), C dodge, G gravity test (100, 50, 20, 0, 150%), K places in turn (ship, deep room, great hall), V the great hall's low camera, middle mouse drag turns the camera, Shift slow motion, T new monster, R reset, P pause, Tab tuning panel, wheel zoom.
- The same day: a **mature look** for the fighter, drawing only (key L; default mature), merged into main. `node tools/check.mjs film-look` (with `LOOK=classic` or `LOOK=mature`) films matched shots. `same` is unchanged. The user prefers it; the robots and the giant are to follow in the same style.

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
| `src/skins.js`, `shape` in `src/view.js` | The robots' and the giant's mature look (key L): drawn bodies tied cube by cube to the simulation's cubes, so cuts and broken pieces keep the look. Robots use the fighter's finer shapes (and `bendArm`); the giant is repainted on its own cubes. Grids carry a `skin` tag (set in `robotFrame` and `monsterGrids`, kept by `extract` and `crop`); a shared game's page recognises untagged grids by frame. Drawing only: `same` is unchanged |
| `src/main.js`, `src/page.html` | Input, target lock, text lines, panels, freeze on impact; in a shared game, sends input and draws the mirror |
| `src/drive.js` | `Driver`: one player's keys and mouse turned into orders for their fighter. The page and the host both use it, so they decide alike |
| `src/net.js` | A shared game: `encodeState` (host: state to bytes, only what each player lacks, kept in a `Seen`), `readIntent`, and `Mirror` (page: a stand-in for the simulation that the view draws) |
| `tools/host.mjs`, `tools/host-run.mjs` | The host of a shared game: serves the page, runs the one fight, sends it 30 times a second |
| `data/rooms.json` | The ship as plain data: area styles, rooms (rect, height, style, spawn spots, `part_of`, `glass`), doors (rooms, spot, width, optional `lock`), machines (id, kind, room, spot, size, facing), props (crate stacks), guard posts. Units and conventions are in its `about` field |
| `src/map.js` | `ShipMap`: walls from a grid (any cell within `wall` m of floor that is not floor or doorway), merged into boxes; `roomAt`, `doorAt`, `route` (doors, Dijkstra, farthest clear waypoint; doors too narrow or locked are skipped unless keys open them), `clear`, `ray`, `free`, `setLocked`. One per game: shut doors are game state |
| `src/deep.js`, `src/deepview.js` | The deep room (`map: 'deep'`, key K): a proof of concept for ground at any height. `deepSolids()` is pure data (pit floor at -24, a 4-lap spiral ramp, the top floor ring, the wall, 9 stepping stones); the simulation turns each into a fixed collider (`buildDeep`), the view draws the same solids and clips everything more than 3.4 m above the fighter's ground. Ground height: `sim.groundAt` / `sim.solidRay`, `F.gy` (ground under the fighter), `F.air` (body height), `F.lift` (= air - gy, what 'airborne' means), `Gait.floor`. Outside the deep room `F.gy` is 0 and nothing changes |
| `src/hall.js`, `src/hallview.js` | The great hall (`map: 'hall'`, key K, `index.html#hall`): a look test after reference #49, the size of a faction's area (480 m across). `hallSolids` (walkable: terrace, a 120 m bridge, balcony, ring round the tower), `hallScene(seed)` (scenery as data: `boxes`, stretched shapes drawn instanced: box, cyl, cone, lens (a hull with two points), drop (one point, round stern), keel (a lens narrowing downwards), prow; and `lathes`, cross-sections turned round an upright axis: the wall and roof in one sweep, the tower with its collars, rings, the ring walkway, railings). Kinds: struct, shade, dark, hull, deck, walk, blade, glass, glow, green. The view draws it with real lighting: ACES tone mapping, a bloom pass, haze that changes with height, a sky gradient, a soft gradient over each piece (darker underneath), satin reflections of the hall itself (a cube camera renders the hall once from above the bridge, blurred by PMREM, as the environment map), far plane 2400; only while the hall is shown. `sim.PLACES` holds the places with ground at any height (deep, hall) |
| `src/machines.js` | Cube shapes of each machine and prop kind (`machineGrid`), coarser cubes than a robot's (`CUBE` 0.18 m) |
| `data/systems.json`, `src/systems.js` | The ship's systems as a graph (pure logic): nodes (reactor, pump, breaker, shields, locks, doors, fabricator, chargers, gravity device...) and links (power, coolant, scrap, gravity, shield). `step`, `damage` (shield soaks, armour stops or blunts; `lastHit`), `repair`, `patch`, `set`, `deliver`, `take`, `snapshot`/`load`, `events`. How it works is in the data's notes |
| `src/ship.js` | The systems inside the fight (ship only): `makeShip`, `stepShip` (steps the graph, events as `sys`, hauler runs, robots out of the fabricator, doors that open when their lock node stops working or the door is broken), `hitMachine`, `strikeMachines` (sword/mallet, one hit per strike), `beamMachine` (summed over 0.25 s), `blastMachines` (mines) |
| `src/overlay.js` | Drawing the systems: each flow lit up along its real conduit with pulses (O), machine status sprites, sparks, shield lattices, door health. Reads `sim.systems`; never steps it |
| `src/conduits.js` | The conduits as plain data: `conduitsFor(map, sys.links())` lays every link once per map (cached) as a real path: cables in trays (power, the gravity line), coolant pipes, the scrap belt; along the foot of the walls, in flush floor channels across floors and doorways, through a wall where there is no door. Each conduit is tied to its link (`key`, `link`) and has `pts` (its middle line, which the overlay follows) and `segs` (straight pieces with a kind and a room, ready to carry health later); `runs` is what gets built, with cables bundled into shared trays. Shield links and door holds have no body. Route hints: an optional `conduits.hints` in `data/rooms.json` |
| `src/conduitview.js` | Drawing the conduits in the rooms (instanced boxes, dimmed with their room). Every look is in `LOOK` (per area style), `FINISH` (tidy or rough) and `MARK` (flow colours on the real thing). Live pipes are frosted with a slow glint, live cables have lit lights, the belt runs while scrap is delivered |
| `src/shipview.js` | Drawing the ship: floors by style (plates, tiles, grates, rough; wear stains; markings), walls as one instanced mesh of boxes with fittings by style (pipes, panels, trays, ribs), glass, door frames, striped locked doors, machines; the cutaway |

The ship (`map: 'ship'`; the default `'arena'` is the old open disc, unchanged): `sim.map` is the `ShipMap` (null in the arena), `sim.machines` maps machine id to `{ id, kind, room, p, size, yaw, box, col }`, `sim.systems` is the `Systems` graph (null in the arena; on the page in a shared game, the mirror's copy is only loaded from the host's snapshot), `sim.roomAt(x, z)`, `sim.route(from, to, r | { r, keys })` gives the next point to walk to, `sim.lock(id)` / `sim.unlock(id)` shut and open a locked door (body added or removed, event `door`). Walls, machines, props and shut doors are fixed boxes in the ground group (`sim.statics` holds their collider handles, which fighter contacts ignore). The giant (`GIANT_R` 1.6 m in `src/monster.js`) and the robots (`MOB_R` 0.45 in `src/zombies.js`) walk by `map.route` when the fighter is not in clear line; the giant does not attack through walls. Robots tagged `z.keys = [...]` are routed through those locked doors (the door does not yet open for them). Guards (`z.guard` = machine id) stand at the map's guard posts, wake only when a fighter comes near, and are not replaced; they spawn only when `mobs` > 0.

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
| Robot look | `robotGrids` in `src/voxels.js` (classic, and what the simulation uses); `robotLook` in `src/skins.js` (mature) |
| Giant look (mature) | `giantLook` in `src/skins.js`; colours `G_*` in `src/voxels.js` |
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
node tools/checks/film-serious.mjs        the robots and the giant in matched mature/classic pairs, whole and cut (ONLY=robot,pack,giant,play,fight,ship)
node tools/checks/film-mines.mjs          a mine on a robot, on the giant from behind, and three set off by E in front of a pack
node tools/check.mjs same                 the same seeded fight with each weapon: compare with an earlier run to prove a change altered nothing
node tools/check.mjs duo net netsize      two fighters; a shared game encoded and read back; where its bytes go
node tools/check.mjs hall                 the great hall: start on the terrace, walk the bridge to the tower, drop onto the balcony
node tools/check.mjs deep                 the deep room: walk the spiral down, step off into the pit, jump down all the stepping stones
node tools/check.mjs rooms                the ship: starts, the giant and robots finding the way, nothing in walls, bolts/beam/mines at walls, locks, mirror, step time (SEED=n)
node tools/checks/film-rooms.mjs          screenshots of each room, the cutaway, the giant at the big door, a locked door shut and open (rooms-*.png)
node tools/check.mjs conduits             where each link's pipe, tray or belt runs; nothing inside machines, nothing above the wall stub, laid the same every time
node tools/checks/film-conduits.mjs       the conduits in each room, with the overlay on, and with the pump broken (shots/conduits/*.png)
node tools/host.mjs                       host a shared game at http://localhost:8080 (build first; MAP=arena for the old disc)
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
| `rooms` | The ship: do the giant and robots find the fighters through the doors, does anything end up in a wall, do walls stop shots, do locks hold? | Giant within 7 m after 3.9 s; first robot from the hold after 27 to 60 s (seeds 1 to 6), all 6 within 120 s; nothing stuck in walls; bolts, beam and mines stop at the wall face; locked door holds and opens; mirror builds the same rooms; step 0.42 ms ship against 0.36 arena (6 robots) |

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
- **Ship map:** the page starts in the ship (`PLAY` in `src/main.js`), checks in the arena (`new Sim()` default). Page tools that need the old setup set `__demo.sim.cfg.map = 'arena'` before `reset()` (`play.mjs` and the film scripts do). A new map object is built at every reset, so never keep a room or door object across a reset; compare by id (the cutaway once broke this way).
- **The giant's tail is about 9 m long** and collides with walls. Giant spawn spots need about 9 m of room behind them, or the tail starts inside a wall and pins the giant in place.
- Walls in `data/rooms.json`: rooms must not overlap and need at least `wall` (1 m) between them; a door must lie within both rooms' shared edge. `ShipMap` throws on a bad door. Floor heights other than 0 are not supported yet (warned).
- Robot parts have `owner: 'Z'` and `p.z`; most giant-only code skips them with `!p.z`. Living robots are burned (`scorchMob`), not bored, by bolts, so bolts do not tunnel through their own holes.

## Latest changes

- Newest (18 December 2026): **the great hall, pass 5: structure and floors**. The user: the room had no geometric sense, things floating in mid-air; in #49 structures are attached to the outer wall with only thin bridges towards the middle; floors need much more detail, thin, elegant and intricate; the fighter looked too detailed for the room. So: stacks of hulls grow out of the wall on braces with a spine behind them, thin bridges run from some to landings on the tower, the tower stands on a stepped district with pylons up to the bridge, rings hang on spokes, and the terrace is the end of a walkable pier out of the wall (new solid `pier`). Floors carry fine inlays (a channel with a thread of light, polished lines, edge bands with small lights, joints, inset plates; a round emblem on the terrace); big surfaces carry faint plating in one direction only (`PLATE` in `hallview.js`). The design doc now says large environment forms are smooth with sharp edges and the cube look stays for robots and small things.
- Before that: **the great hall, pass 4: smooth**. The user: the robot looks more like #49 than the room; the room is far too blocky, railings included, no smoothness, and everything criss-crossed (the panel grid and the tiles); #49 also has matte reflections. So the big forms are smooth now (curved pointed hulls, a turned tower and wall, round rings and rails), the grid and tiles are gone (a soft gradient instead), and satin surfaces mirror the hall itself. The voxel style stays for robots and small things. `same` identical; frame median 16.7 ms in the hall.
- Before that: **the great hall, pass 3**, after the user's notes (too grey and white, too boxy, not sharp; big distant shapes need floors; #49 mixes blocky masses with thin sharp semi-reflective plates; turn the camera with the middle mouse button): cut shapes (wedge, prow, spike), multi-deck dark hulls, polished blades, glass arcs, panelling in the shader, a darker palette with khaki decks, height haze; middle mouse drag turns the camera anywhere. Still open: the fighter is toon-shaded under real lighting; no railings (a fall needs R). Frame median 16.7 ms in the hall; `same` identical.
- Before that, the same day: **the great hall**, the first test of the new visual direction (real lighting: glow, haze, light shafts; cubes at three sizes; detail by distance) after reference #49, which the user chose as the general direction; it is sized like a whole faction's area. Key K cycles ship, deep room, great hall; V gives a low camera there. Rendering changes apply only in the hall; the ship and arena draw as before. Frame median 16.7 ms in the hall. `same` identical. The references are numbered #1 to #62 in `ref/ships/INDEX.md` (git-ignored) and the artifact page; decisions are in the design doc's Visual language section.
- Before that, the same day: **the deep room** (key K), a proof of concept for ground at any height, asked for by the user: a round hall 30 m across around a pit 24 m deep, a ramp spiralling 4 laps down between pit and wall, and 9 stepping stones down the pit, each a 2.4 m jump below the last. The fighter's ground is now a height (`F.gy`, `F.lift`, `Gait.floor`); bolts, beam and mines use `sim.solidRay` there; the view cuts away whatever is more than 3.4 m above the fighter and the mouse plane follows its ground. `deep` check: the spiral is walked down in about 45 s, a step into the pit lands standing, all stones reached by jumping (aiming a jump matters: air steering is only 9 m/s², so jump at about speed x 0.7 m from the stone's centre). `same` identical.
- The same day: **conduits**. The ship's flows run through real things in the rooms: power cables in trays with a small light on each cable, coolant pipes on brackets with flanges, the scrap conveyor in a floor slot, covered channels across floors and doorways. Tidy in engineering and production, rough and patched in maintenance and storage. Live pipes are faintly frosted with a slow glint, dead cables go dark, the belt moves while scrap arrives. O now lights up these same conduits (one shared layout, `src/conduits.js`). Drawing only: `same`, `rooms` and `systems` unchanged.
- Before that, the same day: **jumping and gravity strength.** Space jumps (about 1.1 m at normal gravity; steerable in the air); Space again in the air fires a booster down once (weak gravity cannot strand you); dodge moved to C (Ctrl+W would close the tab). `cfg.gravity` (arena) or the engine throttle's strength (ship) sets world gravity through `sim.pull()`; the giant's legs and mine flight read `sim.gNow`. Rooms now have ceilings (colliders only; the giant passes through them); the arena gets a roof at 12 m the first time gravity drops. `node tools/check.mjs gravity` measures jumps at each strength and 20 s fights at 50, 20, 0 and 150%. At 100% the arena is unchanged (`same` identical).
- The same day: **robots and giant in the mature look** (key L, drawing only). The robots are the fighter's mature frame, rusted and decayed; the giant is a dark war machine with violet optics, vents and markings. Cut, melted and broken pieces keep the look. `node tools/checks/film-serious.mjs` films matched mature/classic pairs (`tools/out/shots/serious`). `same` is unchanged. New drawing-only materials 33 to 46 (`R_*` robots, `G_*` giant) in `src/voxels.js`; the shader has two new light kinds (`LIT` own colour, `FLICK` failing) beside the fighter's seam `GLOW`.
- Before that, the same day: **the ship's systems in play** (Alpha 0.1, step 2, second half). Weapons hit machines and locked doors through shields and armour (`machine` events, text lines); no access cards: the reactor chamber door is held by `lock_chamber` (on the breaker's power, under the reactor shield), the gravity cage door by the breaker, and both doors can be forced; robots in the ship come out of the fabricator, which haulers feed from the scrap pile while the hold's charger has power; the systems snapshot reaches the second player; O shows the flow overlay with a legend; rooms go dark when shed, machines show health and shields. Checks: `systems`, `rooms` (doors, weapons on machines, fabricator, mirror), `film-overlay`.
- Before that, the same day: **rooms** (Alpha 0.1, step 2, first half). `map: 'ship'` loads `data/rooms.json`: fabrication bay (players start here), reactor room with a glass-walled reactor core and a locked coolant and power chamber (pump, breaker), the shaft with a locked gravity cage, the cargo hold (robots, crates, scrap). Unbreakable walls; the giant and robots route through doors; bolts, beam and mines stop at walls (mines stick to them) and walls shelter things from a blast; a cutaway lowers walls between the camera and the fighter; each area has its own style (engineering, production, maintenance, storage) kept as data. The page and the shared game use the ship; the arena stays the default for checks and is byte-for-byte unchanged (`same`).
- The same day: a **mature look** for the fighter, drawing only (key L; default mature), merged into main. `node tools/check.mjs film-look` (with `LOOK=classic` or `LOOK=mature`) films matched shots. `same` is unchanged. The user prefers it; the robots and the giant are to follow in the same style.
- Newest (18 December 2026): **two players** (Alpha 0.1, step 1). The simulation holds a crew of fighters. `tools/host.mjs` runs the fight in Node and serves the page; each player's page sends input and draws what the host sends. Pieces of a robot that lose cubes to a laser or mine are now redrawn (they kept their old cubes before). Git set up here (local only, no remote).
- Before that, the same day: sticky mines, the fourth weapon (`src/mines.js`, key 4). Robot debris now flies off rust coloured, not violet.
- Before that, the same day: small zombie robots (`src/zombies.js`); Q is now thrust for the sword and leap slam only for the mallet; the gun has no block and no Q; fire, plasma and laser are red with a white core; arms follow smoothly (elbow memory in `knee`, `follow` in `src/math.js`, a fixed wrist lead in over strokes), so the overhead mallet no longer twists the hands. The thrust lines up on the nearest body ahead (`lineUp`), so it no longer passes between the giant's legs.
- Before that: three weapons, blocking levels, monster health and killing blows. Pushing or leaning on a limb that is not attacking no longer counts as being hit; before that, a blocking fighter wore down their own guard and fell over.

Before that:

1. Push distance depends on facing for both fighters. The monster turns slower, guards its open side about half the time, and swings its tail if you stay behind it.
2. The blade is live only during an ordered strike, and is tucked away otherwise. The fighter chops limbs only within a second of an attack order.
3. New strike timing, stepping into the blow, a short freeze on impact, and a downward stroke chosen automatically, with F to override.

## Known limits

- Ship: the ship does not respond to damage yet (no repair robots, stopgaps or escalating defenders; `patch` exists but nothing calls it in play). The giant does not hit machines. Forcing the chamber door alone takes about 37 mallet slams, on purpose; tune in data/systems.json.
- Ship: a keyed robot is routed through a shut door without it opening.
- Overlay: overlay lines draw over bodies (no depth test).
- Conduits are drawing only: no colliders, nothing breaks them yet (the data is shaped for it: `segs` per conduit). They all stay below the cutaway's 0.45 m wall stub, so the cutaway never hides one; higher wall runs or overhead trays would need the cutaway to sink them too.
- Deep room: no robots or giant (robots and the giant still assume ground at y = 0); no fall damage; the room is plain (no style yet).
- Ship: everything is on one floor level (y = 0); the shaft is only drawn tall. Start spots all face north (other facings are stored but not used).
- Ship: the giant's arms and wings do not collide with walls (they never collided with the floor either), so a claw can reach a little way into a wall. Its tail does collide.
- Ship: the giant waits short of doors narrower than 4.2 m (the shaft doors are 3 m), so it stays in the reactor room and the bay. It could still squeeze through one if pushed.
- Ship: guards are ordinary robots at a post; they wake when a fighter is near and then hunt like any robot. Real guard behaviour comes later.
- Ship: a mine's blast is blocked by a wall only on the straight line from blast to target (good enough at 3.4 m).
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
- The game is heading toward a ship ARPG; the design is in the Claude Docs doc "VoxelClash game design" (https://claude.ai/artifact/SGLx1JW2T23S9CU1BsC7Tr). Alpha 0.1 build order is there; step 1 (two players) is done, step 2 (rooms, systems graph, overlay) is done.

## Ideas mentioned, not requested

A "never fall over" switch, more than one giant, more kinds of small enemies. Ask before building any of them.
