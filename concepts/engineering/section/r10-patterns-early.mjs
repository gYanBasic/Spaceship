// Engineering, round 10: a pattern catalogue (2026-12-20).
// The user's giant-machine hall was an example of coolness, not a spec: they want
// tons of variety, with interesting paths, vistas, passages, machines and
// contraptions (some to move later), architecture and ledge combinations. So this
// round is a catalogue of patterns, each one ingredient the generator can mix.
// Groups: journeys (the shape of a stretch), vistas, passages, contraptions,
// ledges and architecture. Ground first still holds: broad ground, never thin
// catwalks as the main way.

const REFS = ['out/engineering/storage/r08-vertical/01-crane-hall-levels.png', 'out/engineering/storage/r07-ground/02-storage-terraces.png'];
const SHIP = 'Inside the engineering decks of a vast starship built for robots, centuries after it fell into disarray: fusion plant, energy storage flywheels, coolant pumps, drive conduits, cranes and service machines. Space is a luxury and most of it is packed with machinery; the big volumes are where a machine needs them.';
const GROUND = 'Every walkable surface is broad ground, at least twice a robot\'s height wide, joined by wide ramps, stairs, ledges and drops; never thin catwalks as the main way.';
const RULES = 'Centuries show as robots\' adaptations (welded ramps and plates, cut openings, makeshift bridges, sealed doors, dead lamps, dust, scorch), never rust, cloth or wood. The hostile mind\'s marks are rare thin red accents only. Nothing made for humans. No text, no labels.';
const LOOK = 'Look: the build quality and density of the attached images: polished steel, dark gunmetal, matte white-grey ceramic, black composite, cool white work light, each machine\'s own glow (pale blue on flywheels, violet-white plasma light through fusion ports, frost on coolant lines), amber only for small status lights and hazard edges.';
const CAM = 'The real game camera: looking down at about 50 degrees, robots about 1/30 of the image height.';
const WIDE = 'The real game camera pulled back: looking down at about 50 degrees, robots about 1/50 of the image height.';
const ALL = `${SHIP} ${GROUND} ${LOOK} ${RULES}`;
const MAT = {
  original: ['Gunmetal alloy plate', 'Polished steel', 'Matte white-grey ceramic', 'Black carbon composite', 'Broad alloy floor plates', 'Frosted coolant lines'],
  adapted: ['Welded ramps and plates', 'Torch-cut openings', 'Makeshift bridges'], decay: ['Dead lamps', 'Dust', 'Scorch'],
};
const c = (id, title, view, brief) => ({ id, section: 'engineering', title, place: title, view, brief: `${brief} ${ALL}`, refs: REFS, materials: MAT });

