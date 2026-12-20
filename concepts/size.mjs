// Body size and shape (design session 2026-12-19): the envoy starts small with liquid gaps, grows in size
// classes from the inside out, may carry one oversized part, and grafts salvaged parts in the field.
//   node concepts/codex.mjs --set size

const ROBOT = `THE ROBOT: the attached reference robot is our player character, the envoy: slim adult proportions, pale plates over a dark graphite frame, a small head with a dark visor, thin white light strips on chest, forearms and shins. Elegant design built with visible voxelization (small cubes, refined, never chunky or toy-like). Use the reference ONLY for the robot's design; ignore its background, floor and lighting.
NANO-MATTER: where the envoy has no real part yet, the gap is filled with nano-matter that looks like a thick liquid made of tiny shining cubes: a glossy silver-white mass of small loose squares that seem to slowly flow and slide over each other, with soft energy light between them, holding the shape of the missing limb or plate.`;

const RULES = `MATERIALS MUST READ AS ENGINEERED: satin alloy with crisp machined edges, matte ceramic, copper only where it does a job, clear sapphire. Parts join the body at standard quick-change coupling rings (a flat machined ring with a lock collar and small power and data contacts).
NEVER: text, letters, numbers, logos, labels, arrows with words, UI panels, rulers with numbers; wood; stone; cartoon or toy style; steampunk, brass ornament, rivet rows, dials; humans; plants. Effects (sparks, energy, light) are light around solid metal, never cubes.
STYLE: detailed, realistic concept art for a game, crisp, readable, evenly lit.`;

const SHEET = 'A clean presentation sheet on a plain dark neutral background (deep graphite, faint floor reflection), evenly lit with soft rim light.';

export const concepts = [
  {
    id: 'lineup', title: 'Size classes, to scale',
    brief: `${SHEET} FIVE full-body versions of the envoy standing in a row on the same floor line, front three-quarter view, drawn EXACTLY TO SCALE with each other; their heights must be in the ratio 1.2 : 1.2 : 1.8 : 2.6 : 3.5 (left to right), so the last one is almost three times as tall as the first. Faint thin horizontal light lines on the dark backdrop behind them, evenly spaced, make the height differences easy to read.
1. THE START, small (1.2): the reference robot's design but small and slight, several parts missing: one forearm, one shin and part of the chest are nano-matter (see NANO-MATTER).
2. SMALL AGILE, late game (1.2): the same small size, now complete in refined light parts: slender, light plates, a compact power cell, poised on its toes, quick and nimble.
3. MEDIUM (1.8): exactly the reference robot.
4. TALL SLIM (2.6): long limbs and a narrow torso, light plating, long reach, elegant and agile, like a fencer.
5. HUGE TANK (3.5): the same design language scaled into a massive heavy build: broad thick torso, very heavy legs with wide feet, thick ceramic plates, a large power store on its back, heavy radiator fins; slow and immovable, but still clearly the envoy (pale plates, dark frame, visor, white light strips).`,
  },
  {
    id: 'growth', title: 'Growing from the inside out',
    brief: `${SHEET} FOUR panels side by side showing one envoy growing over time, all at the same camera scale so its size visibly changes:
1. SMALL START with ONE OVERSIZED ARM: a small 1.2 m envoy with nano-matter gaps (see NANO-MATTER); its right arm is a much too big, worn industrial arm salvaged from a worker robot, joined at the shoulder by a crude improvised adapter of nano-matter around a mismatched coupling; the body leans to that side, lopsided, the heavy arm hanging low.
2. BIGGER SPINE, SMALL LEGS: the torso and pelvis are now a size bigger (1.8 m class), but it still stands on its small thin legs, which strain: knees bent, small sparks and red heat glow at the knee actuators, the stance heavy and sagging.
3. MATCHING LEGS: medium legs now fitted; it stands straight and balanced at 1.8 m; the once-oversized arm now fits properly at its coupling; only small nano-matter seams remain.
4. LATE: a large, complete, refined build, around 2.6 m, all parts matching, powerful and balanced, a weapon docked on its back mount.`,
  },
  {
    id: 'graft', title: 'Grafting a part in the field',
    brief: `${SHEET} TWO moments side by side in a dim industrial ship corridor:
1. A small envoy (1.2 m, some nano-matter gaps, see NANO-MATTER) kneels over a destroyed small scrap robot (crude, rusty, welded, red eye lights dark) and pulls the robot's forearm off at its coupling ring.
2. Seconds later: the envoy stands and the salvaged forearm is now on its own elbow: thin glowing threads of nano-matter crawl from the envoy's body over the worn part, filling its cracks with bright silver and tracing fine white light lines along it, so the rusty scrap part now looks reinforced and alive, clearly stronger than on its old owner.`,
  },
  {
    id: 'loadchain', title: 'How the body carries itself',
    brief: `${SHEET} An envoy (1.8 m) stands in a station cradle while the station projects a large faint translucent light-diagram of its body next to it: the robot's skeleton drawn in glowing lines, with the core in the chest as a bright node and the flow of load running from the core down the spine, through the pelvis and into both legs, and out from the torso into the arms and head, like a branching tree. Most of the lines glow calm cold white, but the LEFT LEG of the diagram glows warning red and pulses, because it is overloaded: the real robot's left leg is visibly a smaller, thinner leg than the rest of its body. No text or symbols in the diagram, only lines and nodes.`,
  },
];

export function prompt(c) {
  return `Concept art for VoxelClash, a co-op action RPG on a vast robot-crewed starship. The player's robot body grows by fitting parts salvaged from robots and machines.

THIS SHEET: ${c.title}.
${ROBOT}
${c.brief}
${RULES}`;
}
