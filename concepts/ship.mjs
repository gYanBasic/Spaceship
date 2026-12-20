// The ship's overall form: options for its outside shape and inside structure, so the
// generator's ship plan is not a plain tube. Own prompt (exterior views, no game camera).

const SHIP = `THE SHIP: an interstellar first-contact ship about 3 km long and 0.35 to 0.55 km across, crewed only by robots (no humans, no windows for people). It has coasted for centuries; its engines fire only at departure and arrival. Gravity inside comes from gravity machines, not spin, so nothing rotates and the shape is free; "down" inside points toward the stern, so the inside is stacked like a tower of decks across the long axis.
ORDER FROM BOW TO STERN: (1) the bow dust shield: a thick ablative plate with a glowing violet-white dust-crystal lattice held a gap in front of it, scorched by centuries of dust; sensors and navigation behind it; a huge superconducting magnetic scoop loop at the bow, used to gather hydrogen and to brake. (2) Embassy, archive, landers and launch bays: big bay doors opening outward. (3) Planet machines sealed in storage and spares vaults. (4) The core: the deepest, most shielded part, holding the ship minds' data centres and the envoy's vault. (5) Crew decks: robot dormitories, charging, towns. (6) Fabrication, recycling and matter stores. (7) Fuel tanks and antimatter traps: the largest volumes, placed to double as shielding. (8) Engineering: power, flywheels, coolant. (9) The main drive: an antimatter engine with a magnetic nozzle at the stern.
RUNNING THE WHOLE LENGTH: a transit spine (a fast maglev line) from bow to stern; droplet radiators along the flanks: long emitter booms spraying sheets of glowing orange droplets across to collector booms, like vast thin wings of light; power, coolant and data trunks.
LOOK: MEGALITHIC. This is the most important rule. The ship is built from a few colossal monolithic masses: enormous slabs, blocks, pillars and wedges of dark metal, each kilometres or hundreds of metres across, set together with precise deep joints, like a monument raised by a far-future civilisation. Crushing mass and scale, long unbroken surfaces, heavy deliberate proportions, deep shadowed recesses and setbacks, stepped terraces cut into the masses, slots and canyons between blocks. Few big forms, never many small parts; detail is small and sparse against the huge planes, which is what shows the scale. Far-future high-tech, not ancient: the masses are engineered metal and nano-matter, never stone, never rock, never sandstone, never carved ruins. Gentle voxel touches: crisp stepped edges and setbacks. Never a cluttered greeble mess, never steampunk, never a smooth plain tube. Hull: near-black blue-grey titanium and a dark nano-matter skin with pale ceramic inserts, thin cold white edge lights, the bow scorched black. Centuries old: worn, patched in places by robots, some lights dead. Deep space background with stars. No text, no labels, no logos, no people.`;

const SHEET = 'A presentation sheet on a deep-space background, three views of the same ship, no text: (top, large) a three-quarter exterior view of the whole ship, bow to the left; (middle) a side silhouette view; (bottom) a lengthwise cutaway along the side showing the inside: the decks stacked across the long axis, the big halls spanning several decks, the tanks, the core, the shafts and the transit spine, each section organised differently inside.';

export const concepts = [
  {
    id: 'monolith-keel', section: 'structure', title: 'Ship: monolith keel',
    place: 'The whole ship: one colossal keel monolith with the section masses slotted into it.',
    brief: 'The main body is a colossal keel monolith with flat faces and hard edges, its cross-section a rectangle or a cut hexagon, never round. Each section is a huge block slotted into, onto or through the keel, offset, stepped and set at slightly different angles, with canyons and slots between the blocks. The bow shield is a colossal flat slab held ahead on pylons, the violet-white dust-crystal lattice glowing in the gap. Radiator booms jut out as slabs with glowing orange droplet sheets between them. The drive is a block recessed into the stern with the nozzle glowing inside. Thin light lines trace the joints between masses, light rings pass along the transit spine, and colour glows where systems show: orange radiators, cyan seams at the core, violet at the bow. The masses stay dark; detail is sparse against the huge planes. Balanced and monumental.',
  },
  {
    id: 'monolith-cantilever', section: 'structure', title: 'Ship: cantilevered extensions',
    place: 'The same megalithic language, strongly asymmetric, with big extensions jutting from the keel.',
    brief: 'The same dark keel monolith and slotted section blocks, but strongly asymmetric: huge cantilevered slabs jut sideways from it: launch bays with giant outward doors, radiator booms with orange droplet sheets, dock platforms, a heavy armoured block over the core, each extension a colossal slab or wedge supported by deep brackets. The silhouette changes along the length and is different on each side. Thin light lines trace the joints, light rings along the transit spine, coloured glows where systems show. No smooth curves; flat planes, setbacks and hard edges.',
  },
  {
    id: 'monolith-terraced', section: 'structure', title: 'Ship: terraced and trenched',
    place: 'The same megalithic language, with setbacks stepping along the length and deep trenches cut into the masses.',
    brief: 'The keel and its section masses step in and out along the length in great setbacks and terraces, like a monumental stepped tower laid on its side, with deep long trenches and canyons cut into the masses where the transit spine, the trunks and the radiator galleries run, bridged in places by colossal beams. The bow shield is a flat slab on pylons with the violet-white lattice in the gap; the drive recessed at the stern. Thin light lines along the terrace edges and joints, light rings along the trench where the transit spine runs, coloured glows where systems show.',
  },
  {
    id: 'rooms-from-masses', section: 'structure', title: 'Rooms take their shape from the masses',
    place: 'A cutaway through one section of the megalithic ship, showing how its rooms follow the blocks.',
    view: 'A large cutaway illustration, no text: one section of the ship sliced open lengthwise and seen from a three-quarter angle, the dark monolithic blocks around it, with the rooms inside visible. Small white robots at work for scale, matching the attached robot picture.',
    brief: 'Show how the ship form makes the rooms: a wedge-shaped hall under a slanted slab; terraces where a block steps back; a long canyon hall between two masses with bridges crossing it and galleries on both walls; a tall shaft where a block is hollow; rooms inside a cantilevered extension with its floor ending at a huge outward door; machinery halls with pits and mezzanines. Floors are stacked across the long axis, with "down" toward the stern. Structure is megalithic (thick walls, deep slabs), the rooms inside are intricate engineered spaces with lamps, light lines, machinery and walkways.',
  },
];

export function prompt(c) {
  return `${SHIP}

THIS CONCEPT: ${c.title}. ${c.place}
VIEW: ${c.view ?? SHEET}
${c.brief}
The robot picture attached is only for the family style (elegant forms with voxel touches); robots are too small to see at this scale.`;
}
