// Engineering, round 7: Storage as fighting ground (2026-12-20).
// The user liked only eng6/07 (the spare-rotor bay) and said the others fail at
// "creating structures that flow naturally in the terrain and make sense to be
// fighting on". Diagnosis: in the others the machines fill the picture and the
// walkable surface is thin strips hung on them (spirals hugging towers, bridges
// between towers). In 07 the floor fills the picture, the machines are the walls
// and edges, and the raised walkways grow out of the floor along the walls.
// So: ground first. 07 is the reference for composition and build quality,
// recoloured to Storage's cold key. The user also asked for a rare generation
// roll where a machine is so big it becomes the level itself (the last two).

const REFS = ['out/engineering/storage/r06-purpose/07-storage-rotor-bay.png'];
const PURPOSE = 'This is the energy storage of a starship built for robots: flywheel towers, each a stack of vacuum drums holding heavy black composite rotors spinning on superconducting magnetic bearings, standing along the ship\'s thrust axis. Space is a luxury: the complex is densely packed, but the density lives in the walls, under the floor and overhead.';
const GROUND = 'Ground first: the walkable surface fills well over half of the picture, one continuous terrain of broad floors at two or three heights. Heights join the way ground does: broad ramps, wide stairs and stepped terraces growing out of the floor, tower plinths and machine bases you can step up onto, each raised level joined to the one below in at least two places, so a fight can flow up and down. Machines stand at the edges and form the walls, cliffs and cover, like the cradles, racks and housings around the floor in the attached image. Never thin catwalks threaded between machines, never spiral stairs hugging a tower, never bridges between isolated towers as the main way, never a raised walkway that leads nowhere.';
const JOBS = 'Every part shows its job: bearing bands between drum segments, frosted cryo lines, vacuum pump heads at the tower bases, heavy power conduits running into switchgear in the walls, armoured containment rings, removable crown lids under overhead gantry cranes, the rail of the rotor haul lane in the floor.';
const RULES = 'Centuries show as the robots\' adaptations (welded plates and ramps, patches, cut openings, sealed doors, dead lamps, dust, scorch), never as rust, cloth, tarps or wood. The hostile mind\'s marks are rare thin red accents only. No chairs, no desks, nothing made for humans. No text, no labels.';
const LOOK = 'Look: the build quality, density and composition of the attached image, but in Storage\'s cold colour key: cool white work light, pale blue light bands on the spinning drums, polished steel, dark gunmetal, matte white-grey ceramic, black composite; amber only for small status lights and hazard edges, copper only on busbars. Not orange, not brown, not warm haze.';
const CAM = 'The real game camera: looking down at about 50 degrees, robots about 1/25 of the image height, about 60 by 40 m of the space visible.';
const ALL = `${PURPOSE} ${GROUND} ${JOBS} ${LOOK} ${RULES}`;
const M = {
  gunmetal: 'Gunmetal alloy plate', steel: 'Polished steel', ceramic: 'Matte white-grey ceramic housings',
  composite: 'Black carbon composite', grating: 'Broad alloy floor plates and gratings', frost: 'Frosted cryo lines',
  lights: 'Pale blue light bands on spinning drums; small amber status lights',
};
const MAT = { original: Object.values(M), adapted: ['Welded ramps and plates', 'Torch-cut openings'], decay: ['Dead lamps', 'Dust', 'Scorch around a burst rotor'] };

