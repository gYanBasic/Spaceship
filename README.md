# Voxel Clash

Open `index.html` with a double-click. One fighter, one giant and a pack of small zombie robots, and every meeting between them is worked out by physics.

| Input | Action |
|---|---|
| WASD | move |
| Mouse | aim |
| 1, 2, 3, 4, or X for the next | sword and shield, two-handed mallet, two-handed laser gun, sticky mine launcher |
| Left click | sword, mallet, laser bolts, or throw a sticky mine; hold to keep going |
| Right click, held | block toward the cursor (sword and mallet only) |
| Q | sword: thrust forward; mallet: leap slam; the gun and mines have none |
| E, hold to load | shield bash, crushing blow, or laser beam; with mines, E sets off every mine at once |
| F | sword and mallet direction: automatic, always sideways, always downward |
| Space | jump; Space again in the air: a short booster back down |
| C | dodge |
| G | gravity test: 100%, 50%, 20%, none, 150% (in the ship it moves the engine throttle, and the field follows) |
| K | places, in turn: the ship, the deep room (a pit 24 m deep, a spiral ramp, stepping stones), the great hall (the look test after reference #49) |
| V | in the great hall: a low camera behind the fighter; the mouse looks around. The wheel zooms far out there |
| Middle mouse drag | turns the camera round the fighter |
| Shift | slow motion |
| T | new monster, any time |
| L | how everything is drawn: mature (the default; a finer, adult fighter, worn robots, the giant as a war machine) or classic |
| Tab / R / P | tune / reset / pause |

## The ship

The page opens in the ship. You start in the fabrication bay with the giant in the reactor room to the north; small robots doze in the cargo hold to the south-east and wander in through the shaft. Walls cannot be broken; shots, beams and mines stop at them. Walls between the camera and your fighter sink to low stubs so the fight stays in view. The reactor sits behind glass, the pump and breaker in a chamber behind a locked door with guards in front of it, and the gravity device in a locked cage off the shaft. Each kind of area has its own look: engineering is dark and industrial, the production bay clean and marked out, the shaft grated and bare, the cargo hold worn and dirty. Power, coolant and scrap run through real things you can follow from machine to machine: cables in trays with a small light on each live cable, coolant pipes that frost over while coolant moves, and a conveyor from the scrap pile to the fabricator that runs while scrap arrives. They hug the walls and cross floors and doorways in flush covered channels; O lights them up.

The layout is plain data in `data/rooms.json` (rooms, doors, locks, machines, props, guard posts and the area styles). The old open arena is still there: `__demo.sim.cfg.map = 'arena'` then R in the page's console, or `MAP=arena node tools/host.mjs`; every check uses it by default.

## Two players

Build the page (`npm run -s build`), then start the host: `node tools/host.mjs`. Each player opens http://localhost:8080 (from another PC on the network, use this PC's address instead of localhost). The host runs the fight; each page only shows it and sends its player's keys and mouse. Weapon, F, T and R work per player or for everyone; slow motion, pause and tuning are off.

The fighter has no health and cannot die. It can be knocked down or lose its sword, and gets both back by itself.

The giant does have health, shown at the top. The last blow depends on the weapon: the sword cuts clean through, far past the tip of the blade; the mallet breaks what it hits into pieces; the laser burns a hole right through.

Fire, plasma and laser are red with a white-hot core. Cyan is only the shield.

## The mature look

L switches between two ways of drawing the same fight. Both move and fight exactly alike; only the picture differs.

- **Mature** (default): cubes a third the size, a smaller head with a narrow sensor line for an eye, shoulders drawn closer in, limbs that taper, pale plates over a dark frame, and a few thin lines of light along the seams. The shapes are `matureGrids` in `src/voxels.js`. The simulation's shoulder joints are wider than an adult's, so the view draws each shoulder nearer the middle and bends the arm again to the same hand (`bendArm` in `src/view.js`).
- **The small robots** are the same mature frame, left to rot: rusted plates, some missing over the bare frame, dead seams with a stretch that still flickers, a cracked visor with what is left of a sensor line. Each robot's own rot (its missing cubes and exposed wiring) shows through, so no two look alike.
- **The giant** is a heavy war machine on the same skeleton: dark armour over a darker chassis, steel rams down its limbs, steel fingers for claws, louvred vanes for wings, an armoured boom for a tail. Violet stays its colour: its optics, the vents along its back and a few markings.
- Robots and the giant keep the look when cut, melted, holed or broken: every drawn cube stands on one of the simulation's cubes and goes when that cube goes (`src/skins.js`). The fighter's finer body still falls back to classic for a part that has lost cubes.
- **Classic**: the simulation's own cubes.

## Sticky mines

Key 4. Left click lobs a mine at whatever is under the cursor; it sticks to the first thing it touches (the giant, a robot, a loose piece or the floor), blinks faster and faster, and goes off 1.4 s later. E sets off every mine at once, even ones still in the air. Up to six can wait at a time; a seventh sets off the oldest. A blast sets off other mines near it.

The blast is a shockwave that runs outward about 3.4 m. Whatever it reaches is thrown straight away from the blast, harder the nearer it was: robots go flying (and come apart within about a metre), loose pieces scatter, and the giant is shoved by how near the blast came to its body and legs, softer from the front and harder from the side or behind, like every other push. A mine on the tail tip whips the tail; one at its feet can knock it over. Your own mine knocks you down within about a metre. The numbers are `MINE` at the top of `src/mines.js`.

## Small robots

Rusty, hunched robots the fighter's size, half awake. They doze until you come near, then shuffle at you, swipe and try to grab hold. A grab slows you down; three holding on at once drag you to the ground. Anything that hits one hard enough knocks it over (the giant too), and it gets up again if it is not finished. A cut through the head kills; a cut through a limb takes it off, and a robot with no leg crawls. The sword cuts them apart, the mallet smashes them, a thrust or the laser goes right through. The fallen are replaced one at a time. How many: `Small robots` in the Tab panel (0 to 16, page default 6); the code is `src/zombies.js`.

## Blocking

The fighter covers itself without being told, but that only stops small hits; a full swing knocks the shield aside. Holding right click blocks harder, and pointing it at the incoming blow stops nearly all of it and the limb behind it. Holding it the wrong way is barely better than nothing and can leave the back open. The mallet and gun block a little less well than the shield, and hardly at all by reflex (`guardPower` in `src/contact.js`).

## How contact works

`src/contact.js` holds the one rule, and it does not know which limb or which attack is involved. The physics engine works out the push between two things that touch. Each side then takes that push according to its own weight. A committed move has a course and a limited thrust holding it there: if the hit leaves it near that course it carries on through, and if not it is stopped or knocked aside.

**Where the push comes from matters.** Both fighters are sturdiest from the front, softer from the side and softest from behind (`GIVE` in `src/contact.js`: 1, 1.3, 1.9). Blocking a side makes it as sturdy as the front. The giant turns slowly enough to be outrun at close range, and about half the time it raises an arm and a wing against an attack from the side.

**The sword only bites during a strike the player ordered** (`striking` in `src/sim.js`). At other times the fighter keeps it tucked clear of the monster.

**Strikes** draw back, hold for a beat, speed up into the target and stop just past it (constants at the top of `src/fighter.js`). `pickStroke` chooses sideways or downward from the height and direction of the part being aimed at.

A blade is never stopped by the monster. It pushes cubes aside, loses a little speed for each, and the body closes the gash again within a second (`cutPart` and `heal` in `src/sim.js`). Attacking from too close makes the fighter step back as part of the swing (`roomAhead` in `src/fighter.js`).

## Changing it

- `npm run build` packs `src/` into `index.html`
- `npm run trial -- slam tail '{"force":0.2}'` plays 20 varied fights without graphics and counts the outcomes
- `node tools/shots.mjs` and `node tools/play.mjs` save frames and press the real controls (through this PC's shot service)
