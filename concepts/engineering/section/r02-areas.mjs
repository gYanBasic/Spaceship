// Engineering, round 2: areas, not rooms. The section plays like a large action-RPG
// zone: a progression deeper from the entries to a guarded core, through long broad
// halls, giant machines you fight on, giant shafts with moving cargo, structures the
// robots built over centuries, sub-sections with their own job and miniboss arena,
// and shortcuts back through height. No designated fighting areas: every surface a
// robot can stand on is a place to fight.

const GAMECAM = 'The real game camera: looking down at about 50 degrees, robots about 1/20 of the image height.';
const RULES = 'Every surface a robot can stand on is a place to fight: floors, machine tops, catwalks, robot-built platforms, moving cargo. Show several distinct levels of standing surface, linked by ramps, stairs, grip channels, gravity lifts, pulse plates and carriers. Centuries of disarray show as the robots\' adaptations (welded platforms, patches, rungs, sealed openings, dimmed lights, dust and soot), never as rust, cloth tarps or cranes. The hostile mind\'s marks are rare thin red accents only. No text.';

const M = {
  gunmetal: 'Gunmetal alloy plate: dark, satin, machined edges, stepped panel insets',
  blackened: 'Heat-blackened steel: dark with blue-bronze heat tint',
  copper: 'Copper busbars and coil windings seen through slots',
  ceramic: 'Ceramic heat tiles: matte off-white to grey',
  glass: 'Sapphire gauge glass with liquid-metal coolant glowing faintly inside',
  grating: 'Fine alloy grating walkways',
  lights: 'Flush light lines and light-bar status strips',
  torch: 'Torch-cut salvaged plate, bolted and welded on',
};
const ADAPT = ['Welded platforms and rungs', M.torch, 'Cable runs', 'Alloy crates'];
const DECAY = ['Dead lamps among working ones', 'Soot', 'Dust', 'Wear along walking lines'];

