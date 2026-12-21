// Engineering, round 3: each sub-section is a massive machine complex. The user
// circled the four machine zones in eng2/01-cutaway and asked for them to be
// their own grand areas, where you fight on the machines or in the halls between
// them: hundreds of metres, many decks, maintenance access everywhere.

const REFS = ['out/engineering/section/r02-areas/01-cutaway.png'];
const CUT = 'A cutaway diorama of ONE sub-section of the ship\'s engineering, seen from high above at a three-quarter angle like an architectural section model, dark background around the cut. The second attached picture is the whole engineering section this belongs to: keep its look and build quality, but this image zooms in on one machine complex and makes it far GRANDER: hundreds of metres across, five or more decks tall, the robots tiny specks (find them on the decks).';
const RULES = 'The machine is the terrain: it is built from many big units of one machine kind, each unit ringed and crossed by maintenance decks at many heights, catwalks between units, inspection galleries, service tunnels through the units, housing tops robots can stand on, access lifts and grip channels, maintenance points with work lamps everywhere. Broad halls run between the machine units at floor level. Every surface a robot can stand on is a place to fight. A route clearly climbs and descends across the machine from an entry on the near side to a larger chamber at the far side. A few welded platforms and bridges the robots added over centuries. No rust, no cloth, no cranes. No text.';
const M = {
  gunmetal: 'Gunmetal alloy plate: dark, satin, machined edges, stepped panel insets',
  blackened: 'Heat-blackened steel',
  grating: 'Fine alloy grating decks and catwalks',
  lights: 'Flush light lines, work lamps over maintenance points',
};
const ADAPT = ['Welded platforms and bridges', 'Torch-cut salvaged plate'];
const DECAY = ['Dead lamps among working ones', 'Soot', 'Dust'];

export const concepts = [
  {
    id: 'power', section: 'engineering', title: 'Power: the fusion complex',
    place: 'The power sub-section: a massive complex of fusion reactors.',
    view: CUT, refs: REFS,
    brief: `Several colossal fusion reactor units in a row, each a long torus-and-cylinder machine wrapped in giant magnet coils glowing white-hot amber through slots, with injector arrays, heavy shielding blocks and huge busbars carrying power away. Light for this sub-section: white-hot and amber from the coils, harsh white work lamps. ${RULES}`,
    materials: { original: [M.gunmetal, M.blackened, 'Copper coil windings seen through slots', 'Heavy shielding blocks', M.grating, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'storage', section: 'engineering', title: 'Storage: the flywheel complex',
    place: 'The storage sub-section: a massive complex of flywheel energy stores.',
    view: CUT, refs: REFS,
    brief: `A forest of giant flywheel stacks, each a tower of sealed drum housings several decks tall, with spiral and ring decks around them, bridges between the stacks at several heights, and halls between the stacks at floor level. Light for this sub-section: cool neutral white work light and polished steel, small amber status lights; calmer and cleaner than the power plant. ${RULES}`,
    materials: { original: [M.gunmetal, 'Polished steel drum housings', M.grating, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'drive', section: 'engineering', title: 'Drive feed: the conduit complex',
    place: 'The drive-feed sub-section: the enormous conduits that carry plasma and power to the drives.',
    view: CUT, refs: REFS,
    brief: `A bundle of enormous parallel conduits, each as wide as a hall, running the length of the complex toward the stern, with transparent sapphire sections where electric cyan-white plasma flows, pump and booster stations straddling them, decks and walkways along and across their tops, and tunnels between them. Light for this sub-section: electric cyan-white from the plasma, against the dark metal. ${RULES}`,
    materials: { original: [M.gunmetal, M.blackened, 'Sapphire conduit windows with flowing plasma', M.grating, M.lights], adapted: ADAPT, decay: DECAY },
  },
  {
    id: 'cooling', section: 'engineering', title: 'Cooling: the heat-exchange complex',
    place: 'The cooling sub-section: pumps and heat exchangers that carry the ship\'s heat away.',
    view: CUT, refs: REFS,
    brief: `Huge liquid-metal pumps feeding pipes as wide as corridors, and great banks of heat-exchanger panels standing in rows like ribs, with frost-pale coolant lines, condensation haze, decks threaded through the exchanger banks and along the pipe tops. Light for this sub-section: cold blue-white, clearly colder than the rest of engineering, with only small amber accents. ${RULES}`,
    materials: { original: [M.gunmetal, 'Sapphire pipe sections with glowing liquid metal', 'Ceramic heat-exchanger panels', M.grating, M.lights], adapted: ADAPT, decay: DECAY },
  },
];
