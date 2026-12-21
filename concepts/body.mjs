// Body plans and the salvaged look (design session 2026-12-19): the frame sets the body plan (biped, spider, treads)
// with free mounts on top; salvaged parts make a mishmash early that the envoy's light lines claim, and builders'
// parts bring the clean reference look late.
//   node concepts/codex.mjs --set body

const ROBOT = `THE ROBOT: the attached reference robot is our player character, the envoy, as it looks when built from the best parts: slim adult proportions, pale plates over a dark graphite frame, a small head with a dark visor, thin white light strips on chest, forearms and shins. Elegant design built with visible voxelization (small cubes, refined, never chunky or toy-like). Use the reference ONLY for the robot's design; ignore its background, floor and lighting.
NANO-MATTER: where the envoy has no real part yet, the gap is filled with nano-matter that looks like a thick liquid made of tiny shining cubes: a glossy silver-white mass of small loose squares, soft energy light between them, holding the shape of the missing limb or plate.
SALVAGED PARTS: parts taken from other robots keep their old owner's shape and material: crude rusty scrap-robot parts (torch-cut plate, welds, orange rust), scuffed gunmetal industrial parts from worker and hauler robots, dark angular war parts with red accents. On the envoy, every fitted part is claimed: thin white light lines and fine silver seams of nano-matter are traced over it, so mismatched parts still read as one robot.`;

const RULES = `MATERIALS MUST READ AS ENGINEERED: satin alloy with crisp machined edges, matte ceramic, copper only where it does a job, clear sapphire. Parts join the body at standard quick-change coupling rings (a flat machined ring with a lock collar and small power and data contacts).
NEVER: text, letters, numbers, logos, labels, arrows with words, UI panels; wood; stone; cartoon or toy style; steampunk, brass ornament, rivet rows, dials; humans; plants; animal heads or faces. Effects (sparks, energy, light) are light around solid metal, never cubes.
STYLE: detailed, realistic concept art for a game, crisp, readable, evenly lit.`;

const SHEET = 'A clean presentation sheet on a plain dark neutral background (deep graphite, faint floor reflection), evenly lit with soft rim light.';

export const concepts = [
  {
    id: 'plans', title: 'Body plans',
    brief: `${SHEET} FOUR versions of the envoy side by side, three-quarter view, all about the same overall size. Every one has the SAME upper body: the envoy's torso, head with visor and two arms (from the reference). Only what is below the waist, and what is mounted on top, changes:
1. BIPED: the reference robot on two legs, light and agile, mid-stride.
2. SPIDER: the envoy's torso and arms mounted upright on a low six-legged walking frame (like a hexapod walking robot): six jointed legs with flat magnetic feet, three planted and three lifted mid-step; very stable.
3. TREADS: the envoy's torso and arms on a low, heavy tracked base with two wide caterpillar tread units, like a small tank; braced, heavy, unshakeable.
4. BIPED WITH FREE MOUNTS: the biped with extra gear hung on free couplings: a second, smaller pair of arms on the lower torso, a broad shield arm on one shoulder, and a long segmented tail on the lower back ending in a whip filament reel.`,
  },
  {
    id: 'lineup', title: 'Sizes and the salvaged look, to scale',
    brief: `${SHEET} FOUR full-body envoys standing in a row on the same floor line, drawn EXACTLY TO SCALE, heights in the ratio 1.2 : 1.8 : 2.6 : 3.5 (left to right). Faint evenly spaced horizontal light lines on the backdrop make the heights easy to compare.
1. EARLY (1.2): small and slight, a real MISHMASH: one forearm is a rusty scrap-robot forearm, one thigh a scuffed gunmetal worker-robot part, a mismatched chest plate; the remaining gaps are nano-matter (see NANO-MATTER). White light lines are traced over every salvaged part.
2. MID (1.8): mostly real parts from different makers, still visibly mismatched in shape and colour (gunmetal industrial legs, one dark angular war arm with red accents, pale plates elsewhere), all claimed by the envoy's white light lines and silver seams.
3. LATE TALL SLIM (2.6): built from the builders' parts: exactly the reference style, long and elegant, pale ceramic and white light strips.
4. LATE HUGE TANK (3.5): massive and heavy, mostly the builders' pale ceramic with a few heavy gunmetal industrial pieces (huge legs, a big power store on the back, radiator fins); still clearly the envoy.`,
  },
  {
    id: 'ages', title: 'One build at three ages',
    brief: `${SHEET} THREE versions of the SAME medium biped envoy side by side, same pose and the same silhouette (the same kinds of part in the same places), showing how its look changes:
1. RAW SALVAGE, just grafted: a mismatched robot of rusty scrap-robot parts, scuffed gunmetal industrial parts and one dark angular war part, each in its old owner's colours; nano-matter fills the seams between them; only faint traces of light.
2. CLAIMED: the same parts, same shapes and materials, but now thin white light lines and fine silver nano-matter seams are traced over every part, cracks filled with silver, rust partly sealed; clearly one robot now, though still mismatched.
3. BUILDERS' PARTS: the same silhouette rebuilt entirely from the builders' parts: exactly the reference style, pale ceramic over a dark frame, white light strips, refined and elegant.`,
  },
  {
    id: 'growth', title: 'Growing from the inside out',
    brief: `${SHEET} FOUR panels side by side showing one envoy growing over time, all at the same camera scale so its size visibly changes. All of its parts are salvaged and mismatched (see SALVAGED PARTS) until the last panel:
1. SMALL START with ONE OVERSIZED ARM: a small 1.2 m envoy with nano-matter gaps; its right arm is a much too big, worn gunmetal worker-robot arm joined at the shoulder by a crude improvised adapter of nano-matter around a mismatched coupling; the body leans to that side, lopsided.
2. BIGGER SPINE, SMALL LEGS: the torso and pelvis are now a size bigger, built from mismatched salvage, but it still stands on its small thin legs, which strain: knees bent, small sparks and red heat glow at the knee actuators.
3. MATCHING LEGS: heavy salvaged legs now fitted; it stands straight and balanced at 1.8 m; the once-oversized arm now fits its coupling; still a mishmash of makers, all traced with white light lines.
4. LATE: a large, complete 2.6 m build mostly of the builders' pale parts with one or two salvaged industrial pieces kept, powerful and balanced, a weapon docked on its back mount.`,
  },
];

export function prompt(c) {
  return `Concept art for VoxelClash, a co-op action RPG on a vast robot-crewed starship. The player's robot body grows by fitting parts salvaged from robots and machines.

THIS SHEET: ${c.title}.
${ROBOT}
${c.brief}
${RULES}`;
}
