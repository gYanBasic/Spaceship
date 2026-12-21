// Progression overview (design session 2026-12-19): pictures for the doc's Progression tab, so the
// body side of progression is shown, not told. Same robot reference as every set.
//   node concepts/codex.mjs --set progression

const ROBOT = `THE ROBOT: the attached reference robot is our player character, the envoy: slim adult proportions, pale plates over a dark graphite frame, a small head with a dark visor, thin white light strips on chest, forearms and shins. Elegant design built with visible voxelization (small cubes, refined, never chunky or toy-like). Use the reference ONLY for the robot's design; ignore its background, floor and lighting.`;

const RULES = `MATERIALS MUST READ AS ENGINEERED: satin alloy with crisp machined edges, matte ceramic, copper only where it does a job, clear sapphire. Parts join the body at standard quick-change coupling rings (a flat machined ring with a lock collar and small power and data contacts).
NEVER: text, letters, numbers, logos, labels, arrows with words, UI panels; wood; stone; cartoon or toy style; steampunk, brass ornament, rivet rows, dials; humans; plants. Effects (sparks, energy, light) are light around solid metal, never cubes.
STYLE: detailed, realistic concept art for a game, crisp, readable, evenly lit.`;

const SHEET = 'A clean presentation sheet on a plain dark neutral background (deep graphite, faint floor reflection), evenly lit with soft rim light.';

export const concepts = [
  {
    id: 'stages', title: 'The envoy over a playthrough',
    brief: `${SHEET} FOUR full-body figures of the SAME robot in a row, left to right, the same standing pose and scale, showing how its body grows:
1. THE START: the whole body made of programmable nano-matter: a slim figure built entirely of many small shining solid squares with soft energy light glowing between them, like construction nanoparticles; it has the reference robot's silhouette but no separate parts yet.
2. EARLY: still mostly nano-matter, with the first salvaged real parts fitted: one mismatched worn forearm actuator from another robot, a single scuffed chest plate, a small power cell on the back, each joined at a visible coupling ring; nano-matter fills everything else.
3. MID: most of the body is now real parts from different makers: some pale ceramic plates, one darker industrial thigh, a crude welded robot-made shoulder piece, a power store on the back; nano-matter shows only in thin seams and gaps.
4. LATE: a complete, refined build exactly like the reference robot (pale plates over a dark frame, visor, white light strips), with a weapon docked on its back mount; faint nano-matter glints only at the seams.`,
  },
  {
    id: 'salvage', title: 'How a part comes off',
    brief: `${SHEET} THREE panels side by side, each showing an enemy robot (dark graphite frame, worn pale plates, small red eye lights) losing its forearm in a different way, the lost arm lying on the floor in front of it:
1. INTACT: a precise hit at the elbow's coupling ring: the lock has popped open and the whole forearm has dropped off cleanly, undamaged, its coupling ring intact and gleaming.
2. DAMAGED: the frame was cut through above the elbow: the arm lies with a jagged stump of torn frame still attached, cut edges glowing faintly, plates cracked.
3. RUINED: the arm has been shredded: only scattered fragments and small loose cubes of it remain on the floor, smoking.`,
  },
  {
    id: 'station', title: 'Fitting at a station',
    brief: `${SHEET} The envoy stands in a station: a service cradle built into a ship wall, with several slim jointed service arms reaching in. One arm is fitting a salvaged forearm onto the robot's elbow coupling ring, which glows as it locks. The robot's chest plate is open, showing its core deep in the chest and its power line glowing. Around the cradle hang racks of salvaged parts on display: plates, actuators, a power cell, a laser barrel, a capacitor bank. Calm, precise, high-technology light; the station is part of the ship's systems, with power cables and a matter feed pipe running into it.`,
  },
  {
    id: 'makers', title: 'One part, five makers',
    brief: `${SHEET} The SAME kind of part, a robot forearm actuator unit with its coupling ring, shown five times in a row, each made by a different maker, so its rarity reads at a glance:
1. ROBOT-MADE: crude and improvised: torch-cut salvaged plate welded together, mismatched bolts, an exposed motor, a hand-bent bracket.
2. BACKBONE: solid, plain industrial design: gunmetal housing, sealed, worn and scuffed from centuries of use but clearly well made.
3. SOLUS: dark angular war design, near-black with sharp facets, thin red light accents, heat-blackened vents that look hot.
4. THE BUILDERS: superb original: pale ceramic and nano-matter with flawless seams, fine cold-white light lines, elegant tapered form.
5. UNIQUE: a sealed one-piece form with no visible seams or panels, its surface a fine shimmering grain of tiny squares, a soft inner glow.`,
  },
  {
    id: 'demands', title: 'What a weapon asks of the body',
    brief: `${SHEET} TWO panels side by side, the same large forearm laser cannon fired at the same target robot:
1. LEFT, AN EARLY BODY that cannot feed it: a slimmer, mostly nano-matter envoy; the shot is a weak, thin pulse that barely scorches the target; the gun's heat-sink fins glow bright red and smoke; the recoil knocks the robot back a step, off balance.
2. RIGHT, A BUILT-UP BODY that can: the full refined envoy with a large power store on its back and radiator fins; the shot is a strong bright pulse that blasts a jet of glowing vapour off the target and throws it back; the shooter stands braced and steady, its fins only faintly warm.`,
  },
  {
    id: 'schematic', title: 'Learning a schematic',
    brief: `${SHEET} TWO moments side by side at a station:
1. A salvaged capacitor bank sits in a station's scanning cradle while a grid of thin light beams sweeps through it, its inner structure glowing as it is read; the part itself stays whole.
2. Later: beside the original part (kept), a second identical capacitor bank is being built from matter: beams converge on a cloud of fine metallic powder and small cubes that snap into place layer by layer, the new part half finished.`,
  },
];

export function prompt(c) {
  return `Concept art for VoxelClash, a co-op action RPG on a vast robot-crewed starship. The player's robot body grows by fitting parts salvaged from robots and machines.

THIS SHEET: ${c.title}.
${ROBOT}
${c.brief}
${RULES}`;
}
