# Concept art index

Concepts are filed by where they belong in the ship: `concepts/out/<section>/<sub-section>/<round>/` (for example `out/engineering/storage/r07-ground/`), with the script that made the round at `concepts/<section>/<sub-section>/<round>.mjs` and its board, where you mark images, at `out/<...>/board.html` inside the round's folder. `section/` holds rounds about a whole section. Older sets made before this (ship exterior, technologies, weapons, body, hull) still sit flat: `concepts/out/<set>/`, script `concepts/<set>.mjs`, board `concepts/board-<set>.html`. Each image has its `.json` prompt and its `.log` beside it. Images and boards are git-ignored; this index and the scripts are kept in git, so any round can be regenerated: `node concepts/codex.mjs --set <path>`, then `node concepts/board.mjs --set <path>` (path without `.mjs`, e.g. `engineering/storage/r07-ground`).

Robot reference for every image: `concepts/ref/robot.png` (the white player robot). Mood-board references are in `concepts/ref/ships/` and `ref/`.

## Ship interior: technologies and look (2026-12-18/19)

| Folder | Script | What | Verdict |
|---|---|---|---|
| `out/v1/` | `concepts.mjs` (an earlier version) | First pass at the ship's technologies, 20 images | Superseded: too pinkish grey |
| `out/v2/` | `concepts.mjs` (an earlier version) | Second pass, 20 images | Superseded |
| `out/tech/` | `concepts.mjs` (board: `board.html`) | The ship's technologies in place, 22 images: decks, plasma, relief, tension, datacentre, droplet radiators, beams, maglev, powder, bow shield, nano-hull, coin tube, transit, sleds, ring, flywheel, couriers, coolant, embassy, gravity, swarm, assembly | The current tech set |
| `out/weapons/` | `weapons.mjs` | 6 weapon concepts | Weapons decided |

## Engineering (the first section): `out/engineering/`

Rounds 1–3 and the early pattern try are about the whole section (`section/`); rounds 4–10 are Storage (`storage/`, the energy-storage sub-section). Round 4 also holds a drive-feed redo.