export const concepts = [
  {
    id: 'cutaway', section: 'engineering', title: 'The engineering section, cut open',
    place: 'The whole engineering section of the ship seen as a cutaway model, to show how it plays.',
    view: 'A cutaway diorama of one huge ship section seen from high above at a three-quarter angle, like an architectural section model, everything at once, robots tiny specks. Dark background around the cut.',
    brief: `The section reads as a journey deeper: two entries on the near edge open into long broad halls that run inward and step down through several decks. Along the way, four sub-sections, each with its own job and look: a power plant around fusion chambers, a storage hall of giant flywheel stacks, a drive-feed area of huge conduits running toward the stern, and a cooling area of radiator banks and liquid-metal pumps. Each ends in a larger chamber at its deep end. A small robot settlement of welded platforms sits between two sub-sections. At the far centre, the deepest and largest space, the engineering core, a colossal machine reached through a last long guarded stretch. A giant vertical maintenance shaft runs through several decks with cargo pods moving in it. Some routes loop back above or below earlier halls (bridges across, lifts down). ${RULES}`,
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'great-hall', section: 'engineering', title: 'A long broad hall stepping down through decks',
    place: 'One of the long broad halls that lead deeper into engineering.',
    view: `${GAMECAM} The hall runs away from the camera, about 10 m wide and well over 100 m long, so it narrows into the distance.`,
    brief: `A long broad engineering hall that is a fighting space in its own right. It does not stay flat: it cascades down two decks in broad terraces, with a side gallery along one wall a few metres up, machine housings along the walls whose tops are walkable, heavy conduits overhead, and at one point an overlook where the hall opens onto a bigger space below. Robot-built welded platforms span part of the hall. ${RULES}`,
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.grating, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'machine-terrain', section: 'engineering', title: 'Fighting on a giant machine',
    place: 'A machine so big it is terrain: robots fight on its decks, tops and catwalks.',
    view: `${GAMECAM} The machine fills most of the image; the floor below is far down.`,
    brief: `A colossal energy-storage machine, a stack of flywheel housings several storeys tall and tens of metres across, sealed and precisely machined. Its surface is a landscape of levels: broad housing tops, maintenance decks ringing it, catwalks between housings, recesses and gaps that drop to the floor far below, grip channels and a gravity lift up its side. Over centuries the robots have built onto it: welded platforms, a bridge to the hall gallery, a small scaffold tower. Several robots fight across different levels of the machine. ${RULES}`,
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.ceramic, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'shaft', section: 'engineering', title: 'A giant maintenance shaft with moving cargo',
    place: 'A giant vertical maintenance shaft through several decks, which robots fight their way through while cargo moves.',
    view: `${GAMECAM} Looking down into the shaft from near its top edge, depth falling away below.`,
    brief: `A huge square-section shaft, around 30 m across, descending through several decks. Big cargo pods ride slowly up and down guide rails on two walls; small fast carrier pods zip along a third wall in streaks of light. Ledges, landings, maintenance platforms and grip channels on the walls; a robot is riding on top of a slow cargo pod; another leaps from a ledge to a passing pod. Openings at each deck lead off into halls. The robots have welded a few platforms and a bridge across the shaft. Light comes from rails, pods and landing lamps. ${RULES}`,
    materials: { original: [M.gunmetal, M.blackened, 'Guide rails with light lines', 'Cargo pods', M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'village', section: 'engineering', title: 'A robot settlement inside engineering',
    place: 'A small settlement where the engineering robots live, built over centuries into an engineering space.',
    view: `${GAMECAM} About 40 by 30 m of the space.`,
    brief: `In the lee of big machine housings, the robots have built a settlement: scaffold towers of welded plate, stacked platforms at several heights linked by bridges and rungs, small shelters made of alloy panels and crates, charging racks, a workshop with parts laid out, many hand-placed lamps. Everything is metal, no cloth and no wood. It is built from salvage but well made, a home, and its walkways are walkable levels of their own. A few robots go about their work. ${RULES}`,
    materials: { original: [M.gunmetal, M.blackened, M.lights], adapted: ['Welded plate towers and bridges', 'Alloy-panel shelters', 'Charging racks', 'Hand-placed lamps', M.torch], decay: DECAY },
  },
  {
    id: 'subsections', section: 'engineering', title: 'Four sub-sections, four looks',
    place: 'The four sub-sections of engineering side by side, each responsible for one job.',
    view: `A 2 by 2 grid of four separate images on a dark background, each at the game camera (looking down at about 50 degrees, robots small), each about 40 by 30 m of its area.`,
    brief: `(1) Power: fusion chambers in heavy shielding, magnetic coils glowing hot amber through slots, thick busbars leaving them. (2) Storage: giant flywheel housings in rows on plinths, galleries along them. (3) Drive feed: enormous conduits and plasma feed lines running in parallel toward the stern, with walkways along and over them. (4) Cooling: liquid-metal pumps, sapphire pipe sections glowing, radiator heat-exchanger banks, a cooler light than the rest. Each must be recognisable at a glance by its main machine shape and its light, while all four clearly belong to engineering. Each shows several levels of standing surface. ${RULES}`,
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.ceramic, M.glass, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'arena', section: 'engineering', title: 'A sub-section\'s deep chamber, where its miniboss waits',
    place: 'The large chamber at the deep end of the cooling sub-section, where its miniboss waits.',
    view: `${GAMECAM} A large chamber, about 60 by 45 m.`,
    brief: `The heart of the cooling sub-section: a great pump chamber around a single giant liquid-metal pump, its sapphire sections glowing, with pipes as thick as corridors arching overhead and down into the floor. The chamber has a sunken centre around the pump base, a raised ring of walkway, pipe tops broad enough to stand on, and side galleries. A big hostile machine, the miniboss, waits on the far side, built from the chamber's own maintenance gear. ${RULES}`,
    materials: { original: [M.gunmetal, M.blackened, M.glass, M.ceramic, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'core', section: 'engineering', title: 'The engineering core',
    place: 'The deepest and largest space of engineering: its core, heavily guarded.',
    view: `${GAMECAM} A vast space, the camera taking in a large part of it.`,
    brief: `The engineering core: a colossal central machine, the main power heart of the ship, many storeys tall, ringed by levels of maintenance decks and bridges that reach it from the chamber walls; the floor drops away into depth around it. The hostile mind has converted part of it for war: dark angular additions and gun mounts bolted on, marked by thin red accents only, a different hand from the original. Defensive positions on several levels. It feels like the place everything led to. ${RULES}`,
    materials: { original: [M.gunmetal, M.blackened, M.copper, M.ceramic, M.lights], adapted: ADAPT, decay: [...DECAY, 'Dark angular war additions with thin red accents'] },
  },
  {
    id: 'shortcuts', section: 'engineering', title: 'Shortcuts back, through height',
    place: 'How a deeper area opens a shortcut back to an earlier one, by going above or below it.',
    view: `A 2 by 2 grid of four separate images on a dark background, each at the game camera (looking down at about 50 degrees, robots small).`,
    brief: `Each image shows a blocker that a robot opens from the deep side, and the way back it opens. (1) A sealed floor hatch in a deep area, opened, dropping into a hall the robot already passed through, below. (2) A jammed gravity lift brought back to life, its light rings on again, carrying a robot down to an earlier deck. (3) A retracted bridge extended across high above an earlier hall. (4) A heavy blast door opened from behind, onto a gallery overlooking an earlier area. The opened state must read clearly: lights on, path open. ${RULES}`,
    materials: { original: [M.gunmetal, M.blackened, 'Light rings', 'Blast doors and hatches', M.lights], adapted: ADAPT, decay: DECAY },
  },
];
