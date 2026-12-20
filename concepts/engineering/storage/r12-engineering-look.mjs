// Storage, round 12: the liked pictures recoloured to Engineering's look (2026-12-20).
// From round 6 on I gave Storage a cold blue key, taken from its blueprint marker
// colour (4fb3e8), which is only a map marker. The design doc's look table says
// Engineering (Storage included) is gunmetal, heat-blackened steel and copper, lit
// by hot amber and orange with harsh white work lamps and smoky haze; cyan is the
// shield only. The user: "none of this looks like storage.. its blue wasnt
// engineering orange kinda?" So this round repaints the liked pictures (all of
// r11, and r10's 4, 5, 6, 11, 12) keeping everything where it is.

export const title = 'Storage / round 12: in Engineering\'s look';
export const about = 'The pictures you liked, repainted in Engineering\'s look from the design doc: hot amber and orange, harsh white work lamps, smoky haze. Structures unchanged.';

const LOOK = 'Repaint the second attached picture (the scene) in this look, keeping its composition, camera, every structure, platform, path, machine and robot exactly where it is: Engineering of a robot starship. Materials: gunmetal, heat-blackened steel, copper busbars and conduits, matte grey ceramic housings, black composite rotors. Light: hot amber and orange glow from energised machinery (the flywheels\' bearing bands glow amber-white, power conduits and heat vents glow orange), harsh white work lamps over work areas and routes, smoky haze catching the light. Keep a neutral gunmetal base so the orange comes from the light sources and haze, not a flood over everything. No blue or cyan light anywhere except an energy shield. Keep the thin red accents of the hostile mind where they are. No text, no labels.';
const R10 = 'out/engineering/storage/r10-patterns/';
const R11 = 'out/engineering/storage/r11-integrated/';
const src = [
  [R11, '01-colossus-arrival', 'Colossus hall, arriving', true],
  [R11, '02-colossus-crown', 'Colossus crown, the boss arena', true],
  [R11, '03-colossus-climb', 'Colossus climb', true],
  [R11, '04-well-descent', 'Well descent', false],
  [R11, '05-rotor-interior', 'Inside the rotor stack', false],
  [R11, '06-bypass-through-machines', 'Around the blockage, through the machines', false],
  [R11, '07-trunk-weave', 'Power trunks woven through the towers', false],
  [R11, '08-turntable-hall', 'Turntable hall with levels above', false],
  [R11, '09-switchgear-integrated', 'Switchgear cliff, fought through', false],
  [R11, '10-drum-integrated', 'Round the drum and into it', false],
  [R10, '04-j-rotor-crossing', 'Crossing on the fallen rotor', false],
  [R10, '05-v-reveal-window', 'The reveal through the wall', false],
  [R10, '06-v-under-the-giant', 'Under the moving giant', false],
  [R10, '11-m-lifter-line', 'The lifter line', false],
  [R10, '12-m-transporter-rail', 'The transporter on the viaduct', false],
];
const shield = 'The boss\'s energy shield dome stays cyan: cyan is the shield\'s colour only.';

export const concepts = src.map(([dir, file, title, hasShield]) => ({
  id: file.replace(/^\d+-/, ''), section: 'engineering', title, place: `${title} (from ${dir.split('/').at(-2)} ${file.slice(0, 2)})`,
  view: 'Exactly the second attached picture\'s camera and framing.',
  brief: `${LOOK}${hasShield ? ' ' + shield : ''}`,
  refs: [dir + file + '.png'],
  materials: { original: ['Gunmetal', 'Heat-blackened steel', 'Copper busbars', 'Matte grey ceramic', 'Black composite rotors'], adapted: ['Welded plates'], decay: ['Smoky haze', 'Dead lamps', 'Scorch'] },
}));
