// Ship exterior, round 4 (from round 3): drives and radiators redone; a vessel, not a housing project.
// Round 3: bolder megalithic forms with large glazed spaces open to space.
// User feedback on round 2: towers of cylinders too simplistic and conservative; #3 (terraced
// slab) liked outside; wants open areas to space behind transparent shields.

const REFS = ['out/tower/03-tower-terraced.png', 'ref/ships/terraced-hull.jpg'];

const SHIP = `THE SHIP: an interstellar first-contact ship crewed only by robots, 2 to 4 km across in its largest dimension. It has coasted for centuries; the drive fires only at departure and arrival.
FAR-FUTURE GRAVITY MACHINES make gravity locally, module by module: each part of the ship has its own "down", set by its own gravity machines, and nothing needs to spin or line up along a thrust axis. So the ship is NOT a rocket, NOT a tower, NOT a cigar: it can be wide, flat, sprawling, branching, asymmetric, strange, of uneven size and construction, with modules whose floors face different ways. The only fixed directions: the bow dust shield faces the direction of travel (a broad heavy shield with a violet-white glowing dust-crystal lattice held in front of it) and everything else stays in its shadow; the drives can be anywhere (pushing from the rear, pulling from the front on long pylons, or in pods on the sides, angled outward), one drive or several; the radiators must see open space.
WHAT IT HOLDS: the embassy, archive and launch bays where landers dock; sealed storage and vaults; the core (the minds' data centres, the most shielded part); crew decks and towns; fabrication and recycling; fuel and antimatter tanks (the largest volumes); engineering; sensors. A transit network links every part.
DRIVES: monumental antimatter drives, never small thrusters. Each drive is a colossal block or a long armoured pylon ending in a magnetic nozzle: a cage of huge superconducting rings round a deep bell-shaped throat, a faint cold blue-white glow deep inside. The ship is coasting, so the drives are OFF: no exhaust, no plume, no flames, no sparks, no glowing streaks or drips, no rows of small thrusters.
RADIATORS: huge, thin, flat vanes or wings standing out into space, dark with faintly glowing warm edges. Never sprays, drips, curtains or streaks of light.
A VESSEL AND A MACHINE, NEVER A BUILDING: no rows of lit windows, no balconies, no floor bands showing on the outside, no apartment, hotel or office look. The outer faces are massive and mostly closed: armour plates, structural ribs, deep slots, sensor arrays, docking cradles, conduits, machinery. Only a few large, purposeful openings: the great glazed spaces, bay doors, hangars.
OPEN TO SPACE: large parts of the ship open to space behind transparent shields: plasma windows (faintly glowing sheets of contained plasma), transparent nano-matter and sapphire glazing in slim frames. Vast glazed halls and atria, observation decks, a meeting hall facing outward, hangars whose doors are plasma windows, galleries along the radiators, a glazed trench where the transit spine runs, terraces under glass canopies. They sit in the shadow of the bow shield, never facing the direction of travel. The glazing shows engineered interiors: structure, machinery, galleries, bridges and tiny white robots at work; never lounges, furniture, shops or hotel atria.
LOOK:
1. Bold and megalithic, not conservative: a few colossal slabs, blocks, wedges and monoliths in a striking, unusual composition, never a plain tower of cylinders, never a plain cigar or tube.
2. Our own elegant voxelization: large clean forms with sharp edges, finished with crisp stepped plates, voxel setbacks and block-code panels, the same family as the attached white robot. Like the attached terraced slab ship. Never greeble clutter, never steampunk, never stone.
3. Pale white and pale-grey hull, deep dark recesses and slots, a little warm light from the few openings, cold white edge lights.
NO plants, no trees, no gardens, no greenery anywhere: there is no biology aboard. No humans. No text, no labels, no logos. Deep space background with stars and a distant star.`;

const SHEET = 'A presentation sheet, no text: (left, large) the whole ship in space from its most telling angle, the direction of travel clear from the bow shield; (middle) the same ship from another angle; (right) a close view of one of its great glazed spaces open to space: engineered structure and machinery, tiny robots at work for scale.';

