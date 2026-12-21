// Storage, round 11: machines are the ground (2026-12-20).
// The user's marks on r10-patterns: too much separation between where to walk and
// where the cool machines are (7, 8, 9, 13, 14); wasted volume, so put many more
// walkable levels in and the views on the fighting paths (3, 8, 10); stairs that
// lead nowhere (2); the colossus must be much wider with a far bigger boss arena
// (1); curved rotor discs need local gravity to walk on (4). Liked as they were:
// 5, 6, 11, 12. This round redoes the rest with those rules.

export const title = 'Storage / round 11: machines are the ground';
export const about = 'The r10 patterns redone after your marks: fighting on, inside and between the machines, many more walkable levels, every path leading somewhere.';

const REFS = ['out/engineering/storage/r10-patterns/04-j-rotor-crossing.png', 'out/engineering/storage/r10-patterns/11-m-lifter-line.png'];
const STORAGE = 'Inside the energy storage of a vast starship built for robots, centuries after it fell into disarray: flywheel towers, each a stack of vacuum drums holding heavy black composite rotors on superconducting magnetic bearings, pale blue light bands at the bearings; containment wells and rings; vacuum pumps, cryo coolers, power conduits, switchgear, gantry cranes, rotor transporters, balancing rigs and spare-rotor racks.';
const MACHINE_GROUND = 'The machines ARE the fighting ground: the fight happens on their tops, along their flanks, inside their open housings and in the gaps between their parts. Walkways run onto, into and through the machines, never beside them at a distance. Curved machine surfaces are walkable, held by thin glowing gravity strips set into them. Every surface is broad, at least twice a robot\'s height wide.';
const DENSE = 'No wasted volume: the space is filled with many walkable levels stacked and interleaved, a few metres apart, so the fight is always above, below and beside the player; open air only where a view is the point, and the views are seen from places you fight on. Every stair, ramp and bridge visibly leads to the next place.';
const RULES = 'Centuries show as robots\' adaptations (welded ramps and plates, cut openings, makeshift bridges, sealed doors, dead lamps, dust, scorch), never rust, cloth or wood. The hostile mind\'s marks are rare thin red accents only. Nothing made for humans. No text, no labels.';
const LOOK = 'Look: the build quality and density of the attached images, in Storage\'s cold key: cool white work light, pale blue bands on spinning drums, polished steel, dark gunmetal, matte white-grey ceramic, black composite, frost on cryo lines; amber only for small status lights and hazard edges, copper only on busbars.';
const CAM = 'The real game camera: looking down at about 50 degrees, robots about 1/30 of the image height.';
const WIDE = 'The real game camera pulled back: looking down at about 50 degrees, robots about 1/50 of the image height.';
const ALL = `${STORAGE} ${MACHINE_GROUND} ${DENSE} ${LOOK} ${RULES}`;
const MAT = {
  original: ['Gunmetal alloy plate', 'Polished steel', 'Matte white-grey ceramic', 'Black carbon composite', 'Broad alloy floor plates', 'Frosted cryo lines', 'Gravity strips'],
  adapted: ['Welded ramps and plates', 'Torch-cut openings', 'Makeshift bridges'], decay: ['Dead lamps', 'Dust', 'Scorch'],
};
const c = (id, title, view, brief) => ({ id, section: 'engineering', title, place: title, view, brief: `${brief} ${ALL}`, refs: REFS, materials: MAT });

