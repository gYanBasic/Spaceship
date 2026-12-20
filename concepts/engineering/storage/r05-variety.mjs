// Engineering, round 5: Storage variety. The user found eng4 too uniform (one
// polished drum repeated), so the kit gets real sub-components with jobs:
// tower types, support machines, states and landmarks, then one game-camera
// scene that mixes them as the target.

const REFS = ['out/engineering/storage/r04-towers/02-storage-kit.png'];
const RULES = 'Every surface a robot can stand on is a place to fight; decks and catwalks are broad. Centuries show as the robots\' adaptations (welded platforms and bridges, patches, rungs, sealed openings, dimmed lights, dust), never as rust, cloth or cranes. The hostile mind\'s marks are rare thin red accents only. No text.';
const LOOK = 'Same sub-section as the second attached picture (keep its build quality and cool neutral white light with small amber status lights), but VARIETY IS THE POINT: different silhouettes, proportions, materials and light per item, so no two look alike. Materials vary between polished steel, dark gunmetal, matte ceramic, sapphire glass with the spinning rotor visible behind it, black composite, and copper only where it carries current.';
const M = {
  gunmetal: 'Gunmetal alloy plate', steel: 'Polished steel', ceramic: 'Matte ceramic housings',
  glass: 'Sapphire windows showing spinning composite rotors', composite: 'Black carbon composite',
  grating: 'Fine alloy grating decks', lights: 'Light bands that hum when a rotor spins; status lights that change with state',
};
const ADAPT = ['Welded platforms and bridges', 'Torch-cut salvaged plate', 'Robot-built shelters in a gap'];
const DECAY = ['Dead lamps', 'Dust', 'Soot and scorch around a failed rotor'];

export const concepts = [
  {
    id: 'storage-variants', section: 'engineering', title: 'Storage: tower types, support machines and states',
    place: 'Everything the storage complex is made of, as varied parts a generator can mix.',
    view: 'A clean presentation sheet on a plain dark neutral background, seen from a three-quarter view from above, items evenly spaced in a grid and lit the same way, each with a small robot for scale. No text, no labels.',
    brief: `Top row, tower TYPES (each clearly different in silhouette): (1) tall thin sealed tower of stacked drums; (2) squat wide heavy tower, older model, dark gunmetal with heavy ribs; (3) open-frame tower: a lattice frame around sapphire cylinders with the black composite rotors visible spinning inside; (4) a horizontal flywheel lying on its side in a long cradle; (5) counter-rotating twin stacks joined by a bridge housing. Middle row, SUPPORT MACHINES around the towers, each with a job: (6) vacuum pump station with stacked pump heads and pipes; (7) power converter bank, tall cabinets with busbars and cooling fins; (8) cryo cooler for the superconducting bearings, frosted lines and a pale glow; (9) containment ring, a thick armoured ring around a drum; (10) a spare-rotor depot, rotors racked on edge; (11) a maintenance robot dock. Bottom row, STATES of one tower: (12) spinning, light bands bright; (13) stopped and dark; (14) opened for maintenance, housing panels off, rotor exposed, gantry beside it; (15) half dismantled, drums removed, robots' welded platforms in the empty frame; (16) a failed tower: rotor burst through its housing, a torn containment ring, scorch and debris. ${LOOK} ${RULES}`,
    refs: REFS,
    materials: { original: [M.gunmetal, M.steel, M.ceramic, M.glass, M.composite, M.grating, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'storage-mixed', section: 'engineering', title: 'Storage, varied: a mixed scene at the game camera',
    place: 'Inside the storage complex, now varied, at the real game camera: the target for how varied it should look.',
    view: 'The real game camera: looking down at about 50 degrees, robots about 1/20 of the image height, about 60 by 40 m of the space visible.',
    brief: `A varied part of the storage complex. In view: a tall sealed tower with ring decks; next to it an open-frame tower with sapphire cylinders and rotors spinning inside, glowing light bands; a squat old dark tower opened for maintenance with panels off and a gantry; vacuum pump stations and a power converter bank at the tower bases; a cryo cooler with frosted lines; and one landmark: a failed tower whose rotor burst through its housing, torn and scorched, with the robots' welded bridge running across the wreck. Broad ring decks, bridges at two heights, and the hall floor between the towers; robots fighting on three levels. Different heights, silhouettes, materials and light states everywhere; nothing repeats. ${LOOK} ${RULES}`,
    refs: REFS,
    materials: { original: [M.gunmetal, M.steel, M.ceramic, M.glass, M.composite, M.grating, M.lights], adapted: ADAPT, decay: DECAY },
  },
];
