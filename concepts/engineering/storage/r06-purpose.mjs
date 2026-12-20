// Engineering, round 6: Storage designed from its purpose (2026-12-20).
// The user found the grey box empty and boring and asked what Storage stores and
// why it has towers. Storage holds the ship's energy in flywheels: rotors spinning
// in vacuum on superconducting magnetic bearings, stood on the ship's thrust axis,
// many towers for burst isolation and counter-rotating pairs. Space on a ship for
// robots is a luxury: everything is packed, and the only big open volumes are the
// ones a machine needs (rotor-wide haul lane, crane deck over the crowns, burst
// wells, assembly floor, the spare-rotor bay). Each concept is one designed place.

const REFS = ['out/engineering/storage/r05-variety/01-storage-variants.png'];
const PURPOSE = 'This is the energy storage of a starship built for robots: flywheel towers, each a stack of vacuum drums holding heavy black composite rotors that spin on superconducting magnetic bearings, their axes standing along the ship\'s thrust axis. Space is a luxury: the complex is densely packed, machines close together, every wall covered with the equipment it carries, low ceilings wherever no crane needs the height. Only the volumes a machine needs are open and broad.';
const JOBS = 'Every part shows its job: bearing bands between drum segments with inspection decks around them, frosted cryo lines feeding each bearing level, vacuum pump heads at the bases, heavy power conduits from each tower\'s motor-generator running to switchgear on the walls, armoured containment rings, removable crown lids under overhead gantry cranes.';
const RULES = 'Decks, catwalks and bridges are broad: at least twice a robot\'s height wide, never thin. Every surface a robot can stand on is a place to fight, including machine tops and the tops of broad conduits. Centuries show as the robots\' adaptations (welded plates and bridges, patches, rungs, cut openings, sealed doors, dead lamps, dust), never as rust, cloth, tarps or wood. The hostile mind\'s marks are rare thin red accents only. No text, no labels.';
const LOOK = 'Look: the build quality and variety of the attached storage sheet: towers that differ in silhouette (tall sealed stacks, squat ribbed older towers, open frames with sapphire windows showing the spinning rotors, counter-rotating twins), cool neutral white work light with small amber status lights and the pale blue glow of spinning bands, polished steel, dark gunmetal, matte ceramic, black composite, copper only where it carries current. Curved, chamfered, stepped and ribbed forms, not plain boxes.';
const M = {
  gunmetal: 'Gunmetal alloy plate', steel: 'Polished steel', ceramic: 'Matte ceramic housings',
  glass: 'Sapphire windows showing spinning composite rotors', composite: 'Black carbon composite',
  grating: 'Broad alloy grating decks', copper: 'Copper busbars and conduits', frost: 'Frosted cryo lines',
  lights: 'Pale blue light bands that hum while a rotor spins; amber status lights',
};
const ADAPT = ['Welded platforms and bridges', 'Torch-cut openings', 'Rungs welded up a housing'];
const DECAY = ['Dead lamps', 'Dust', 'Scorch and debris around a burst rotor'];
const MAT = { original: Object.values(M), adapted: ADAPT, decay: DECAY };
const CAM = 'The real game camera: looking down at about 50 degrees, robots about 1/20 of the image height, about 60 by 40 m of the space visible.';
const ALL = `${PURPOSE} ${JOBS} ${LOOK} ${RULES}`;

