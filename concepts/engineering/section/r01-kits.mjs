// Engineering pilot: the concept art the generator and the renderer need for one
// ship section, not only finished scenes. Same shape as concepts.mjs entries;
// `section` names the look, `refs` adds reference images (paths under concepts/).

const SHEET = 'A clean presentation sheet on a plain dark neutral background, items evenly spaced in a grid, each lit the same way, seen from a three-quarter view from above. No text, no labels, no numbers.';

const M = {
  gunmetal: 'Gunmetal alloy plate: dark, satin, machined edges, stepped panel insets',
  blackened: 'Heat-blackened steel: dark with blue-bronze heat tint',
  copper: 'Copper busbars and copper windings: warm, polished where touched',
  ceramic: 'Ceramic heat tiles: matte off-white to grey, hexagon-free square tiling',
  glass: 'Sapphire gauge glass with liquid-metal coolant glowing faintly inside',
  lagging: 'Aerogel lagging: pale, soft blankets strapped around pipes',
  torch: 'Torch-cut salvaged plate, bolted and welded on',
  foam: 'Sealant foam patches',
};

export const concepts = [
  {
    id: 'style', section: 'engineering', title: 'Engineering style sheet',
    place: 'The section\'s look on one page: what any engineering space must match.',
    view: `${SHEET} One wide key image of a typical engineering hall fills the top two thirds; along the bottom, a row of square swatches showing the section's palette (gunmetal, blackened steel, copper, ceramic, amber light, white work light), a sample of its smoky amber haze, a strip of its abstract block-code markings, and small silhouettes of its typical forms (heavy housings, thick pipes, busbars, catwalks).`,
    brief: 'The key image shows the engineering look: heavy, hot and loud, with hot amber and orange light from equipment, harsh white work lamps, copper parts, smoky haze, and robots at work.',
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.ceramic], adapted: [M.torch], decay: ['Soot', 'Heat scorch', 'Oily grime'] },
  },
  {
    id: 'materials', section: 'engineering', title: 'Engineering material sheet',
    place: 'Each engineering material as a sample panel at robot scale, in its three states.',
    view: `${SHEET} A grid of square material sample panels, each about one robot tall, 6 rows by 3 columns. Rows, top to bottom: gunmetal alloy plate; heat-blackened steel; copper busbars and windings; ceramic heat tiles; sapphire gauge glass with liquid-metal coolant; aerogel-lagged pipe. Columns, left to right: original (new, clean, crisp); decayed (centuries of soot, scorch, pitting, grime, coolant crust; never rust on good alloy); adapted (patched by robots with torch-cut plate, welds, clamps, sealant foam). One small robot stands beside the grid for scale.`,
    brief: 'The purpose is to define exactly how each material looks so the game renderer can match it. Materials must read as engineered: metal is metal, ceramic is ceramic, glass is glass. No wood, no stone.',
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.ceramic, M.glass, M.lagging], adapted: [M.torch, M.foam, 'Welds and clamps'], decay: ['Soot', 'Scorch', 'Pitting', 'Grime', 'Coolant crust'] },
  },
  {
    id: 'kit-machines', section: 'engineering', title: 'Part kit: engineering machines',
    place: 'The main machines the generator places first, each with a job.',
    view: `${SHEET} Seven machines, each isolated and shown whole, each with one robot beside it for scale: a flywheel housing (a huge sealed disc housing, its spinning rim visible only through a glowing slot, with an inspection gallery); a coolant pump (a sealed, machined body with thick inlet and outlet flanges and an integrated drive); a heat exchanger (stacked plates with coolant headers); a droplet radiator emitter head and its collector trough; a power-beam emitter turret; a beam receiver panel; a switchgear bank of sealed breaker modules with light-bar status strips.`,
    brief: 'Each machine shows clearly where its connections are: power inlets, coolant flanges, data ports, mounting feet, access hatches, because the generator connects parts by these. Elegant heavy forms with gentle voxel detail.',
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.ceramic, M.glass], adapted: [], decay: [] },
  },
  {
    id: 'kit-infra', section: 'engineering', title: 'Part kit: engineering infrastructure',
    place: 'The connecting parts that serve the machines: what the generator places second and third.',
    view: `${SHEET} Infrastructure pieces, isolated, each with a small robot for scale: a power trunk of copper busbars in an open tray; a coolant main pipe with a sapphire sight window, sealed valve modules and flanges; a cable tray with bundles; floor types (open grating over a pipe trench, heavy checker-free solid plate, a removable hatch); a railing and a catwalk section; three lamp types (an integrated amber light strip, a flush white work lamp, a light-network relay ring); a wall panel with access hatches; a structural column with brackets.`,
    brief: 'Pieces are modular in function but must combine into composed, asymmetric spaces, so each shows its joining ends and mounting points.',
    materials: { original: [M.gunmetal, M.copper, M.glass, M.lagging], adapted: [], decay: [] },
  },
  {
    id: 'states', section: 'engineering', title: 'One part in three states',
    place: 'A coolant pump station as original, decayed and adapted: the rule for states.',
    view: `${SHEET} Three panels side by side showing the same coolant pump station from the same angle: left, original (new, clean, all lights working); middle, decayed after centuries (soot, scorch, coolant crust, dead lamps, one cracked light-bar, dust); right, adapted by robots (a bypass pipe of salvaged pipe, torch-cut patch plates, clamps, sealant foam, a bolted catwalk to reach the valve, a hand-placed lamp). One robot in each panel.`,
    brief: 'The original design must still read beneath decay and adaptation; adaptations are thinner, rougher and bracketed on.',
    materials: { original: [M.gunmetal, M.copper, M.glass, M.lagging], adapted: [M.torch, M.foam, 'Salvaged bypass pipe', 'Bolted catwalk'], decay: ['Soot', 'Scorch', 'Coolant crust', 'Dead lamps'] },
  },
  {
    id: 'buildorder', section: 'engineering', title: 'How an engineering hall is built',
    place: 'One flywheel hall built up in the generator\'s order, step by step.',
    view: `${SHEET} Six panels in two rows showing the same hall from the same high three-quarter angle, each adding a layer: 1, the empty shell and its structural frames; 2, the main machine, a bank of two flywheel housings; 3, the parts that serve it: power trunk, coolant loop, inspection gallery, placed where their jobs put them; 4, floors, catwalks, lights and block-code markings; 5, centuries of decay: soot, dead lamps, a cracked housing, debris; 6, the robots' adaptations: bolted catwalks, a bypass, patch plates, a small settled corner with warm lamps.`,
    brief: 'This shows the rules the world generator follows: systems first, then serving parts, then structure, then history.',
    materials: { original: [M.gunmetal, M.blackened, M.copper], adapted: [M.torch, M.foam], decay: ['Soot', 'Debris', 'Dead lamps'] },
  },
  {
    id: 'disarray', section: 'engineering', title: 'Disarray ladder',
    place: 'The same engineering hall kept, worn and in ruins: disarray is uneven across the ship.',
    view: `${SHEET} Three panels side by side, the same coolant hall from the same high three-quarter angle: left, kept (maintained by robots, most lamps working, patched but orderly); middle, worn (shabby, half the lamps dead, leaks, clutter, improvised fixes everywhere); right, ruin (collapsed catwalk, a burst pipe, dark except for fires and one emergency lamp, debris, a wrecked robot).`,
    brief: 'Disarray depends on who holds a section, its power and matter, its distance from a working fabricator, and what happened there.',
    materials: { original: [M.gunmetal, M.copper, M.lagging], adapted: [M.torch, M.foam], decay: ['Leaks', 'Collapse', 'Fire', 'Debris'] },
  },
  {
    id: 'gamecam', section: 'engineering', title: 'Engineering at the real game camera',
    place: 'An engineering hall exactly as the player sees it: the real camera angle, height and robot size.',
    view: 'The real gameplay camera of an isometric action RPG: high above and tilted, looking down at about 50 degrees, with a fairly narrow field of view; robots are small on screen, about one fifteenth of the image height, and the play area of roughly 40 by 25 metres fills the frame.',
    brief: 'An engineering hall at that camera: a fight on the main floor between the player robot and three enemy robots, a flywheel housing and coolant mains around it, a catwalk above. Everything a player must read at a glance is clear: walkable floor versus drops, hazards (a hot leaking pipe), enemies, cover.',
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.glass], adapted: [M.torch], decay: ['Soot', 'Coolant crust'] },
  },
  {
    id: 'gel', section: 'engineering', title: 'Robot and machine, one family',
    place: 'Our robot up close beside engineering parts: the robots and the ship share one language.',
    view: 'A closer three-quarter view of two robots working at the side of a large engineering machine, close enough to see the details of both.',
    brief: 'Show how the robot and the machine share one visual language: elegant geometry with gentle voxel touches, stepped plate edges and small cube details on both, pale plates over dark frames on the robot echoing panels over dark structure on the machine.',
    materials: { original: [M.gunmetal, M.copper, M.ceramic], adapted: [], decay: ['Soot', 'Wear on edges'] },
  },
  {
    id: 'networks', section: 'engineering', title: 'Network spaces',
    place: 'Where the ship-wide networks run: a trunk gallery along the spine, a riser between decks, and a substation where power enters another section.',
    view: `${SHEET} Three panels side by side, each a whole space seen from the same high three-quarter angle with robots for scale: left, a trunk gallery running along the ship's spine (a long gallery carrying a heavy power trunk of busbars and a coolant ring main in parallel, with a maintenance walkway between them and junction boxes at intervals); middle, a riser shaft climbing between decks (vertical busbars, coolant pipes and data conduits rising through a tall shaft, with landings at each deck); right, a substation at the boundary between engineering and a neighbouring section (incoming trunk, sealed breaker modules, isolation valves and a router cabinet, all with light-bar status; one outgoing branch switched off and dark, its lamps dead; a robot operating a switch).`,
    brief: 'Networks are built like a city\'s utilities and laid out to be reconfigured: switches, valves, breakers and routers isolate parts and reroute flows. High-tech engineering, never steampunk.',
    materials: { original: [M.gunmetal, M.copper, M.glass, M.lagging, 'Sealed breaker modules and isolation valves with light-bar status'], adapted: [M.torch, 'A jumper cable bypassing a stuck breaker'], decay: ['A dead branch with unlit lamps', 'Soot', 'A stuck valve'] },
  },
  {
    id: 'substation', section: 'engineering', title: 'Substation at the game camera',
    place: 'A substation as a place to play: whoever holds it holds another section\'s power.',
    view: 'The real gameplay camera of an isometric action RPG: high above and tilted, looking down at about 50 degrees, with a fairly narrow field of view; robots are small on screen, about one fifteenth of the image height, and the play area of roughly 40 by 25 metres fills the frame.',
    brief: 'A substation room where a power trunk enters from engineering and splits into branches to neighbouring sections through banks of sealed breaker modules and a switching console. A faction has fortified it: improvised barricades of torch-cut plate, a guard robot, one branch deliberately switched off so the corridor beyond is dark. The player robot approaches from a trunk gallery. Floors, edges, cover and the switching console are clear at a glance.',
    materials: { original: [M.gunmetal, M.copper, 'Sealed breaker modules with light-bar status', 'Switching console with block-code light panels'], adapted: [M.torch, 'Faction barricades', 'Hand-placed lamps'], decay: ['Soot', 'A dark branch corridor'] },
  },
  {
    id: 'components', section: 'engineering', title: 'Component sheet',
    place: 'The shared engineering components that machines are built from, each in three states.',
    view: `${SHEET} A grid of components, one per row, each shown three times left to right: original, decayed, adapted by robots. Rows: a housing segment with an access hatch; a flywheel rotor disc (carbon composite); a magnetic bearing ring with copper windings; a generator drive with vents; a pump impeller unit; a ribbed coolant jacket; a heat sink of blackened fins; a sealed control module with light bars; a flange port; a guarded busbar terminal; heavy mounting feet. One small robot stands beside the grid for scale.`,
    brief: 'Decayed: soot, scorch, crust, cracks, dead lights, stripped panels. Adapted: salvaged replacements that do not quite fit, on visible adapter plates, with clamps, welds and jumper cables. High-tech engineering, never steampunk.',
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.ceramic, 'Carbon composite rotor'], adapted: [M.torch, 'Adapter plates', 'Mismatched flanges', 'Jumper cables'], decay: ['Soot', 'Scorch', 'Cracks', 'Dead lights', 'Stripped panels'] },
  },
  {
    id: 'assembly', section: 'engineering', title: 'Machines from components',
    place: 'How the flywheel and the pump are assembled from shared components.',
    view: `${SHEET} Two rows. Top row, the flywheel: left, an exploded view with its components spread apart along their axis (housing halves, rotor, two bearing rings, generator, coolant jacket, control module, light bars, flanges, busbar terminal, feet); middle, assembled with all covers on, sealed and elegant; right, decayed with covers stripped by robots so the components inside show. Bottom row, the pump, the same three views, built from many of the same components with an impeller in place of the rotor. A small robot beside each view for scale.`,
    brief: 'The housing follows what is inside it: a round rotor gets a round housing. Dangerous parts are covered, parts that must breathe or connect are exposed. Joints read as seams and rings.',
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.ceramic, M.lagging], adapted: [], decay: ['Stripped covers', 'Soot'] },
  },
  {
    id: 'joints', section: 'engineering', title: 'Joints and covers',
    place: 'Close-ups of how components join and how they are covered and opened.',
    view: `${SHEET} A grid of close-up details, each with a robot hand or a small robot for scale: a flange ring joint between two pipes; a mounting rail with a component sliding onto it; bracket blocks holding a housing to the deck; an access hatch closed and open; a guard over a busbar terminal; a sapphire inspection slot in a housing showing a glowing rotor rim; a seam between housing panels with stepped voxel edges; a robot-made repair: a salvaged control module bolted on with an adapter plate and a mismatched flange.`,
    brief: 'Standard joints in sizes that are multiples of the voxel grid; precise and high-tech; the robot-made repair is visibly improvised.',
    materials: { original: [M.gunmetal, M.copper, M.glass, 'Flange rings and mounting rails'], adapted: ['Adapter plate', 'Mismatched flange', M.torch], decay: ['Soot', 'Wear on edges'] },
  },
  {
    id: 'floors', section: 'engineering', title: 'Floor kit',
    place: 'Every kind of engineering floor, each as a sample at robot scale, in three states.',
    view: `${SHEET} A grid of square floor samples seen from above at about 50 degrees, each about four robot-heights across, 6 rows by 3 columns. Rows, top to bottom: (1) heavy deck plate: large machined gunmetal plates with stepped voxel bevels at their edges and flush recessed lifting points, laid in a deliberate offset pattern, never a plain square grid; (2) a machine plinth: a raised, thick stepped base with anchor blocks in voxel steps where a heavy machine stands; (3) a service trench: a long recessed channel along the floor carrying cables and coolant lines, under removable slotted cover plates, with a thin light line set flush into its edge; (4) a walkway band: fine grating panels framed by solid edge plates with a continuous flush light line at the edge (a light line, never dashed painted lines); (5) a hazard and clearance border round a machine: block-code edge tiles in amber and black, built into the plates, not paint; (6) a seam and junction where four plate types meet, with an expansion joint. Columns, left to right: original (new, crisp, precise); decayed (centuries: soot, scuffs worn bright along walking lines, a missing cover plate, a cracked light line); adapted (robots' repairs: torch-cut patch plates, a cover replaced with mismatched grating, cable run on the surface through a cut slot). One small robot stands on one sample for scale.`,
    brief: 'The floor shows what runs under it and what stands on it: plinths under machines, trenches over the network runs, grating where robots walk, borders where clearance matters. High-tech and elegant, with voxel steps, never simple square tiles. No text.',
    materials: { original: [M.gunmetal, M.blackened, 'Fine alloy grating', 'Flush light lines', 'Block-code edge tiles'], adapted: [M.torch, 'Mismatched grating'], decay: ['Soot', 'Wear along walking lines', 'Missing covers'] },
  },
  {
    id: 'walls', section: 'engineering', title: 'Wall kit',
    place: 'Every kind of engineering wall, each as a full-height strip at robot scale, in three states.',
    view: `${SHEET} A row of seven tall wall strips, each about four robot-heights tall and two wide, standing side by side, a small robot in front of the first one for scale. Strips, left to right: (1) a structural rib: a deep load-bearing pilaster with stepped voxel profile, a cable riser running up beside it; (2) a panel module: large gunmetal panels with stepped insets, a recessed access panel and a block-code tile; (3) a network rack wall: cable trays and coolant lines carried on wall brackets in neat parallel runs, with labels as coloured light chips; (4) a lamp bay: a work lamp built into a recessed housing in the wall, lighting the wall below it; (5) a vent and heat wall: a tall louvred heat outlet with a faint amber glow and a soot streak above it; (6) a junction recess: a breaker and valve cabinet set into the wall with light-bar status strips; (7) a base course: the bottom of the wall where it meets the floor, a stepped skirting carrying a conduit and a flush light line. Then repeat the seven as a second row in decayed state (soot, stripped panels showing the structure behind, a dead lamp) and a third row adapted (patch plates, a salvaged lamp on a bracket, cables run outside the tray).`,
    brief: 'Walls are made of jobs too: ribs carry load, racks carry networks, recesses hold controls, lamps light work. Elegant large forms with gentle voxel steps. No text.',
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.ceramic, 'Cable trays', 'Recessed lamps'], adapted: [M.torch, 'Salvaged lamp on a bracket'], decay: ['Soot', 'Stripped panels', 'Dead lamps'] },
  },
  {
    id: 'overhead', section: 'engineering', title: 'Ceilings, edges and railings',
    place: 'What is above the robots, and the edges of decks, galleries and ramps.',
    view: `${SHEET} Two rows. Top row, overhead, seen from below at an angle: a crane rail with a hoist carriage; a cable ladder and a coolant header running across the hall; a lamp rail with work lamps; a beam soffit with stepped voxel detail. Bottom row, edges, seen from the game camera above: a gallery deck edge with a fascia carrying block codes and a flush light line, and a high-tech railing (slim posts, a solid top rail, a kick plate, no ornament); the edge where a ramp meets a gallery; a ramp edge with its railing and light line; a stair with stepped nosings; a deck edge over a drop, with a gap barrier. A small robot beside each for scale.`,
    brief: 'Edges are where players fall, climb and fight, so they must read clearly from the game camera: a strong edge line, light where it matters. High-tech, never Victorian: no ornamental railings, no rivet rows.',
    materials: { original: [M.gunmetal, M.blackened, 'Slim alloy railings', 'Flush light lines', 'Block-code fascia'], adapted: ['Welded railing repairs', M.torch], decay: ['Bent railing', 'Dead light line', 'Soot'] },
  },
  {
    id: 'surfaces-gamecam', section: 'engineering', title: 'Surfaces at the game camera',
    place: 'A flywheel hall at the real game camera, showing how floors and walls follow the jobs in the room.',
    view: 'The real game camera: looking down at about 50 degrees, robots about 1/15 of the image height, a play area about 40 by 25 m. One engineering hall: two large flywheel housings on raised plinths along the back wall, an inspection gallery in front of them reached by a ramp, pumps along one end wall, a heat-sink bank on the other, an open fighting floor in the middle.',
    brief: 'The point of this image is the surfaces. The floor is not a uniform tile grid: heavy plate laid in an offset pattern; plinths under the machines; service trenches with slotted covers running from each machine to a junction in the corner, so the floor shows where power and coolant go; grating bands where robots walk; block-code borders round the machines; worn bright lines where robots walk most. The walls carry ribs, network racks, lamp bays and recesses. Light comes from real sources: recessed wall lamps, gallery lamps, machine glow, flush light lines along edges (no dashed painted lines). A few robots at work. No text.',
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.ceramic, 'Fine alloy grating', 'Flush light lines'], adapted: [M.torch], decay: ['Soot', 'Wear along walking lines'] },
  },
  {
    id: 'vertical-kit', section: 'engineering', title: 'Getting up: how a robot ship moves robots between levels',
    place: 'The ways robots go up and down in a ship built for them, each shown working and dead.',
    view: `${SHEET} Two rows of six. Top row, powered and working; bottom row, the same item centuries later with its power dead and the robots' improvised fix beside it. Columns, left to right: (1) grip channels built into a tall machine housing: stepped voxel recesses with small lights that maintenance robots climb, a robot climbing them; (2) a gravity pulse plate set into the floor below a ledge: a round plate with a ring of light, a robot launched upward in a faint shimmer onto the ledge above; dead: the plate dark, and a short welded ramp of scrap plate beside it; (3) a gravity lift: a tall open column framed by rings of light where a robot floats upward in a soft beam; dead: the same column dark, a plain shaft, a chain and welded rungs hung down one side; (4) a continuous carrier: open platforms on a slow loop up a shaft like a paternoster, a robot stepping on; dead: the platforms stopped at uneven heights, robots climbing between them; (5) a long gentle freight ramp with sled rails; (6) a gravity curve: a floor that sweeps smoothly up into a wall and onto the level above, a robot walking up it at an angle as if it were flat; dead: the curve is a wall, with welded rungs up it. A small robot by each item for scale.`,
    brief: 'The original ship uses high-tech means (grip channels, pulse plates, gravity lifts, carriers, ramps, gravity curves) that need power and working gravity; when a module goes dark the robots add improvised rungs, chains and scrap ramps. The difference between engineered original and improvised fix must read at a glance. No text.',
    materials: { original: [M.gunmetal, M.blackened, 'Light rings and lit grip points', 'Pulse plates'], adapted: ['Welded rungs', 'Chains', 'Scrap plate ramps', M.torch], decay: ['Dead lights', 'Soot', 'Stopped platforms'] },
  },
  {
    id: 'vertical-gamecam', section: 'engineering', title: 'Getting up, at the game camera',
    place: 'An engineering hall with three levels at the real game camera, showing how robots move between them.',
    view: 'The real game camera: looking down at about 50 degrees, robots about 1/15 of the image height, a play area about 40 by 25 m.',
    brief: 'An engineering hall on three levels: a main floor, a mezzanine gallery about 4 m up along the machines, and a high platform about 9 m up. Robots move between them by: a gravity lift column glowing softly with a robot floating up in it; a pulse plate in the floor below the gallery edge with a robot being launched up; grip channels on a big machine housing with a robot climbing; a long ramp; and, in one dark corner where the power failed, the robots\' improvised welded rungs and a chain beside a dead lift. Light comes from real sources. No text.',
    materials: { original: [M.gunmetal, M.blackened, M.copper, 'Light rings', 'Pulse plates'], adapted: ['Welded rungs', 'Chains', M.torch], decay: ['Dead lift', 'Soot'] },
  },
];