export const concepts = [
  // journeys: the shape of a stretch
  c('j-colossus-arrival', 'Journey: arriving high in the colossus hall', WIDE,
    'A giant tall hall. The player arrives high on one wall, on a broad ledge outside a doorway. Across the hall stands a colossal machine about 10 levels tall (a stack of fusion units with ports glowing violet-white), and on its top, small but clear, a boss waits under a dome-shaped energy shield. Along the hall walls, rooms and broad walkways at many heights step down toward the floor; some walkways are huge decks jutting toward the centre, some are broken, with holes cut through rooms and welded bridges around the gaps. The way down is visible.'),
  c('j-colossus-climb', 'Journey: climbing the colossus', CAM,
    'The player climbs the outside of a colossal fusion stack: broad ledges and service platforms on its flanks, a doorway into a small internal hall full of machinery and controls, plating the robots turned into steps, a welded ramp across a gap. Looking back, the hall walls the player came along, with their rooms and decks, far across. Above, the edge of the top and the shimmer of a shield.'),
  c('j-spiral-shaft', 'Journey: down around a giant shaft', WIDE,
    'A vast round vertical shaft. A giant coolant column hangs down its middle, frosted, with service platforms around it. The way descends around the shaft wall as broad stepped ledges and rooms cut into the wall, with big platforms jutting out toward the column; at two points a short bridge reaches the column\'s platforms and back. Far below, the bottom glows.'),
  c('j-chasm-crossing', 'Journey: crossing on a broken conduit bank', WIDE,
    'A deep chasm between two decks, left where a floor collapsed long ago. Across it runs a giant bank of drive conduits, each pipe as wide as a road, some broken and sagging, joined by junction hubs that are broad platforms. The player crosses on the conduit tops. Below, a gantry crane parked across the chasm gives a second way over. Enemies on the hubs.'),
  // vistas
  c('v-reveal-window', 'Vista: the reveal through the wall', CAM,
    'The player steps into a torn breach in a thick wall and sees the next place laid out far below: an enormous fusion torus filling a hall, its ports glowing, with the route through it visible: decks round its flank, a ramp, a far door. The breach ledge is a broad platform with a welded ramp leading down.'),
  c('v-under-the-giant', 'Vista: under the moving giant', CAM,
    'The player fights on a broad floor while a gigantic overhead crane carries a flywheel rotor as big as a building across the hall above, its shadow sliding over the fight, cables taut, its rail far overhead. Cradles and parked transporters are cover.'),
  // passages
  c('p-through-the-machine', 'Passage: through the machine', CAM,
    'A passage that runs through the inside of a stopped machine: between the giant black discs of an opened flywheel rotor stack, along a service gap inside its housing, lit by work lamps the robots strung, then opening out through a cut hatch onto a broad deck outside.'),
  c('p-makeshift-bypass', 'Passage: around the blockage', CAM,
    'A broad service corridor blocked by a collapse: a fallen beam and torn plates. The robots made the way around: a hole torch-cut through the wall into a machine room, through it, and out over a welded bridge across a section where the floor dropped away, and a fallen girder laid as a ramp back up. Everything broad enough to fight in.'),
  c('p-conduit-top-run', 'Passage: running the conduit tops', CAM,
    'High above a working hall, the player runs along the tops of a bundle of giant conduits, broad as a road, past junction boxes that are raised platforms, down a step where the bundle dips under a crane rail, with the hall full of machines far below.'),
  // contraptions (static now, will move later)
  c('m-rotating-ring', 'Contraption: the coil ring', WIDE,
    'A colossal ring of magnet coils standing on edge in a hall, like a giant wheel, slowly turnable: its segments are broad curved platforms on its rim and inner face, and where segments line up with the hall\'s ledges they make paths across. Some segments are open, showing the coils. The player fights on the ring\'s lower segments.'),
  c('m-press-line', 'Contraption: the press line', CAM,
    'A row of giant press heads and pistons along a line, each head a broad flat platform at a different height, stepping up and down like stairs, with the beds between them. Hazard edges and amber lights. The player crosses by jumping from head to head while enemies fight on the beds.'),
  c('m-transporter-rail', 'Contraption: the transporter rail', WIDE,
    'A rail line crossing a long hall at mid-height on a viaduct, with a heavy rotor transporter car standing on it, a broad flat bed with cradles and a cab: a platform that will move along the rail. Ledges along the hall walls line up with the rail at stations. Enemies on the car.'),
  // ledges and architecture
  c('a-cantilever-cliff', 'Architecture: the cantilever cliff', WIDE,
    'A tall wall of machine rooms like a cliff city: broad cantilevered decks jutting out from the wall at staggered heights, each with a room behind it, joined by ramps along the face and drops from one deck to the next, some decks bigger than others, one broken off and hanging. The floor of the hall far below.'),
  c('a-torus-ledges', 'Architecture: ledges round the torus', CAM,
    'Concentric curved ledges hugging the outside of a huge fusion torus, following its curve, at several heights, joined by curved ramps; ports in the torus glow violet-white; service hatches are doorways into it. The curved forms read against the straight walls of the hall.'),
];