| Folder | Script | What | Verdict |
|---|---|---|---|
| `section/r01-kits` 01–11 | `r01-kits.mjs` | Style, materials, machine and infrastructure kits, states, build order, disarray, game camera, robot and machine family, networks, substation | All kept |
| `section/r01-kits` 12–14 | `r01-kits.mjs` | Components, assembly, joints | Kept (machines built from components) |
| `section/r01-kits` 15–18 | `r01-kits.mjs` | Floors, walls, overhead, surfaces at the game camera | Board approved; drop the crane hook; the surfaces-gamecam flywheels look like stone |
| `section/r01-kits` 19–20 (+ `sheet-vert.jpg`) | `r01-kits.mjs` | Getting-up pieces: grip channels, pulse plates, gravity lifts, carriers, ramps, gravity curves, and the robots' fixes | Approved (ignore the rust) |
| `section/r02-areas` | `r02-areas.mjs` | Areas, not rooms: cutaway of the whole section, long hall, fighting on a giant machine, shaft with cargo, robot settlement, four sub-sections, miniboss chamber, core, shortcuts | Cutaway liked but not grand enough; too much orange; the core reads as a warship part |
| `section/r03-complexes` | `r03-complexes.mjs` | Each sub-section as a massive machine complex: power, storage, drive feed, cooling | Direction for the four complexes; drive feed was too orange (redone in eng4) |
| `storage/r04-towers` | `r04-towers.mjs` | Storage: fighting on the towers, one tower taken apart, deep chamber with miniboss; drive feed redone in cyan | "Looks cool but too uniform" |
| `storage/r05-variety` | `r05-variety.mjs` | Storage variety: tower types, support machines, states; a mixed scene at the game camera | Variety target. Look only: the spiral ramps are too narrow and the climbs need a purpose (the generator rules decide) |
| `storage/r06-purpose` | `r06-purpose.mjs` | Storage designed from its purpose (flywheel energy storage, space-packed): whole complex in section, the way in over the blocked lane, a tower in its containment well, the crane deck, the bus gallery wall, the low road through the wreck, the spare-rotor bay (miniboss) | User: only 07 (rotor bay) works; the rest fail at structures that flow like terrain and make sense to fight on (machines fill the frame, walkways are thin strips hung on them). Also human chairs. (My note "too warm/orange, Storage's key is cold blue" was wrong: the doc gives Engineering hot amber and orange; see r12.) 07 is the reference for eng7 |
| `storage/r07-ground` | `r07-ground.mjs` | Storage as fighting ground (ground first, 07 as reference; wrongly in a cold blue key, see r12): entry over the blocked lane up tower plinths, terraced tower forest, well as amphitheatre, crane deck with heights, bus wall as stepped galleries, undercroft hall, two rare rolls where a machine is the level (lying flywheel, giant tower) | User: "much better" - the direction for Storage layout v2. Mine: ground-first worked, cold key right; 02 (curved ridge, ramps, curved rail) and 07 (lying flywheel) strongest; stairs still plain straight flights, 01/05 terrace edges squarish, 04/06 floors a bit empty |
| `storage/r08-vertical` | `r08-vertical.mjs` | Storage vertical halls (user: no intense verticality in eng7): crane hall fought on five heights, wall runs over wall machines, platforms hung from the crane rails, mesas between towers, looking down through the levels, the bay with rack terraces | Pending the user's verdict. Mine: real verticality now, 4-5 levels fought at once; 01 (crane hall), 03 (hung platforms loop) and 02 (run through the switchgear) strongest; platforms still chamfered slabs, stairs still straight flights; 05's foreground robot too big. 05 recovered from Codex's cache after E: filled |
| `storage/r09-storyboard` | `r09-storyboard.mjs` | Storyboard of Storage layout v2 (the user judges pictures, not schematics): overview cutaway, then breach, terraces, low road, heart, galleries, crane hall, switch, rotor platform, boss | Pending the user's verdict. Mine: 01, 06, 07 match the layout closely; the overview reads the layout but flattens the crane hall (not tall enough) and shows the bay poorly |
| `storage/r10-patterns` | `r10-patterns.mjs` | Storage pattern catalogue (user: tons of variety with coolness; their giant-machine hall is an example, not a spec): journeys (colossus hall arrival and climb, down a giant containment well, crossing on a fallen rotor), vistas (reveal through the wall, under the moving crane), passages (through the rotor stack, around a blockage, the power-trunk run), contraptions to move later (rotor turntable, lifter line, transporter on the viaduct), architecture (switchgear cliff, ledges round the drum) | User marks: liked 5 (reveal), 6 (crane overhead), 11 (lifter line), 12 (transporter); 3 (well) nice but wasted space, room for many more walkway levels; 4 (fallen rotor) very interesting, needs walkable discs (local gravity); 1 tower must be much wider and the boss arena much bigger; 2 stairs on the right lead nowhere; 7, 8, 9, 13, 14 too much separation between walkways and the cool machines, and wasted space: fight on, inside and between the machines; 10 needs walkable levels above. Redone in r11 |
| `storage/r11-integrated` | `r11-integrated.mjs` | The r10 patterns redone after the user's marks: machines are the ground (fight on, inside, between them), many more walkable levels, every path leads somewhere, gravity strips on curved surfaces. Colossus arrival (120 m tower), the crown boss arena (new), colossus climb, well descent, inside the rotor stack, bypass through the machines, trunks woven through the towers, turntable hall with levels, switchgear fought through, round and into the drum | User marks: good overall - the direction. 2 (crown arena), 6 (bypass through machines), 8 (turntable hall) good/nice; 3 (climb) cool, some construction issues; 1 good but the tower itself is boring; 4 (well) a bit samey; 5 (rotor interior) construction issues and stairs to nowhere ("our rules can" fix that); 7 (trunks) good, a bit boring; 9 messy but liked the passages through the battery (switchgear) rooms; 10 walkways too narrow |
| `storage/r12-engineering-look` | `r12-engineering-look.mjs` | The liked pictures (all of r11; r10's 4, 5, 6, 11, 12) repainted in Engineering's look from the design doc: gunmetal, heat-blackened steel, copper; hot amber and orange from the machines, harsh white work lamps, smoky haze; cyan only on the boss's shield. Rounds 7-11 were wrongly cold blue (taken from Storage's blueprint marker colour); the user: "none of this looks like storage.. its blue wasnt engineering orange kinda?" | Pending the user's look. Mine: the repaint kept every structure and reads as Engineering (amber-orange bands and conduits, white work lamps, smoky haze, gunmetal); cyan only on the shield. The colour target for the trunks sketch |
| `section/r10-patterns-early` | `r10-patterns-early.mjs` | First try at the pattern catalogue with other Engineering machines (fusion stack colossus, coolant shaft, conduit chasm, reveal onto the fusion torus); stopped after 6 when the user said to focus on Storage. Its 6 (under the giant) was Storage and is reused in `storage/r10-patterns` | Not judged; for later sub-sections |

## Ship exterior (2026-12-19)

| Folder | Script | What | Verdict |
|---|---|---|---|
| `out/ship/` | `ship.mjs` | Dark horizontal monoliths | Rooms-from-masses idea useful |
| `out/tower/` | `tower.mjs` | Upright pale towers | 1 and 2 dropped; 3 has a nice exterior |
| `out/tower2/` | `tower2.mjs` | Round 3, seven free forms (henge, twin, twist, branch, nave, sprawl, offset) | 6 (sprawl) and 7 (offset) liked; the droplet "engines" and the "housing project" look were disliked |
| (none) | `tower3.mjs` | Round 4 | Thrown away by the user; images deleted |
| `out/hull/` | `hull.mjs` | Three exterior looks: pale, dark, two-tone | Look B (dark) chosen |
| `out/hull2/` | `hull2.mjs` | Look B in detail: hero close-up, 12-piece exterior kit, 4 parts in 3 states | Approved; SOLUS red only as thin accents; centuries show as adaptations, never rust |

## Game captures (not concepts)

`out/captures/` holds screenshots and strips taken from the game: blueprint views, room lab, grey-box, climbing, the run before and after, strikes before and after, flywheel seeds. `captures/climb-shots/` and `captures/blueprint/` hold raw frames.