export const concepts = [
  {
    id: 'storage-cut', section: 'engineering', title: 'Storage: the whole complex in section',
    place: 'The energy storage complex cut open along its length, to show how densely it is packed and what each open volume is for.',
    view: 'A long side cutaway, like a technical illustration but fully rendered, wide format, robots tiny for scale.',
    brief: `Left to right: a narrow entry where robots have cut a breach beside a sealed blast door, onto a small overlook; then the tower forest packed tight, six towers of different types, two of them standing half sunk in deep containment wells with inspection decks going down the well walls; a rotor-wide haul lane with a rail on the floor, blocked midway by the wreck of a burst tower; under the floor a low pillared undercroft full of conduits; above the tower crowns a continuous work deck under two overhead gantry cranes, one carrying a rotor segment; along the back wall a bus gallery of conduits and switchgear on several levels; at the far right end, the spare-rotor bay, the one truly huge open space, with rotors racked on edge and a giant platform that lowers rotors into it. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-entry', section: 'engineering', title: 'Storage: the way in, over the blocked lane',
    place: 'Where the envoy enters Storage: a breach the robots cut beside a sealed blast door, onto a small overlook above the haul lane.',
    view: CAM,
    brief: `Bottom left, the overlook ledge at the breach, torch-cut edges, a welded ramp down. Below, the rotor-wide haul lane with its rail leads into the forest, but ahead the lane is blocked by a burst tower: housing torn outward, containment ring split, debris and a spill of solidified metal across the rail. Towers packed close on both sides, their bearing decks occupied by hostile robots looking down. The way on is plainly up: a tower's spiral stair and a broad conduit trunk lead to an inspection deck, and a welded bridge leads over the wreck. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-well', section: 'engineering', title: 'Storage: a tower in its containment well',
    place: 'A flywheel tower standing half sunk in a deep round containment well; its lower bearing decks are down inside the well.',
    view: CAM,
    brief: `Looking down into a round well about 35 m across, its wall ribbed and lined with conduits and cryo lines. The tower rises from the bottom of the well and out above the hall floor. Broad inspection decks ring the drum at its bearing bands, some below floor level inside the well and one above, joined by a stair that winds down the well wall, and by short bridges from the well rim. A bearing band is opened for maintenance, its panels off, a frosted cryo cooler beside it. Robots fight on two decks inside the well and on the rim. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-crane-deck', section: 'engineering', title: 'Storage: the crane deck over the crowns',
    place: 'The work deck at crown level, where gantry cranes lift rotors out through the towers\' removable lids: the big place to fight above the floor.',
    view: CAM,
    brief: `A broad continuous deck spanning between four tower crowns, about 40 m across, at the height of the crowns; the crowns are round lids set into it, one lid lifted off on chains with the rotor's top showing. Overhead, a gantry crane bridge on rails along the walls, its trolley holding a huge rotor segment; crane rails and their supports frame the scene. The deck has cover from rotor cradles, lid stands, a balancing rig and a parked transporter. Gaps in the deck look down between the towers to decks far below. Robots fight across the deck. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-bus-gallery', section: 'engineering', title: 'Storage: the bus gallery on the wall',
    place: 'The complex\'s wall, packed with the power it carries: conduits from every tower\'s motor-generator arrive at switchgear and breakers on three gallery levels.',
    view: CAM,
    brief: `A tall wall seen from the hall, every metre used: three broad gallery levels on brackets, heavy conduit trunks arriving from the towers across the gap and plunging into switchgear cabinets, breakers, busbars, cooling fins, cable trays, a control room bulging out of the wall with a sapphire window. The conduit trunks are broad enough to walk along their tops from the towers to the galleries. One breaker bay is blown and dark. Robots fight along the galleries and on the trunks. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-undercroft', section: 'engineering', title: 'Storage: the low road through the wreck',
    place: 'The way past the blocked lane through the ruin: into the burst tower\'s torn housing, down through torn floor plates into the pillared undercroft beneath the towers.',
    view: CAM,
    brief: `Upper part of the image: the burst tower's housing torn open, its broken rotor fragments jammed in the frame, a debris ramp running down through torn floor plates. Lower part: the undercroft beneath the hall floor, low ceiling, a grid of thick pillars, the feet of the towers and their well bottoms, vacuum pump stations and conduit runs, dim light from above through the gratings. Robots ambush from between the pillars. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-rotor-bay', section: 'engineering', title: 'Storage: the spare-rotor bay (miniboss arena)',
    place: 'The one huge open space in Storage, needed because the rotors are huge: where spare rotors are stored, balanced and lowered. The miniboss arena.',
    view: 'The real game camera pulled back for an arena: looking down at about 50 degrees, robots about 1/40 of the image height, about 80 by 55 m visible.',
    brief: `A clear arena floor about 50 m across with the rail of the haul lane running into it. Around it, spare rotors racked on edge in tall bays, each a disc taller than ten robots; a balancing rig with a rotor mounted on it; a giant platform above, 30 m across, that lowers rotors into the bay, now halfway down with robots fighting on it. A massive maintenance machine converted by the hostile mind into a war machine stands at the centre, the miniboss: built from a rotor-handling crane, with thin red accents. Raised decks ring the floor for the fight to move onto. ${ALL}`,
    refs: REFS, materials: MAT,
  },
];
