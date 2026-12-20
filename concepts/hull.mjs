// The ship's exterior LOOK (not its shape): the same simple megalithic composition in every
// image, so only surface, colour, light and detail change. User: shapes come from the generator;
// we need to close on how the outside looks.

const REFS = ['out/tower/03-tower-terraced.png'];
const REFS_B = ['out/hull/02-look-dark.png'];

const SAME = `THE SAME COMPOSITION IN EVERY IMAGE (do not change it): a section of an interstellar ship crewed by robots, seen from outside at a three-quarter angle, filling the frame: three colossal offset megalithic blocks, each hundreds of metres across, stacked off-centre so they cantilever over each other; a deep slot between two of them; one great glazed space open to space under an overhang (plasma windows and transparent nano-matter in slim frames, lit engineered interior with machinery and tiny white robots); a hangar bay door; a monumental drive at the back right (a long armoured pylon ending in a cage of huge superconducting rings round a deep bell, switched off, a faint cold glow inside, no plume); two thin flat radiator vanes standing out into space; the edge of the bow shield at the far left (a heavy plate with a violet-white dust-crystal lattice glowing in front of it). Deep space with stars and a distant star behind.
ALWAYS: a vessel and a machine, never a building (no rows of lit windows, no balconies, no visible floor bands); massive, mostly closed faces; our own elegant voxelization: large clean forms with sharp edges, finished with crisp stepped plates and voxel setbacks, the same family as the attached white robot; never greeble clutter, never steampunk, never stone; no plants; no text, no labels, no logos.
SCALE: detail sparse against the huge faces, so the size reads; close to the glazed space the detail becomes dense and fine.`;

export const concepts = [
  {
    id: 'look-pale', section: 'structure', title: 'Look A: pale ceramic',
    place: 'Pale white and pale-grey ceramic and nano-matter, like the terraced ship you liked.',
    brief: 'THE LOOK: pale white and pale-grey ceramic and nano-matter plating, stepped in crisp voxel terraces, like the attached terraced ship. Deep dark recesses and slots. Cold white edge lights tracing the block edges; a little warm light only from the few openings. Calm, peaceful, built to meet another species.',
  },
  {
    id: 'look-dark', section: 'structure', title: 'Look B: dark titanium, pale inserts',
    place: 'Near-black blue-grey titanium with pale ceramic inserts, the hull look written in the design doc.',
    brief: 'THE LOOK: near-black blue-grey titanium and dark nano-matter plating with pale ceramic inserts set into it in stepped voxel bands. Thin cold white edge strips, faint blue-white lights. The glazed space glows warm against the dark mass. Heavy, quiet, monumental.',
  },
  {
    id: 'look-twotone', section: 'structure', title: 'Look C: pale masses in dark frames',
    place: 'Two-tone: pale ceramic masses held in dark structural frames.',
    brief: 'THE LOOK: two-tone. The great masses are pale ceramic and nano-matter; the structure that holds them (frames, ribs, the joints between blocks, the drive pylon, the radiator roots) is dark gunmetal and blackened alloy, so the ship reads as pale monoliths set in a dark engineered skeleton. Cold white edge lights on the pale masses, thin amber lights along the dark frames.',
  },
].map((c) => ({ ...c, refs: REFS }));


const LOOK_B = 'THE LOOK (chosen): near-black blue-grey titanium and dark nano-matter plating, with pale ceramic inserts set in as CRISP GEOMETRIC BANDS AND PLATES: straight-edged stripes, stepped rectangles and chevrons that follow the voxel steps, never irregular patches or camouflage shapes. Thin cold white edge strips, faint blue-white lights. The openings glow warm against the dark mass. Heavy, quiet, monumental. Like the attached dark ship, but with geometric inserts.';

export const detail = [
  {
    id: 'ext-hero', section: 'structure', title: 'Look B, corrected',
    place: 'The same composition in the chosen look, with the pale inserts as crisp geometric bands.',
    brief: LOOK_B,
  },
  {
    id: 'ext-kit', section: 'structure', title: 'Exterior detail kit',
    place: 'Every kind of exterior part in the chosen look, on one sheet.',
    view: 'A clean presentation sheet on a plain dark background, items in a grid of 4 columns by 3 rows, each lit the same way, three-quarter view, no text: (1) hull plating seen from kilometres away (huge plain faces, a few bands); (2) the same plating from a few hundred metres (stepped plates, insert bands, edge lights); (3) the same plating at robot scale with a small robot standing on it (fine panel seams, block codes, handholds, a light strip); (4) a great glazed space: plasma window and transparent nano-matter in a slim dark frame, a lit engineered interior; (5) a hangar bay door, closed and half open; (6) a drive nozzle: a cage of superconducting rings round a deep bell, off; (7) a radiator vane root where a thin dark vane joins the hull; (8) the edge of the bow shield with the violet-white lattice in front; (9) a sensor array; (10) a docking cradle with a lander in it; (11) the joint where two megalithic blocks meet, a deep seam with a bridge across; (12) a maintenance hatch and a service crawlway on the hull with a robot.',
    brief: LOOK_B,
  },
  {
    id: 'ext-states', section: 'structure', title: 'Exterior in three states',
    place: 'Four exterior parts as built, after centuries, and converted by SOLUS.',
    view: 'A clean presentation sheet on a plain dark background, 4 rows by 3 columns, no text. Rows: a stretch of hull plating with an insert band; a glazed space; a hangar bay door; a drive nozzle. Columns, left to right: as built (crisp, lit); after centuries (dust-pitted, scorched, missing plates, dead lights, the robots\' patches of torch-cut plate and scaffolds); converted by SOLUS (dark angular war structures and weapon housings grown over it, sharp black plates, thin red lights, clearly a different and hostile hand from the elegant original).',
    brief: LOOK_B,
  },
].map((c) => ({ ...c, refs: REFS_B }));

export function prompt(c) {
  return `${SAME}

THIS CONCEPT: ${c.title}. ${c.place}
${c.brief}`;
}
