// Weapons built from parts (design session 2026-12-19): one sheet per weapon, the assembled
// weapon in use plus its parts laid out, each part in a light and a heavy variant to show the
// trade-offs. For the user to approve before the doc section is written.
//   node concepts/codex.mjs --set weapons      node concepts/board.mjs --set weapons

const ROBOT = `THE ROBOT: copy the attached reference robot exactly, our player character: slim adult proportions, pale plates over a dark graphite frame, a small head with a dark visor, thin white light strips on chest, forearms and shins. Elegant design built with visible voxelization. Use the reference ONLY for the robot's design; ignore its background, floor and lighting.`;

const SHEET = `A clean weapon design sheet on a plain dark neutral background (deep graphite, faint floor reflection), evenly lit like product photography with soft rim light. LAYOUT: on the left, about 40 percent of the width, the robot holding or using the assembled weapon in a strong action pose, full body, seen from a three-quarter view. On the right, the same weapon taken apart: its parts laid out in a neat exploded row from where it couples to the robot outward, and under each part a second, alternative version of that part (the upper row light and fast versions, the lower row heavy and powerful versions), so the trade-offs are visible. No text, no labels, no numbers, no arrows with words.`;

const RULES = `ENGINEERING: the weapon is a real device assembled from separate, swappable parts. Every part is a sealed, precisely machined module with a standard quick-change coupling ring at its joints (a flat machined ring with a lock collar and small power and data contacts), the same coupling on every part, so it is obvious the parts come apart and fit together. The weapon attaches to the robot's forearm or hand through the same coupling. Parts read as one family with the robot: pale ceramic and satin gunmetal plates over dark frames, stepped plates and small voxel blocks, thin white or cyan light strips showing power. Materials engineered: satin alloy with crisp machined edges, matte ceramic, copper only where it does a job (coil windings seen through slots), clear sapphire for lenses and windows.
NEVER: text, letters, numbers, logos; wood; stone; cartoon or toy style; chunky or bulky blocky forms; steampunk, brass ornament, rivet rows, dials; fantasy blades or magic glow; the weapon changing shape. Effects (lightning, laser light, heat) are light around solid metal, never cubes.
STYLE: detailed, realistic concept art for a game, crisp and readable.`;

