// Storage, round 10: a pattern catalogue (2026-12-20).
// The user wants tons of variety with a coolness factor: interesting paths,
// vistas, passages, machines and contraptions (some to move later), architecture
// and ledge combinations. Their giant-machine hall was an example, not a spec.
// Each picture is one pattern, an ingredient the generator can mix: journeys (the
// shape of a stretch), vistas, passages, contraptions, ledges and architecture.
// Storage only, by the user's word ("for now lets focus on storage"); a first
// try with other Engineering machines is in engineering/section/r10-patterns-early,
// and its picture 6 (under the giant) was Storage and is kept here.

export const title = 'Storage / round 10: patterns';
export const about = 'Patterns for Storage, each one ingredient the generator can mix: journeys, vistas, passages, contraptions, ledges and architecture.';

const REFS = ['out/engineering/storage/r08-vertical/01-crane-hall-levels.png', 'out/engineering/storage/r07-ground/02-storage-terraces.png'];
const STORAGE = 'Inside the energy storage of a vast starship built for robots, centuries after it fell into disarray: flywheel towers, each a stack of vacuum drums holding heavy black composite rotors spinning on superconducting magnetic bearings, with pale blue light bands at the bearings; containment wells and rings; vacuum pumps and cryo coolers; power conduits and switchgear; gantry cranes, rotor transporters, balancing rigs and spare-rotor racks. Space is a luxury and most of it is packed; the big volumes are where a machine needs them.';
const GROUND = 'Every walkable surface is broad ground, at least twice a robot\'s height wide, joined by wide ramps, stairs, ledges and drops; never thin catwalks as the main way; no spiral stairs wound round towers.';
const RULES = 'Centuries show as robots\' adaptations (welded ramps and plates, cut openings, makeshift bridges, sealed doors, dead lamps, dust, scorch), never rust, cloth or wood. The hostile mind\'s marks are rare thin red accents only. Nothing made for humans. No text, no labels.';
const LOOK = 'Look: the build quality and density of the attached images, in Storage\'s cold key: cool white work light, pale blue bands on spinning drums, polished steel, dark gunmetal, matte white-grey ceramic, black composite, frost on cryo lines; amber only for small status lights and hazard edges, copper only on busbars.';
const CAM = 'The real game camera: looking down at about 50 degrees, robots about 1/30 of the image height.';
const WIDE = 'The real game camera pulled back: looking down at about 50 degrees, robots about 1/50 of the image height.';
const ALL = `${STORAGE} ${GROUND} ${LOOK} ${RULES}`;
const MAT = {
  original: ['Gunmetal alloy plate', 'Polished steel', 'Matte white-grey ceramic', 'Black carbon composite', 'Broad alloy floor plates', 'Frosted cryo lines', 'Pale blue light bands'],
  adapted: ['Welded ramps and plates', 'Torch-cut openings', 'Makeshift bridges'], decay: ['Dead lamps', 'Dust', 'Scorch'],
};
const c = (id, title, view, brief) => ({ id, section: 'engineering', title, place: title, view, brief: `${brief} ${ALL}`, refs: REFS, materials: MAT });

