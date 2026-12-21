// Engineering, round 8: vertical halls (2026-12-20).
// The user approved eng7 ("much better") but saw no intense verticality: several
// big platforms to fight on at different heights in the same hall, big walkways
// along the walls, machines attached to the walls that you run over, while the
// middle is busy with big platforms too. Storage keeps the full height only where
// the cranes need it, so the crane hall is where this goes. Every level is broad
// ground (eng7's rule), never a thin catwalk.

const REFS = ['out/engineering/storage/r06-purpose/07-storage-rotor-bay.png', 'out/engineering/storage/r07-ground/02-storage-terraces.png', 'out/engineering/storage/r07-ground/05-storage-wall-terraces.png'];
const PURPOSE = 'This is the energy storage of a starship built for robots: flywheel towers holding heavy black composite rotors on superconducting magnetic bearings; overhead gantry cranes move rotors and lids. Space is a luxury and the hall is packed with machinery, but here the cranes need the full height, so the hall is tall and the robots built it full of levels.';
const VERTICAL = 'Intense verticality: the hall is about 40 m tall and fights happen on four or five heights at once, all visible together. Broad runs along the walls at several heights, each 8 to 12 m deep, with big machines built into the walls (cryo plants, motor-generator housings, switchgear blocks) that the run goes over, around and through. The middle is busy too: big platforms at different heights, each 20 to 30 m across and a real place to fight, standing on thick pillars or machine housings or hung from the crane rails. Levels join by broad ramps, wide stairs, short broad bridges and ledges you can drop from, so the fight flows up, down and across. Every walkable surface is broad ground, never a thin catwalk.';
const JOBS = 'Every part shows its job: rotor segments parked on platforms, crane bridges and trolleys overhead, crown lids, bearing bands with pale blue light, frosted cryo lines, heavy power conduits running into the wall machines.';
const RULES = 'Centuries show as the robots\' adaptations (welded ramps and plates, cut openings, sealed doors, dead lamps, dust, scorch), never as rust, cloth, tarps or wood. The hostile mind\'s marks are rare thin red accents only. Nothing made for humans: no chairs, no desks. No text, no labels.';
const LOOK = 'Look: the build quality and density of the attached images, in Storage\'s cold key: cool white work light, pale blue light bands, polished steel, dark gunmetal, matte white-grey ceramic, black composite; amber only for small status lights and hazard edges, copper only on busbars. Not orange, not brown.';
const CAM = 'The real game camera pulled back to show the levels: looking down at about 50 degrees, robots about 1/40 of the image height, about 80 by 55 m of the hall visible.';
const ALL = `${PURPOSE} ${VERTICAL} ${JOBS} ${LOOK} ${RULES}`;
const MAT = {
  original: ['Gunmetal alloy plate', 'Polished steel', 'Matte white-grey ceramic housings', 'Black carbon composite', 'Broad alloy floor plates', 'Frosted cryo lines', 'Pale blue light bands; small amber status lights'],
  adapted: ['Welded ramps and plates', 'Torch-cut openings'], decay: ['Dead lamps', 'Dust', 'Scorch'],
};

export const concepts = [
  {
    id: 'crane-hall-levels', section: 'engineering', title: 'Storage: the crane hall, fought on five heights',
    place: 'The tall crane hall of the flywheel storage, where rotors are moved between towers: the one place with the full height, built full of levels.',
    view: CAM,
    brief: `The floor of the hall with the haul lane rail at the bottom of the picture. Along the left wall, two broad wall runs at about +8 and +18, with a cryo plant built into the wall that the lower run climbs over. Along the right wall a run at +12 passes through a motor-generator housing. In the middle, three big platforms at different heights: a rotor parking platform at +6 on thick pillars with a rotor segment on it, a balancing platform at +14 on a machine housing, and a platform at +24 hung from the crane rails on heavy cables. Broad ramps and short bridges join them to each other and to the wall runs. Robots fight on every level at once. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'wall-run-machines', section: 'engineering', title: 'Storage: running the wall machines',
    place: 'A long wall of the crane hall, with big machines built into it, and a broad run that goes over and through them while the middle of the hall stays busy below.',
    view: CAM,
    brief: `The camera follows a broad run along the wall at about +12, 10 m deep. The run climbs over the curved top of a cryo plant, ducks through a tunnel in a switchgear block, and steps down beside a motor-generator housing. A second run at +22 sits above it, reached by a broad ramp along the wall. Below and to the right, the middle of the hall: platforms at +4 and +10 with enemies on them, a tower drum rising through, a crane carrying a lid overhead. You can drop from the run onto the middle platforms. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'hung-platforms', section: 'engineering', title: 'Storage: platforms hung from the crane rails',
    place: 'Big platforms hung from the crane rails at different heights, where rotor segments are staged during a swap, joined to the wall runs and to each other.',
    view: CAM,
    brief: `Four broad platforms hung on heavy cables and frames from the crane rails, each about 25 m across, at about +8, +14, +20 and +26, staggered across the hall so each looks down on the next. Broad bridges and ramps join them in a loop, and two of them meet the wall runs. A crane trolley rides above, carrying a rotor segment between them. Robots fight across all four; the floor far below has the haul lane and parked transporters. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'tower-mesas', section: 'engineering', title: 'Storage: mesas between the towers',
    place: 'The tower forest built up into tiers: broad platforms spanning between pairs of towers at different heights, like mesas, with wall runs along the hall sides.',
    view: CAM,
    brief: `Six flywheel towers stand in the hall. Between pairs of them, broad platforms span at different heights, at about +6, +14 and +22, each 20 to 30 m across, resting on the towers' bearing collars and on thick struts, with pump heads and cryo coolers on them as cover. The platforms step down from one to the next by broad ramps, and long ramps join them to wall runs on both sides of the hall. The floor between the tower plinths is busy too. Robots fight on every tier. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'vertical-drop', section: 'engineering', title: 'Storage: looking down through the levels',
    place: 'Standing on the highest level of the crane hall, looking down through every level below to the floor.',
    view: 'A steeper game camera: looking down at about 65 degrees from the top level, robots about 1/40 of the image height.',
    brief: `In the foreground, the edge of the top platform at +26 with a robot about to drop. Below, staggered so each is visible, the levels of the hall: a wall run at +18 along the left, a hung platform at +14, a balancing platform at +8 with a rotor on its rig, the haul lane floor at 0 with a transporter. Broad ledges and ramps show how you could drop or walk from each to the next. Enemies on three levels looking up. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'bay-vertical', section: 'engineering', title: 'Storage: the spare-rotor bay with levels',
    place: 'The miniboss arena with verticality: the rotor platform lowering in the middle while broad rack terraces step up the bay walls.',
    view: CAM,
    brief: `A big round bay about 50 m across. In the middle the giant rotor platform, 30 by 40 m, halfway down on its cables with robots and the miniboss, a converted rotor-handling crane, fighting on it. Around the bay walls, the spare-rotor racks are built as three broad terraces at about +6, +14 and +22, each a run 10 m deep between racked rotors standing on edge, joined by ramps, with ledges where you can jump onto the platform as it passes. The bay floor below has a balancing rig and the haul rail. ${ALL}`,
    refs: REFS, materials: MAT,
  },
];
