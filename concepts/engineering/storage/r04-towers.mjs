// Engineering, round 4: Storage in depth (the first sub-section built at full
// scale), plus drive feed redone with its own light. Refs: the storage and drive
// cutaways from eng3.

const STORAGE = ['out/engineering/section/r03-complexes/02-storage.png'];
const RULES = 'Every surface a robot can stand on is a place to fight. Nothing cramped: decks and catwalks a route uses are broad (at least 3.5 m, about two robot heights), passages at least 6 m wide. Centuries show as the robots\' adaptations (welded platforms and bridges, patches, rungs, sealed openings, dimmed lights, dust), never as rust, cloth or cranes. The hostile mind\'s marks are rare thin red accents only. No text.';
const LOOK = 'Light for this sub-section: cool neutral white work light and polished steel, small amber status lights; calmer and cleaner than the power plant. The second attached picture is this sub-section seen as a whole: match its machines and look.';
const M = {
  gunmetal: 'Gunmetal alloy plate: dark, satin, machined edges, stepped panel insets',
  steel: 'Polished steel drum housings',
  grating: 'Fine alloy grating decks and catwalks',
  lights: 'Flush light lines, work lamps over maintenance points',
};
const ADAPT = ['Welded platforms and bridges', 'Torch-cut salvaged plate'];
const DECAY = ['Dead lamps among working ones', 'Dust', 'Soot'];

export const concepts = [
  {
    id: 'storage-gamecam', section: 'engineering', title: 'Storage: fighting on the flywheel towers',
    place: 'Inside the storage complex, among the flywheel towers, at the real game camera.',
    view: 'The real game camera: looking down at about 50 degrees, robots about 1/20 of the image height, about 50 by 35 m of the space visible.',
    brief: `Two or three giant flywheel towers rise through the view and below it: drum housings several decks tall. Broad ring decks circle each tower at different heights, broad bridges link towers, a spiral deck climbs one tower, and a wide hall runs between the tower bases far below. Robots fight across three levels at once: a ring deck, a bridge and the hall floor. Maintenance points with work lamps on the drums, access lifts and grip channels up the housings. ${LOOK} ${RULES}`,
    refs: STORAGE,
    materials: { original: [M.gunmetal, M.steel, M.grating, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'storage-kit', section: 'engineering', title: 'Storage: one flywheel tower, taken apart',
    place: 'The parts one flywheel tower is built from, so a generator can build a forest of them.',
    view: 'A clean presentation sheet on a plain dark neutral background, seen from a three-quarter view from above, items evenly spaced and lit the same way. No text, no labels.',
    brief: `Left: one complete flywheel tower, several decks tall, with a small robot for scale. Right, in a grid, its parts: (1) a drum housing segment, stackable; (2) a broad ring deck that clamps around a drum; (3) a spiral deck segment; (4) a broad bridge between towers; (5) a tower base plinth with power couplings; (6) a crown cap with cooling vents; (7) a maintenance point: an inspection hatch with a work lamp and a deck bay; (8) an access lift on the tower side; (9) a grip channel strip; (10) the same tower centuries later: a welded platform and bridge added by robots, some lamps dead. ${LOOK} ${RULES}`,
    refs: STORAGE,
    materials: { original: [M.gunmetal, M.steel, M.grating, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'storage-arena', section: 'engineering', title: 'Storage: the deep chamber and its miniboss',
    place: 'The chamber at the deep end of the storage complex, where its miniboss waits.',
    view: 'The real game camera: looking down at about 50 degrees, robots about 1/25 of the image height, a chamber about 60 by 45 m.',
    brief: `The master flywheel: one colossal drum, far bigger than the others, half sunk into the floor at the back of the chamber, with ring decks around its top half. In front of it a broad, clear fighting floor at least 40 m across, raised edges and galleries around it, a few machine parts at the edges but none in the middle. A big hostile machine, the miniboss, built from the chamber's own maintenance gear, waits on the far side. ${LOOK} ${RULES}`,
    refs: STORAGE,
    materials: { original: [M.gunmetal, M.steel, M.grating, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'drive', section: 'engineering', title: 'Drive feed: the conduit complex (redone)',
    place: 'The drive-feed sub-section: the enormous conduits that carry plasma and power to the drives.',
    view: 'A cutaway diorama of ONE sub-section of the ship\'s engineering, seen from high above at a three-quarter angle like an architectural section model, dark background around the cut, hundreds of metres across and five or more decks tall, robots tiny specks. The second attached picture is an earlier version: keep its layout but change its light.',
    brief: `A bundle of enormous parallel conduits, each as wide as a hall, running the length of the complex, with long sapphire windows where plasma flows, pump and booster stations straddling them, broad decks along and across their tops, tunnels between them. LIGHT IS THE POINT: this sub-section is lit electric cyan and cold white from the plasma and white work lamps, with dark blue-black metal; NO orange or amber glow anywhere except tiny status lights. It must look clearly different from the amber power plant and from the pale blue frosty cooling banks. ${RULES}`,
    refs: ['out/engineering/section/r03-complexes/03-drive.png'],
    materials: { original: [M.gunmetal, 'Sapphire conduit windows with flowing cyan plasma', M.grating, 'Cold white work lamps'], adapted: ADAPT, decay: DECAY },
  },
];
