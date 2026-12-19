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
];