export const concepts = [
  // journeys: the shape of a stretch
  c('j-colossus-arrival', 'Journey: arriving high in the colossus hall', WIDE,
    'A giant tall hall. The player arrives high on one wall, on a broad ledge outside a doorway. Across the hall stands a colossal flywheel tower about 10 levels tall, a stack of huge drums with glowing bearing bands, wider than any other tower, and on its crown, small but clear, a boss waits under a dome-shaped energy shield. Along the hall walls, rooms and broad decks at many heights step down toward the floor; some are huge decks jutting toward the tower, some are broken, with holes cut through rooms and welded bridges around the gaps. The way down is visible.'),
  c('j-colossus-climb', 'Journey: climbing the colossus', CAM,
    'The player climbs the outside of the colossal flywheel tower: broad bearing collars and service platforms on its flanks, a doorway into a small internal hall in an opened drum segment full of bearing machinery and controls, housing plates the robots turned into steps, a welded ramp across a gap between two collars. Looking back, the hall walls the player came along, far across. Above, the edge of the crown and the shimmer of a shield.'),
  c('j-well-descent', 'Journey: down around a giant containment well', WIDE,
    'A vast round containment well, sunk deep below the hall floor, with a burst-damaged flywheel tower standing in its middle, its drum torn open on one side. The way descends around the well wall as broad stepped ledges and rooms cut into the wall, with big platforms jutting out toward the tower; at two points a short bridge reaches the tower\'s bearing collars and back. Far below, the well floor glows pale blue from a rotor still spinning.'),
  c('j-rotor-crossing', 'Journey: crossing on the fallen rotor', WIDE,
    'A deep gap where the hall floor collapsed when a tower burst long ago. A giant rotor shaft and stack of rotor discs fell across it and now spans it like a broken bridge, its discs broad enough to walk on, tilted, with welded plates joining them. A gantry crane parked across the gap above gives a second way over. Enemies on the discs.'),
  // vistas
  c('v-reveal-window', 'Vista: the reveal through the wall', CAM,
    'The player steps into a torn breach in a thick wall and sees the next place laid out far below: the tower forest of the storage hall, dozens of flywheel towers with glowing bands, gantry cranes over them, and the route through it visible: terraces, a lane, a crane hall rising beyond. The breach ledge is a broad platform with a welded ramp leading down.'),
  c('v-under-the-giant', 'Vista: under the moving giant', CAM,
    'The player fights on a broad floor while a gigantic overhead crane carries a flywheel rotor as big as a building across the hall above, its shadow sliding over the fight, cables taut, its rail far overhead. Cradles and parked transporters are cover.'),
  // passages
  c('p-through-the-rotor', 'Passage: through the rotor stack', CAM,
    'A passage that runs through the inside of a stopped, opened flywheel: between the giant black composite discs of its rotor stack, along the service gap inside its drum, lit by work lamps the robots strung, past a bearing band with its panels off, then out through a cut hatch onto a broad deck outside.'),
  c('p-makeshift-bypass', 'Passage: around the blockage', CAM,
    'A broad service corridor behind the power wall, blocked by a collapse: a fallen switchgear block and torn plates. The robots made the way around: a hole torch-cut through the wall into a breaker room, through it, and out over a welded bridge where the floor dropped away, and a fallen busbar duct laid as a ramp back up. Everything broad enough to fight in.'),
  c('p-trunk-run', 'Passage: running the power trunks', CAM,
    'High above the tower forest, the player runs along the tops of the power trunks, ducts as broad as a road carrying the busbars from the towers to the wall, past junction boxes that are raised platforms, down a step where a trunk dips under a crane rail, with the towers and their glowing bands far below.'),
  // contraptions (static now, will move later)
  c('m-turntable', 'Contraption: the rotor turntable', WIDE,
    'A giant turntable set into the floor where haul lanes meet, about 30 m across, that turns rotors on their transporters to face the right tower: its deck is a broad round platform with cradles and a rotor segment on it, a control cab on its rim, and where its ramps line up with the lanes and the terraces around it they make paths. It will turn later; now it stands mid-turn, one ramp aligned.'),
  c('m-lifter-line', 'Contraption: the lifter line', CAM,
    'A row of giant hydraulic rotor lifters along a lane, each a broad round platform on a piston holding a rotor disc, standing at different heights like steps, with the lane floor between them. Hazard edges and amber lights. The player crosses by jumping from lifter to lifter while enemies fight on the lane below.'),
  c('m-transporter-rail', 'Contraption: the transporter on the viaduct', WIDE,
    'A haul rail crossing a long hall at mid-height on a viaduct, with a heavy rotor transporter car standing on it, a broad flat bed with cradles, a rotor segment and a cab: a platform that will move along the rail. Ledges along the hall walls line up with the rail at stations. Enemies on the car.'),
  // ledges and architecture
  c('a-switchgear-cliff', 'Architecture: the switchgear cliff', WIDE,
    'The tall power wall of the storage hall as a cliff city: broad cantilevered decks jutting out from the wall at staggered heights, each with a breaker or switchgear room behind it, conduit trunks plunging into the wall between them, decks joined by ramps along the face and drops from one to the next, some bigger than others, one broken off and hanging. The tower forest at the foot of the wall.'),
  c('a-drum-ledges', 'Architecture: ledges round the drum', CAM,
    'Broad curved ledges hugging the outside of a very wide flywheel drum, following its curve between its glowing bearing bands at several heights, joined by curved ramps; service hatches in the drum are doorways into it; cryo lines run along the ledge edges. The curved forms read against the straight walls of the hall.'),
];