export const concepts = [
  {
    id: 'wire', title: 'Monofilament wire', place: 'Replaces the sword. Parts: grip drive, reel, filament, tip weight; top row light, bottom row heavy.',
    brief: `THE WEAPON: a monofilament whip-blade that replaces a sword. A short handle with a grip drive (a compact motor that snaps the wire out and back) and a reel housing; from its tip a nearly invisible filament, shown only as a thin bright line catching the light in a long curved arc as the robot whips it like a blade with a fully extended arm, slicing a metal pipe cleanly. At the end of the filament a small weighted tip, a dense polished slug.
PARTS (left to right): grip drive and handle (light: slim fast motor; heavy: larger high-torque motor); reel housing (light: small reel, short reach; heavy: large reel, long reach); filament (light: hair-thin, glittering; heavy: thicker braided nanothread, duller); tip weight (light: tiny needle tip; heavy: big dense slug).`,
  },
  {
    id: 'pinch', title: 'Magnetic pinch', place: 'Replaces the mallet. Parts: haft, switch, capacitor bank, coil head; top row light, bottom row heavy.',
    brief: `THE WEAPON: a two-handed hammer whose head is an electromagnetic forming coil: a thick ring of copper windings in a heavy sealed housing with a hollow throat. The robot swings it into an enemy robot's arm; at the moment of impact a bright ring of blue-white light flashes round the coil and the metal limb inside the ring visibly crushes inward, crimped like a squeezed can. Behind the head along the haft sits a capacitor bank (a stacked block of flat capacitor cells with a light bar showing charge) and a switch module.
PARTS (left to right): haft (light: short slim haft; heavy: long thick haft for reach and swing weight); switch module (light: small fast-recharging solid-state switch; heavy: big high-current switch); capacitor bank (light: two cells; heavy: a long stack of many cells); coil head (light: small tight coil for focused crushing; heavy: wide coil with a big throat).`,
  },
  {
    id: 'laser', title: 'Ablation laser', place: 'Replaces the laser gun. Parts: pulse former, diode stack, optics, heat sink; top row light, bottom row heavy.',
    brief: `THE WEAPON: a forearm-mounted pulsed laser that shoves targets by vaporising their surface. The robot fires it at an enemy robot: a short bright pulse, a white-hot flash and a jet of glowing vapour blasting off the target's armour plate, which knocks the target backwards without the beam touching it. The gun: a diode stack body (a sealed block of laser diode modules behind slotted windows glowing faintly), a pulse former, an optics barrel with a sapphire lens at the muzzle, and a finned heat sink glowing dull red from use.
PARTS (left to right): pulse former (light: small, high fire rate; heavy: large, slow but big pulses); diode stack (light: few diode modules; heavy: long stack of many); optics (light: narrow barrel with a small lens for a tight focused beam; heavy: wide barrel with a big lens for a wide push); heat sink (light: small fins; heavy: large radiating fin array).`,
  },
  {
    id: 'charges', title: 'Lightning charges', place: 'Replace the mines. Parts: launcher rack, casing, charge cells, guide-laser ring; top row light, bottom row heavy.',
    brief: `THE WEAPON: throwable lightning charges carried in a launcher rack on the robot's hip or back. The robot has just thrown one into a group of enemy robots in a room with air: the charge sits on the floor, several thin guide lasers fan out from it to nearby metal (enemy robots, a wall rail), and bright branching lightning follows each laser path exactly, arcing between them. Each charge is a compact sealed puck or short cylinder: charge cells inside, a ring of small guide-laser emitters, an outer casing.
PARTS (left to right): launcher rack (light: small rack holding three charges; heavy: big rack holding eight); casing (light: small light puck, thrown far; heavy: large heavy cylinder, thrown short); charge cells (light: one cell; heavy: stacked cells); guide-laser ring (light: three emitters, short reach; heavy: many emitters, long reach).`,
  },
  // Round 2 (user: how does the whip look in play, and what happens when the line snags partway?)
  {
    id: 'whip-lash', title: 'Whip: a clean lash in the open', seq: true,
    place: 'Gameplay frames from the game camera: wind-up, lash, crack at full reach, pull back.',
    brief: `FOUR PANELS in a row, the same view in each: the high three-quarter game camera looking down at about 55 degrees on an open dark metal deck, like an isometric action RPG. The robot fights two enemy robots (dark graphite frames, worn pale plates, small red eye lights), one close to it and one about five metres away.
1: wind-up: the robot draws its arm back; the filament trails behind it from the wrist unit as a thin bright line with tiny glints.
2: the lash: the arm snaps forward; a travelling loop (the bend of the whip wave) runs out along the line, which unrolls in a long curve across the deck.
3: the crack at full reach: the weighted tip arrives at the FAR enemy at high speed, leaving a short bright curved light streak along its path, and opens a thin glowing groove across that enemy's shoulder plate with a spray of sparks; the CLOSE enemy is only brushed by the slow inner part of the line, a faint scratch.
4: the pull back: the line retracts into the wrist reel in a loose curve; the far enemy staggers with a scored plate, still standing.
The filament must READ from this camera: a thin bright line with a soft glow, glints along it, and a fading light trail along the tip's path.`,
  },
  {
    id: 'whip-snag', title: 'Whip: the line snags partway', seq: true,
    place: 'What happens when the middle of the line hits something before the tip arrives.',
    brief: `TWO ROWS of three panels, the same high three-quarter game camera in each, looking down at about 55 degrees, like an isometric action RPG.
TOP ROW, snag on a column: 1: the robot lashes toward an enemy, but a thin metal column stands between them, partway along the line; 2: the middle of the line catches on the column; the part beyond it swings round the column fast on a short radius, the tip accelerating, and wraps two tight coils round it, scoring a shallow bright ring groove into the column; 3: the robot yanks the line free, the column left with a thin bright spiral scratch, the enemy untouched.
BOTTOM ROW, snag on an enemy: 1: the robot lashes at a far enemy, but a nearer enemy robot steps into the line; 2: the line catches on the near enemy's arm and the part beyond whips round it, coiling round its upper arm and torso in tight loops, shallow cuts glowing along every loop; 3: the robot pulls the line tight, and the coils saw deeper into the trapped enemy's arm while it struggles, sparks along the wraps.
The filament must READ from this camera: a thin bright line with a soft glow and glints.`,
  },
  // Round 3: the laser again (round 1: the gun too small, the four parts looked like one box)
  {
    id: 'laser-b', title: 'Ablation laser, second pass', place: 'Replaces the laser gun. A bigger forearm gun; four parts with clearly different shapes; top row light, bottom row heavy.',
    brief: `THE WEAPON: a forearm-mounted pulsed laser that shoves targets by vaporising their surface. It is BIG and clearly visible: it sheathes the whole forearm and reaches well past the fist, as long as the robot's forearm and hand together, like a heavy gauntlet-cannon, coupled to the forearm by a quick-change coupling ring. The robot fires it at an enemy robot about four metres away: a short, intense white pulse; at the impact point on the enemy's chest plate a white-hot flash and a cone of glowing vapour jetting back OFF the plate toward the shooter, and that recoil of vapour knocks the enemy backwards off its feet, sliding across the floor. The beam itself is a brief thin bright line.
THE FOUR PARTS MUST HAVE CLEARLY DIFFERENT SHAPES (never four similar boxes):
- PULSE FORMER (nearest the elbow): a flat, squat slab like a thick book, with a stack of thin plate capacitors visible edge-on through a slot and a light bar showing charge. Light: thin slab; heavy: thick slab with many plates.
- DIODE STACK (along the forearm): a long narrow prism with rows of small square laser-diode chips glowing violet-white behind long slotted windows. Light: short, two rows; heavy: long, many rows.
- OPTICS (past the fist): a round cylindrical barrel ending in a large clear sapphire lens, with focusing rings. Light: slim barrel, small lens (tight beam); heavy: wide short barrel with a big lens (wide push).
- HEAT SINK (on top and sides): an open array of thin dark radiating fins, glowing dull red at their roots after firing. Light: a few short fins; heavy: a big fan of long fins.`,
  },
];

const SEQ = `A gameplay storyboard sheet: numbered-order panels left to right (no numbers drawn), each a clean frame of the same moment-to-moment action, separated by thin dark gutters. No text, no labels, no numbers, no arrows with words.`;

export function prompt(c) {
  if (c.seq) return `Concept art for VoxelClash, a co-op action RPG on a vast robot-crewed starship. The weapon is a monofilament whip: a near-invisible filament snapped out from a compact grip-drive and reel unit on the robot's wrist, with a small dense weighted tip.

THIS SHEET: ${c.title}.
${SEQ}
${ROBOT} Here the robot is small in each panel, seen from the game camera.
${c.brief}
${RULES}`;
  return `Concept art for VoxelClash, a co-op action RPG on a vast robot-crewed starship. Weapons are built from parts salvaged from robots and machines.

THIS SHEET: ${c.title}.
${SHEET}
${ROBOT}
${c.brief}
${RULES}`;
}