export const concepts = [
  c('colossus-arrival', 'Colossus hall, arriving (redo of r10 #1)', WIDE,
    'A giant hall dominated by a colossal flywheel tower as wide as a city block, about 120 m across and 10 levels tall, its drum segments huge, its bearing collars broad as streets. On its crown, a vast round arena about 80 m across, and in its middle the boss under a dome-shaped energy shield, visible from far away. The player arrives high on the hall wall. The hall walls are packed with walkable levels: decks, rooms and machine tops a few metres apart, stepping down, joined to each other and to the tower\'s collars by broad bridges, some broken with welded detours. Fights on many levels at once.'),
  c('colossus-crown', 'Colossus crown, the boss arena (new)', WIDE,
    'The boss fight on the crown of the colossal flywheel tower: a vast round arena about 80 m across, its floor the tower\'s crown with removable lids as low platforms, vacuum heads and vent stacks as cover, a raised ring of shield emitters around the edge that the player must break, a broken section showing the giant rotor spinning below. The boss, a huge war machine built by the hostile mind from rotor-handling machinery, with thin red accents. The hall far below on all sides.'),
  c('colossus-climb', 'Colossus climb (redo of r10 #2)', CAM,
    'The player climbs the colossal tower: its bearing collars are broad round streets, each joined to the next by wide stairs and ramps built into the drum that visibly lead up to the next collar; doorways into small machine halls inside opened drum segments, where the path continues and comes out higher; housing plates turned into steps; a curved drum face walkable on gravity strips. Enemies on the collars above and below.'),
  c('well-descent', 'Well descent, many levels (redo of r10 #3)', WIDE,
    'A deep round containment well with a burst flywheel tower in its middle, its drum torn open. The well wall is packed with walkable levels a few metres apart: ledges, rooms cut into the wall, pump stations whose tops are platforms, jutting decks; many bridges join them to the tower\'s collars and into the torn drum, where levels continue inside between the rotor discs. Fights on every level, the glowing rotor at the bottom.'),
  c('rotor-interior', 'Through the rotor stack (redo of r10 #7)', CAM,
    'Fighting inside an opened flywheel drum: its giant black rotor discs stacked with broad gaps between them, each gap a low hall to fight in, the disc rims walkable ledges held by gravity strips, ramps cut between the gaps, bearing machinery as cover, and openings in the drum wall onto broad decks outside where the fight continues. No wasted space: every level is used.'),
  c('bypass-through-machines', 'Around the blockage, through the machines (redo of r10 #8)', CAM,
    'A blocked service route behind the power wall. The way around runs through the machinery itself: through a torch-cut hole into a transformer bay, across the tops of the transformers, down between busbar columns, through a breaker cabinet row whose cabinets are cover, over a welded bridge onto a fallen switchgear block, and back up its slope. Enemies fight among the machines on three levels.'),
  c('trunk-weave', 'The power trunks woven through the towers (redo of r10 #9)', CAM,
    'The power trunks as broad as roads weave between and through the flywheel towers at several heights, touching the towers\' collars, passing through openings in pump stations and switchgear, with junction boxes built into the machines as platforms. The player fights along the trunks, steps onto collars and machine tops, and drops onto a lower trunk. No gap between walkway and machine.'),
  c('turntable-hall', 'Turntable hall with levels above (redo of r10 #10)', WIDE,
    'The rotor turntable where the haul lanes meet, about 30 m across, with a transporter and a rotor on it; above it the hall is full of walkable levels: tower collars and crowns joined by bridges, a crane bridge you can walk on, terraces stepping up around the turntable, machine tops at every height, all fought on at once; the turntable is the floor of a many-level arena.'),
  c('switchgear-integrated', 'The switchgear cliff, fought through (redo of r10 #13)', WIDE,
    'The power wall as a cliff of machinery fought through, not beside: decks pass through breaker rooms and out again, run over the tops of transformers and along busbar ducts, between giant switchgear cabinets as cover, under conduit trunks that plunge into the wall; levels a few metres apart all the way up, joined by ramps and drops, one broken deck hanging as a slope to the level below.'),
  c('drum-integrated', 'Round the drum and into it (redo of r10 #14)', CAM,
    'Fighting on, inside and between: broad curved ledges round a very wide flywheel drum, hatches into the drum where the fight continues between bearing machinery, cryo coolers and pump heads packed between the drum and the next tower with their tops walkable, bridges from the drum\'s ledges onto them; no empty corners, every space used.'),
];
