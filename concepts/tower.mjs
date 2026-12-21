// The ship's exterior, second round: from the user's own ship references (concepts/ref/ships,
// git-ignored). The ship stands as a tower: down points toward the stern.

const REFS = ['ref/ships/tower-bundle.jpg', 'ref/ships/tower-flange.jpg', 'ref/ships/ring-spine.jpg', 'ref/ships/terraced-hull.jpg'];

const SHIP = `THE SHIP: an interstellar first-contact ship, about 3 km tall and 0.35 to 0.55 km across, crewed only by robots (no humans). It has coasted for centuries; the drive fires only at departure and arrival. Gravity inside comes from gravity machines and "down" points toward the stern, so the ship is a TOWER: show it standing upright, bow at the top, drive at the bottom, its decks stacked across its height.
FROM TOP (bow) TO BOTTOM (stern): the bow dust shield (a broad heavy cap with a violet-white glowing dust-crystal lattice held a gap above it, scorched by centuries of dust; a huge superconducting scoop loop); sensors; the embassy, archive and launch bays, where landers dock and big doors open outward; planet machines in sealed storage and spares vaults; the core, deepest and most shielded (the minds' data centres); crew decks, dormitories and towns; fabrication, recycling and matter stores; fuel tanks and antimatter traps (the largest volumes); engineering (power, flywheels, coolant) with droplet radiators (booms spraying sheets of glowing orange droplets); the antimatter drive with its magnetic nozzle at the very bottom. A transit spine runs the whole height, its channel glowing orange.
LOOK, IN ORDER OF IMPORTANCE:
1. Megalithic: a few colossal masses (bundled towers, slabs, a great flange), crushing scale, long unbroken faces; detail sparse at this distance against huge planes.
2. Our own elegant voxelization: smooth large forms with sharp edges, finished with crisp stepped plates, voxel setbacks and block-code panels, the same family as the attached white robot. Never a cluttered greeble mess, never steampunk, never stone.
3. The original ship is pale: white and pale-grey ceramic and nano-matter hull, deep dark recessed bands and slots between masses, orange glowing channels and ports, thin cold-white edge lights. A peaceful ship built for meeting another species.
Deep space background with stars and a distant star; no planet. No text, no labels, no logos, no people.
REFERENCES: the first attached picture is our robot: the family style. The other attached pictures are ship references the user likes. Take from them: the upright tower of bundled columns, the great flange or disc partway up with pods hanging below, the glowing orange spine channel, the structural rings and gantries round the body, and the terraced layered plating. Do not copy any of them, and never reproduce their text or logos.`;

const SHEET = 'A presentation sheet, no text: (left, large) the whole ship standing upright, three-quarter view from slightly below; (middle) its silhouette from the side; (right) a cutaway down its height showing the inside: decks stacked across the height, big halls spanning several decks, the tanks, the core, the shafts and the transit spine.';

export const concepts = [
  {
    id: 'tower-bundle', section: 'structure', title: 'Tower of bundled masses',
    place: 'The whole ship, as built: a tower of colossal bundled columns with a great flange.',
    brief: 'The body is a bundle of colossal columns of different heights rising round the transit spine, like a cathedral of towers, each column a section mass with flat faces and stepped voxel setbacks. Partway up, a great flange or disc (the embassy and launch decks) where landers dock round its rim; pods hang beneath it (planet machines). Lower, the fuel and antimatter tanks are a tight bundle of huge cylinders; engineering is a band of radiator booms with glowing orange droplet sheets; the drive at the bottom.',
  },
  {
    id: 'tower-rings', section: 'structure', title: 'Tower with structural rings',
    place: 'The whole ship, as built: the bundled tower held by great structural rings and gantries.',
    brief: 'The same pale tower of bundled masses, held together at intervals by great structural rings and gantries that wrap the body, carrying the radiator booms, the trunks and the docking arms, with lights along them; the superconducting scoop loop at the top as the largest ring. The rings mark the sections, so the ship reads as stacked stages.',
  },
  {
    id: 'tower-terraced', section: 'structure', title: 'Tower with terraced plating',
    place: 'The whole ship, as built: the tower faces stepped in great terraces of layered plating.',
    brief: 'The same pale tower, its faces stepped back in great terraces and setbacks of layered plating as it rises, deep slots and trenches between the masses where orange light glows from inside, bridges and gantries spanning the trenches. Long, low, layered and monumental.',
  },
  {
    id: 'tower-today', section: 'structure', title: 'The tower today: centuries and SOLUS',
    place: 'The same ship as it is when the player wakes: centuries of disarray, and SOLUS\'s conversions.',
    brief: 'The pale tower of bundled masses, flange and rings, centuries later: the bow cap scorched black, panels missing, many lights dead, the robots\' patches and scaffolds on the hull. Spreading over parts of it, SOLUS\'s conversions: dark, angular war structures and weapon housings grown over the launch bays, the labs and the contact decks, with thin red lights, clearly a different hand from the elegant original. The contrast between the pale peaceful ship and the dark war growth must read at a glance.',
  },
].map((c) => ({ ...c, refs: REFS }));

export function prompt(c) {
  return `${SHIP}

THIS CONCEPT: ${c.title}. ${c.place}
VIEW: ${SHEET}
${c.brief}`;
}