export const concepts = [
  {
    id: 'henge', section: 'structure', title: 'Henge: a ring of monoliths round a void',
    place: 'Colossal monolith slabs standing in a ring round a hollow core open to space.',
    brief: 'The main body is a ring of colossal monolith slabs standing round a hollow central void, like standing stones round an axis that points in the direction of travel. The transit spine runs through the void, joined to the slabs by bridges and cross-beams; glazed halls span between neighbouring slabs, so from inside you look across the void to the other monoliths and out to the stars. The bow shield spans the front of the ring; the tanks close it at the rear, and drives in side pods on pylons angle their nozzles outward.',
  },
  {
    id: 'twin', section: 'structure', title: 'Split towers with a glazed canyon',
    place: 'Two or three huge slab towers side by side, with a glazed canyon between them.',
    brief: 'The ship splits into two or three colossal slab hulls of different sizes lying side by side, joined by massive bridges and a shared bow shield, with a pulling drive held far ahead on pylons, its nozzles angled outward past the hulls. Between them runs a deep canyon roofed and walled in transparent shields: a vast glazed canyon with galleries, bridges and the transit spine running through it, open to the stars at its ends.',
  },
  {
    id: 'twist', section: 'structure', title: 'Twisting stack of slabs',
    place: 'Slab stages rotated progressively round the spine.',
    brief: 'The ship is a chain of colossal slab stages along its spine, each turned a few degrees further round the spine than the one before, so the whole ship twists. Where a stage overhangs the next, the overhang shelters a terrace under a glass canopy, and the slots between stages are glazed galleries. The twist makes every stage face a different direction, each with its own down.',
  },
  {
    id: 'branch', section: 'structure', title: 'Branching monoliths',
    place: 'A trunk with huge slab branches angling outward, glazed halls at their ends.',
    brief: 'A colossal trunk runs the length of the ship, and huge monolithic slab branches angle outward from it in every direction at different points, like a tree of monoliths. At the ends of the branches stand glazed halls open to space (the embassy hall, observation decks, launch bays); the radiator vanes stand between the rear branches; the bow shield spans the front branches like a canopy.',
  },
  {
    id: 'nave', section: 'structure', title: 'Hollow cathedral with a glazed nave',
    place: 'A megalithic tower whose middle is a vast glazed nave open to space.',
    brief: 'A massive, terraced slab hull whose middle is hollowed out into a vast nave hundreds of metres tall, walled on two sides by colossal plasma windows and transparent nano-matter between the structural slabs, with galleries, bridges and the transit spine crossing it. This is the embassy\'s meeting hall, facing outward. Fore and aft of it, the solid megalithic masses of the rest of the ship.',
  },
  {
    id: 'sprawl', section: 'structure', title: 'Sprawl: a flat constellation of masses',
    place: 'A wide, flat ship: colossal blocks spread in a broad plane, joined by bridges and trusses.',
    brief: 'Not long at all: the ship is a wide, flat constellation of colossal blocks and slabs spread in a broad plane behind a very wide bow shield, joined by massive bridges, trusses and glazed corridors, some blocks rotated so their floors face other ways. Uneven sizes: a few huge masses and many smaller ones. It looks like a floating megalithic city-structure, not a vehicle.',
  },
  {
    id: 'offset', section: 'structure', title: 'Offset stack of cantilevered blocks',
    place: 'Colossal blocks stacked offset in different directions, overhangs glazed.',
    brief: 'The ship is a stack of colossal blocks, each pushed off-centre in a different direction from the one before, so it cantilevers out on every side. Each overhang shelters a glazed space open to space (hangars with plasma-window doors, terraces under glass, observation decks); deep glazed slots run between blocks. Dramatic, unusual, but coherent and balanced round the spine.',
  },
].map((c) => ({ ...c, refs: REFS }));

export function prompt(c) {
  return `${SHIP}

THIS CONCEPT: ${c.title}. ${c.place}
VIEW: ${SHEET}
${c.brief}`;
}