export const concepts = [
  {
    id: 'storage-entry-ground', section: 'engineering', title: 'Storage: the way in, over the blocked lane',
    place: 'Where the envoy enters Storage: the haul lane, blocked by a burst tower, with the way on rising up the stepped tower plinths beside it.',
    view: CAM,
    brief: `Bottom left, a breach cut beside a sealed blast door opens onto the broad floor of the rotor haul lane, about 22 m wide, rail in the floor. Midway the lane is blocked by the wreck of a burst tower, torn housing and rotor fragments as a heap of cover. Along the right side the tower bases stand on broad stepped plinths that rise in three terraces, each a wide floor of its own with pump heads and cradles as cover, joined by wide ramps; the top terrace runs past the wreck and down again on the far side. Hostile robots hold the terraces. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-terraces', section: 'engineering', title: 'Storage: the tower forest as terraced ground',
    place: 'The heart of the tower forest seen as a fighting ground: the floor between the towers rises and falls in broad terraces formed by their plinths and containment rings.',
    view: CAM,
    brief: `Four towers of different types stand around the picture's edges, their drums rising out of frame; their round plinths and containment rings are broad raised floors, stepped in two heights, merging into one another between the towers to make a terraced ground with wide ramps and stairs. One tower is stopped and opened, a bearing band off, its plinth a work floor with parts laid out. Low walls of pump stations and conduit casings make cover lines across the terraces. Robots fight across two heights. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-well-amphitheatre', section: 'engineering', title: 'Storage: a containment well as an amphitheatre',
    place: 'A tower standing in a deep round containment well, the well wall built as broad terraces that step down around it.',
    view: CAM,
    brief: `Looking down into a round well about 40 m across. Its wall steps down in three broad ring terraces, each a floor wide enough to fight on, joined by wide straight stairs cut into the wall at several points, like an amphitheatre. The tower rises from the well bottom past all three terraces; short broad gangways join the lowest terrace to an inspection deck at a bearing band. Conduits and cryo lines run in the terrace risers. The hall floor around the rim is broad and open. Robots on every terrace. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-crane-deck-ground', section: 'engineering', title: 'Storage: the crane deck over the crowns',
    place: 'The work deck at the towers\' crowns, where gantry cranes lift rotors out: a broad upper ground with its own heights.',
    view: CAM,
    brief: `A broad deck about 50 m across at the height of the tower crowns, with the crowns as round raised lids set into it, each a low dais you can step onto; one lid hangs lifted on chains, the rotor top showing. One end of the deck is a step higher, a loading floor with cradles, and wide ramps join the two heights; at the near edge a broad stair descends toward the floor far below. Overhead a gantry crane bridge carrying a rotor segment. Cover from rotor cradles, lid stands, a balancing rig and a parked transporter. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-wall-terraces', section: 'engineering', title: 'Storage: the bus wall as stepped galleries',
    place: 'The complex\'s side wall, packed with switchgear and conduits, built out as broad stepped galleries that rise from the floor like terraces.',
    view: CAM,
    brief: `The hall floor in the foreground; the wall rises behind in three broad stepped galleries, each set back from the one below, each a floor 10 m deep with switchgear cabinets and breakers built into its back wall. Wide ramps climb along the face from floor to first gallery and on up. A robot control room bulges out of the middle gallery with a sapphire window, consoles only, no seats. One breaker bay is blown and dark. Heavy conduit trunks arrive from the towers overhead. Robots fight up the galleries. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-undercroft-hall', section: 'engineering', title: 'Storage: the undercroft beneath the towers',
    place: 'The low road: through the burst tower\'s torn floor into the pillared hall under the towers.',
    view: CAM,
    brief: `A broad low hall under the tower floor, about 50 m across, thick pillars on a wide grid, the feet of the towers coming down through the ceiling as round housings with pump stations around them, two of them sitting in shallow sunken rings a step lower. In one corner a broad slope of debris and bent floor plates comes down from the torn hall floor above, the way in. Pale blue light from the spinning drums leaks through gratings above. Robots ambush from between the pillars. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-colossus-lying', section: 'engineering', title: 'Storage, rare roll: a lying flywheel as the level',
    place: 'A rare generated variant: a flywheel housing so big it is the level itself. It lies on its side across the hall, and the fight runs over its curved shell and into it.',
    view: 'The real game camera pulled back: looking down at about 50 degrees, robots about 1/40 of the image height, about 90 by 60 m visible.',
    brief: `A gigantic flywheel housing lying on its side fills most of the picture, a drum about 60 m long and 35 m across. Its curved top is a broad terraced ground: ribbed bands are steps, maintenance hatches and pump heads are cover, an opened band shows the black rotor inside, and wide welded ramps lead up its flanks from the hall floor at both ends. A torn section in its side opens into the drum, where the fight continues on the rotor's own rim. The hall around is narrow and packed, the machine is the space. ${ALL}`,
    refs: REFS, materials: MAT,
  },
  {
    id: 'storage-colossus-tower', section: 'engineering', title: 'Storage, rare roll: a giant tower as the level',
    place: 'A rare generated variant: a single flywheel tower so wide that its bearing decks are whole plazas, stacked on top of each other.',
    view: 'The real game camera pulled back: looking down at about 50 degrees, robots about 1/40 of the image height, about 90 by 60 m visible.',
    brief: `One colossal tower drum about 80 m across seen from above at an angle: its top and a bearing deck below it are broad round plazas, each with its own cover and machines, pump heads, cryo coolers, lid sections. The lower plaza is a ring around the drum, about 15 m wide, joined to the top by two wide ramps cut into the drum wall and by a giant player-started lift platform built into the drum face. The crown has a central raised dais over the rotor hub. Other towers around are small by comparison. ${ALL}`,
    refs: REFS, materials: MAT,
  },
];
