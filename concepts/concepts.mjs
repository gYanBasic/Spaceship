// Concept briefs for the ship's technologies. Each one is shown in its place in
// the ship, from the game's camera, with the materials it is made of.
// gen.mjs sends STYLE + the brief to the image model; board.mjs lays the results out.

export const STYLE = `Concept art for VoxelClash, a co-op action RPG.
SETTING: the inside of a vast first-contact starship carrying humanity's envoy to an alien world. It was built for robots, not people, using technology centuries beyond ours, and it has been in disarray for centuries: high technology gone dishevelled, at times post-apocalyptic. Its robots walk on floors and see by visible light, so spaces have floors at several levels and are lit.
CAMERA: a high three-quarter view looking down at about 55 degrees, like the camera of an isometric action RPG, wide enough to read the whole space and how it is used. Show 2 to 4 small robots for scale, copied from the attached reference robot, our player character: keep its exact design, proportions and voxel build (slim adult proportions, pale plates over a dark graphite frame, a small head with a dark visor, thin white light strips on chest, forearm and shins). Elegant design built with visible voxelization. Use the reference ONLY for the robot's design; ignore its background, floor and lighting.
MATERIALS MUST READ AS ENGINEERED: metals are metal (satin alloy with crisp machined edges, fine panel seams, sharp specular highlights), ceramics are smooth matte composite, glass is clear sapphire. Never stone, sandstone, concrete, rock, plaster, bone or wood textures; nothing looks carved or eroded. Wear is industrial: scratches, dust, soot, scorch, pitting.
ONE FAMILY: robots and ship share one visual language: elegant geometry with gentle voxel touches or hints.
ARCHITECTURE: grand, smooth, elegant forms (curves, tapers, points, sharp edges) built as real load-bearing engineering, and every big form is a working part of the ship whose shape follows its job. The forms carry small boxy detail at robot scale, in the same language as the robot: stepped plates, small blocks, panel insets, machine-readable block codes instead of text. Asymmetric and composed, one dominant form and a few secondary ones; no repeated modules, no radial or mirror symmetry, no square defaults.
TWO LAYERS: the original design underneath, then centuries of decay and the robots' improvised adaptations on top. Adaptations are thinner, rougher and bracketed on, so the original still reads beneath them.
LIGHT AND COLOUR: real lighting with satin, softly reflective surfaces, volumetric haze and light shafts. Every section of the ship has its own look, given below as SECTION: follow its base colours, light colour and haze colour strictly, so this space looks clearly different from other sections. Do NOT tint the image pink, lavender, mauve or purple, and do not fall back to an all-grey image. Light is used as objects: lamps, light rings, beams. LIGHT SOURCES MUST MAKE SENSE: every light comes from a visible, plausible source placed for its job: work lamps over work areas, light-network relays and strips along routes, glow from hot or energised equipment, indicator lights on machines. Spaces where robots work and walk are lit well enough to work in and to read clearly from the game camera: floors, edges, drops and hazards are visible. No unexplained glow, no light from nowhere; darkness only where lamps have died or power is cut. Small accents on top of the section's look: green status lights for the original ship mind, and rare, unsteady red for the hostile mind. Dead lamps among working ones.
NEVER: wood, wooden planks or wooden structures of any kind (improvised things are torch-cut metal plate, alloy crates and cable); plants; humans; letters, numbers, words, signs or logos anywhere (markings are abstract block patterns, like square machine codes); cartoon or toy style; flat shading; clean minimal sci-fi; steampunk or Victorian industry (no spoked wheels, valve handwheels, round dial gauges, caged lanterns, rows of rivets, brass ornament). Even the most industrial parts are high technology centuries beyond ours: sealed, precisely machined, integrated forms; status shown by light bars and block codes, never dials.
STYLE: detailed, realistic, painterly concept art for a game, cinematic but readable.`;

// Ship sections: each has its own look. Concepts name their section by key.
export const SECTIONS = {
  decks: {
    name: 'Working decks', ids: ['deck', 'swarm', 'assembly'],
    look: 'Base: medium warm-grey alloy with large panels painted in faded zone colours, muted brick red and slate blue, worn back to bare metal at edges. The robots\' settled corners add patchwork salvaged panels of mixed colours and hand-placed warm lamps. Light: warm white. Haze: light and warm.',
  },
  structure: {
    name: 'Hull and structure', ids: ['plasma', 'relief', 'tension', 'nanohull', 'gravity'],
    look: 'Base: dark blue-grey to near-black titanium alloy, brushed, with pale ceramic inserts. Light: crisp cold-white light shafts and thin blue-white edge strips. Haze: clean, cool grey-blue, thin. Feels vast, structural and austere.',
  },
  engineering: {
    name: 'Engineering: power and heat', ids: ['beams', 'flywheel', 'coolant', 'droplet'],
    look: 'High-tech engineering: robust and functional, but far-future. Base: dark gunmetal and heat-blackened alloy in sealed, precisely machined housings with smooth integrated forms and stepped voxel detail; copper only where it does a job (busbars, coil windings seen through slots). Light: hot amber and orange from glowing field coils, heat vents and hot metal, plus harsh white work lamps and light-bar status strips. Haze: warm, smoky brown-amber. Feels hot, loud and heavy, and advanced.',
  },
  cryo: {
    name: 'Cryogenics and computing', ids: ['datacentre', 'ring'],
    look: 'Base: deep blue-black alloy, polished silver and gold, thick white frost and ice. Light: cold cyan and ice-white. Haze: cold pale-blue mist hugging the floor. Feels silent, cold and precious.',
  },
  logistics: {
    name: 'Logistics and transport', ids: ['maglev', 'cointube', 'transit', 'sleds', 'couriers'],
    look: 'Base: steel plating painted in faded teal-green and off-white bands, scuffed through to bare metal; hazard markings as abstract amber and black blocks. Light: bright neutral-white strip lighting and amber warning lights. Haze: thin, clear and neutral. Feels busy, fast and functional.',
  },
  matter: {
    name: 'Recycling and matter', ids: ['powder'],
    look: 'Base: dusty khaki and ochre-coated metal, galvanised steel, dark brown grime. Light: yellow sodium-like lamps. Haze: thick, dusty yellow-brown. Feels dirty, crowded and worn.',
  },
  bow: {
    name: 'The bow', ids: ['bowshield'],
    look: 'Base: scorched black ablative carbon and charcoal composite, white frost. Light: mostly dark; the violet-white glow of the dust-crystal lattice and its plasma field is the main light. Haze: very thin. Feels like the edge of the ship facing the void.',
  },
  embassy: {
    name: 'Embassy: built for humans and aliens', ids: ['embassy'],
    look: 'Base: warm ivory ceramic, bronze and brushed brass trim, deep blue-black glass. Light: soft golden light, like late daylight. Haze: almost none. Feels ceremonial, human and out of place in a robot ship.',
  },
};
const sectionOf = (id) => Object.values(SECTIONS).find((s) => s.ids.includes(id));

// Shared material vocabulary, so every concept speaks the same language.
// original: what the builders made. adapted: what the robots added. decay: what the centuries did.
export const concepts = [
  {
    id: 'deck', title: 'A typical robot deck',
    place: 'An ordinary working deck in the middle of the ship: the baseline every other area departs from.',
    brief: `A large working deck where robots walk and work. Floors at three heights joined by ramps. Passages sized to different machines side by side: a tiny hatch for swarm robots next to a huge haul tunnel for giant machines. Every system runs in the open: cable trays, coolant pipes in parallel runs, access panels everywhere. Lamps are also network relays: light rings in the ceiling carry data, with a few dead. Surfaces carry machine-readable block codes. Robots later added a bolted catwalk and a sealant-foam patch over a breach.`,
    materials: {
      original: ['Hull alloy: pale grey, satin, stepped plates', 'Ceramic composite panels: matte off-white', 'Sapphire-glass lamp lenses and relay rings', 'Graphite cable trays and parallel coolant pipes'],
      adapted: ['Torch-cut salvaged plate, bolted on', 'Cable bundles strung loose', 'Sealant foam over a breach'],
      decay: ['Dust in corners', 'Soot above dead lamps', 'Missing panels'],
    },
  },
  {
    id: 'plasma', title: 'Plasma window',
    place: 'Where a pressurised deck meets a vacuum area (a radiator gallery or hangar).',
    brief: `A large doorway between a pressurised deck and a vacuum area beyond. Instead of a door, a thin sheet of glowing plasma fills the opening, held between heavy electrode jambs and ring magnets; it holds the air in while robots walk straight through it. On the vacuum side surfaces are frosted and dark. Robots added a crude backup shutter frame and foam patches around the jambs.`,
    materials: {
      original: ['Tungsten electrode jambs, scorched tips', 'Superconducting ring magnets with frost', 'Ceramic composite surround', 'Plasma sheet: violet-white glow'],
      adapted: ['Torch-cut backup shutter frame', 'Sealant foam around the jambs'],
      decay: ['Scorch on the electrodes', 'Frost on the vacuum side', 'Pitted floor at the threshold'],
    },
  },
  {
    id: 'relief', title: 'Gravity-relieved structure',
    place: 'A great hall whose vast, thin spans stand because gravity machines in the structure lift part of their weight. Tier 1: the builders\' peak technology.',
    brief: `A great hall spanned by immense, impossibly thin arches and floor spans, far too slender to stand by strength alone. At their joints sit heavy relief nodes: gravity machines that lift part of the structure's weight, each with a faint glow and a visible ripple distorting the haze around it. One node has died: its span has sagged and cracked, and robots have propped it with crude scrap columns and cable stays.`,
    materials: {
      original: ['Dark titanium alloy spans, brushed, knife-thin', 'Relief nodes: heavy alloy housings with a field glow and haze ripple', 'Pale ceramic inserts', 'Thin blue-white edge strips'],
      adapted: ['Scrap columns propping a sagging span', 'Cable stays'],
      decay: ['A dead node and a cracked, sagging span', 'Dust', 'Dead edge strips'],
    },
  },
  {
    id: 'tension', title: 'Nanotube tension floors',
    place: 'A deep void crossed by thin suspended decks: a natural fighting arena.',
    brief: `A deep vertical void crossed by very thin, elegant decks hung from nearly invisible dark cables, like suspension bridges, anchored to the walls at heavy nodes. The decks are knife-thin and strong. Robots fight on one suspended platform. One deck has dropped on one side and hangs askew. Robots welded rough plate bridges between decks.`,
    materials: {
      original: ['Carbon-nanotube cables: black, satin, very thin', 'Graphene-laminate deck plates: dark, thin edges', 'Hull alloy anchor nodes', 'Edge light strips'],
      adapted: ['Welded plate bridges', 'Cable bundles lashed to the cables'],
      decay: ['A dropped, tilted deck', 'Snapped cable ends', 'Dust on the decks'],
    },
  },
  {
    id: 'datacentre', title: 'Quantum minds',
    place: 'Deep in the ship, behind tanks and cargo: where the minds live. SOLUS sits in one. Tier 1: far beyond today\'s computers.',
    brief: `A cold, quiet hall deep inside the ship where the ship's minds run. Tall cores of grown crystal, taller than ten robots, stand in heavy gold cradles, frosted and lit faintly from within, linked by insulated cryogenic lines and light conduits. Walkways at two levels between them. Faint green inner light in most; one far core pulses with an unsteady red light. Some cores are dark and frosted solid. Robots maintain the lines. This is far-future technology: no visible 20th or 21st century lab equipment.`,
    materials: {
      original: ['Grown crystal cores, lit from within', 'Gold cradles', 'Deep blue-black alloy', 'Insulated cryo lines and light conduits'],
      adapted: ['Spliced cable bundles', 'Torch-cut access platforms'],
      decay: ['Thick frost on dead cores', 'Coolant crust on the floor', 'Dark cores'],
    },
  },
  {
    id: 'droplet', title: 'Liquid-droplet radiator gallery',
    place: 'A long gallery along the hull where the ship sheds its heat.',
    brief: `A very long radiator gallery open to space, seen from an inner walkway behind sapphire windows. Emitter heads spray sheets of glowing orange molten-metal droplets that fall in long curtains across the dark gallery into collector troughs, where they are pumped back. One collector is broken and droplets spill onto the deck, cooling into grey crusts. Robots built a rough shield wall at the break.`,
    materials: {
      original: ['Liquid tin droplets: glowing orange', 'Ceramic emitter heads', 'Refractory alloy collector troughs', 'Sapphire viewing windows'],
      adapted: ['Torch-cut shield wall', 'Bolted catwalk'],
      decay: ['Spilled metal cooled into grey crust', 'Scorch', 'Pitted troughs'],
    },
  },
  {
    id: 'beams', title: 'Beamed power',
    place: 'A hall crossed by power beams between emitters and receivers.',
    brief: `A tall hall crossed by bright, sharp beams of light running from emitter turrets to receiver panels on machines, visible in the haze. Robots walk beneath, keeping clear. Robots rigged a crude mirror on a scaffold to divert part of one beam to their settlement. A dead receiver hangs dark.`,
    materials: {
      original: ['Emitter turrets: hull alloy with sapphire optics', 'Receiver panels: dark photovoltaic tiles', 'Beams: white with a slight warm core'],
      adapted: ['Salvaged mirror on a scaffold', 'Cable bundles to the settlement'],
      decay: ['Scorch where beams strayed', 'A dead receiver', 'Dust in the beams'],
    },
  },
  {
    id: 'maglev', title: 'Magnetic levitation freight',
    place: 'A cargo hall where pallets float along superconducting rails.',
    brief: `A cargo hall with superconducting rails along the floor and up one wall, cold and frosted, with cargo pallets floating a hand's width above them, gliding. Robots walk beside the rails. Where the cooling failed, a pallet has dropped onto the rail and spilled. Robots added ramps over the rails.`,
    materials: {
      original: ['Superconducting rails with frost', 'Ceramic rail beds', 'Hull alloy pallets with block codes', 'Cryo lines along the rails'],
      adapted: ['Torch-cut ramps over the rails', 'Strapped cargo'],
      decay: ['A dropped pallet', 'Coolant crust', 'Scuffed rail beds'],
    },
  },
  {
    id: 'powder', title: 'Powder matter streams',
    place: 'Between the recyclers and the fabricators: the matter flow made visible.',
    brief: `A recycling hall where everything is ground into feedstock powder that flows through translucent pipes towards a large fabricator. The powder is visible racing inside the pipes, grey and metallic. Hoppers, grinders, sorting machines. One pipe is broken, releasing a drifting cloud of metallic dust that dims the lights. Robots patched other pipes with foam and clamps.`,
    materials: {
      original: ['Sapphire-glass pipe sections', 'Metallic feedstock powder', 'Hull alloy hoppers and grinders', 'Ceramic composite fabricator shell'],
      adapted: ['Clamps and sealant foam on pipes', 'Scrap piles waiting to be fed'],
      decay: ['Metallic dust settled everywhere', 'A broken pipe and dust cloud', 'Soot'],
    },
  },
  {
    id: 'bowshield', title: 'Bow dust shield',
    place: 'Outside the very front of the ship: the vacuum gap between the bow\'s ablative plate and the dust-crystal lattice held out ahead of it. At this speed every dust grain hits like a bomb.',
    brief: `A vast dark vacuum gap at the front of the ship. On one side rises the outer face of the bow's ablative plate, an immense curved wall, deeply pitted, cratered and worn thin by centuries of impacts, with frost. Maintenance gantries and a broad platform run along its face, where robots work (an arena space). Across the gap, out ahead of the ship, hangs the dust-crystal lattice: a vast glowing curtain of countless points of light locked in a faint plasma field, held in place by tall field-emitter pylons rising from the plate's rim. Small bright flashes spark across the lattice where incoming dust strikes and vaporises, and loosened points drift back into place. Beyond the lattice, black space and stars. The lattice is the main light of the scene.`,
    materials: {
      original: ['Ablative carbon plate: black, pitted, cratered', 'Dust-crystal lattice: glowing points in plasma', 'Field-emitter pylons: hull alloy with emitter heads', 'Maintenance gantries: dark titanium alloy'],
      adapted: ['Scrap shoring patching thin spots in the plate', 'Cable bundles along the gantries'],
      decay: ['Craters and ablation scars', 'Frost', 'A dead pylon with a dim gap in the lattice'],
    },
  },
  {
    id: 'nanohull', title: 'Nano-matter hull',
    place: 'A main corridor along the hull, whose skin is made of programmable nano-machines. Tier 1: the same technology as the envoy\'s body.',
    brief: `A wide main corridor whose outer wall is skinned in programmable nano-matter: countless tiny shining cubes, like a fine glittering voxel grain. Where the wall was damaged, the grain visibly crawls inward in flowing streams of tiny cubes to rebuild it, fed by matter lines. In one section the feed is cut: the damage stays open, the grain dull and dead around it, and robots have bolted a crude plate over it. A robot scrapes dead grain off the wall into a container to salvage it.`,
    materials: {
      original: ['Nano-matter skin: a grain of tiny shining cubes', 'Matter feed lines behind the wall', 'Dark titanium alloy frame', 'Pale ceramic floor'],
      adapted: ['Bolted plate over dead damage', 'Salvage containers of harvested grain'],
      decay: ['Dull, dead grain around an open breach', 'Dust'],
    },
  },
  {
    id: 'cointube', title: 'Coil-tube cargo',
    place: 'A cargo tube crossing a hall: pods fired at hundreds of metres a second.',
    brief: `A long tube ringed with magnetic coils running across a hall. A pulse of light runs down the coil rings just ahead of a cargo pod that is only a streak. Robots cross on a bridge over the tube. In one place a pod burst through the tube wall and a nearby wall; robots shored it up.`,
    materials: {
      original: ['Superconducting coil rings with frost', 'Hull alloy tube casing', 'Light pulse along the rings', 'Pods: hull alloy with block codes'],
      adapted: ['Bolted bridge', 'Scrap shoring at the breach'],
      decay: ['A burst tube section', 'Scorch', 'Dead rings'],
    },
  },
  {
    id: 'transit', title: 'Vacuum tube transit',
    place: 'A transit station: the player\'s fast travel.',
    brief: `A transit station with sealed transparent tubes entering from the dark; a capsule flashes past behind glass, another waits at the platform with its door open. Robots wait on the platform. One line is dead and dark, its tube cracked. Robots set up a crude market stall at the platform edge, made of torch-cut metal plate, alloy crates and cable, with hand-placed lamps.`,
    materials: {
      original: ['Sapphire tube sections', 'Hull alloy capsules', 'Ceramic composite platform', 'Light rings along the tubes'],
      adapted: ['Scrap stall', 'Cable bundles', 'Hand-placed lamps'],
      decay: ['A dead line', 'A cracked tube', 'Dust'],
    },
  },
  {
    id: 'sleds', title: 'Fast freight sleds',
    place: 'A long hall that is also a fighting arena: sleds cross it on a rhythm.',
    brief: `A long hall with heavy rails sunk into the floor. Warning lights ripple along the rail ahead of a freight sled streaking through. Robots on both sides, mid-fight, one leaping clear. Robots painted crude warning blocks along the rail.`,
    materials: {
      original: ['Rails sunk in the floor, hull alloy', 'Warning light strips in the rails', 'Sleds: heavy alloy with ceramic noses'],
      adapted: ['Crude warning blocks', 'Bolted barriers'],
      decay: ['Scorch along the rails', 'Wreck of an old sled pushed aside'],
    },
  },
  {
    id: 'ring', title: 'Antimatter factory ring',
    place: 'A colossal accelerator ring that makes the antimatter specks, passing through several decks. Tier 1: the builders\' peak technology.',
    brief: `A segment of a colossal ring curving through several decks. It is far-future technology, not a 20th or 21st century particle accelerator: a smooth, seamless channel of dark alloy and frost, with the beam inside visible through a continuous slot as a line of intense white-blue light, and field rings floating around the channel at intervals without touching it. Robots on walkways are tiny beside it. One section is open for repair, its housing peeled back.`,
    materials: {
      original: ['Seamless dark alloy channel', 'Beam slot: intense white-blue light', 'Floating field rings', 'Frost'],
      adapted: ['Repair scaffold', 'Cable bundles'],
      decay: ['Frost', 'Dust on the housings'],
    },
  },
  {
    id: 'flywheel', title: 'Giant flywheel bank',
    place: 'The ship\'s energy bank: flywheels the size of buildings.',
    brief: `A hall of huge flywheel discs in heavy housings, edges spinning so fast they blur. Inspection galleries wrap around them. One housing is cracked and its disc is still; debris lies scattered where a fragment once tore out through the deck.`,
    materials: {
      original: ['Carbon-fibre composite discs', 'Massive hull alloy housings', 'Magnetic bearing rings', 'Inspection gallery lights'],
      adapted: ['Torch-cut patch over the tear', 'Bolted gallery'],
      decay: ['A torn-out fragment and debris', 'Soot', 'Dust'],
    },
  },
  {
    id: 'couriers', title: 'Courier swarms',
    place: 'A hall where tiny courier drones stream along the light network.',
    brief: `A hall with a network of light rings and light tracks across the ceiling. Hundreds of tiny courier drones, each no bigger than a robot's hand, stream along these tracks in long, dense, flowing lines like rivers of moving points of light, with motion streaks showing their speed; the lines branch, merge and peel off into small ceiling hatches. Robots below look up. Not enemies: part of the ship's life. The drones are the main subject, not the rings.`,
    materials: {
      original: ['Light rings: sapphire and hull alloy', 'Tiny drones: alloy with lights', 'Ceiling hatches'],
      adapted: ['Cable bundles'],
      decay: ['Dead rings', 'Dust'],
    },
  },
  {
    id: 'coolant', title: 'Coolant main lines',
    place: 'The main coolant loop running through an engineering hall.',
    brief: `An engineering hall with huge pipes of pumped liquid metal; glass sections show glowing liquid metal racing through. Big pumps. One line is leaking; a jet of liquid metal has crusted on the floor. Robots built a bypass from salvaged pipe.`,
    materials: {
      original: ['Liquid-metal coolant: faint glow', 'Sapphire pipe sections', 'Hull alloy pumps', 'Aerogel lagging'],
      adapted: ['Salvaged bypass pipe', 'Clamps'],
      decay: ['Coolant crust', 'Scorch', 'Pitting'],
    },
  },
  {
    id: 'embassy', title: 'Embassy window',
    place: 'One of the few rooms made for humans and the aliens: uncanny in a robot ship.',
    view: 'A lower three-quarter view, so the great window and the stars beyond are visible.',
    brief: `An embassy hall made for humans and the aliens to meet: human scale, stairs, a great window looking forward along the ship's flight. Outside, the ship flies at a large fraction of light speed, so the view is distorted by relativity: almost all the stars are crowded into one dense, bright blue-white cluster at the centre of the window, thinning quickly outwards, and the few stars near the window's edges are sparse, dim and deep red. No nebula, no galaxy, no planet: just this blue-to-red gradient of stars. Robots stand inside, out of place. Dust and a few dead lights; robots stored scrap in one corner.`,
    materials: {
      original: ['Sapphire window', 'Ceramic composite stairs', 'Polished hull alloy', 'Soft warm light'],
      adapted: ['Stored scrap', 'Cable bundles'],
      decay: ['Dust', 'Dead lights', 'Scuffed floor'],
    },
  },
  {
    id: 'gravity', title: 'Gravity machines',
    place: 'A deck\'s gravity plant: the machines that hold every robot to the floor. Tier 1: the one leap beyond known physics.',
    brief: `A deck seen with its floor partly opened up: below the floor plates, heavy gravity field emitters sit in rows, each a dense machine with a dark core and a faint ripple bending the haze and light above it. A maintenance pit exposes one. Across a broken boundary, part of the deck has lost its emitters: there loose crates, scrap and a robot float in zero-g, while the rest of the scene stands normally. Robots have tied cables across the dead zone to pull themselves through.`,
    materials: {
      original: ['Field emitters: dense dark cores in heavy alloy housings', 'Floor plates of dark titanium alloy', 'Haze ripple above working emitters', 'Power conduits'],
      adapted: ['Guide cables across the dead zone', 'Clamped cargo'],
      decay: ['A dead emitter row and floating debris', 'Dust drifting in zero-g'],
    },
  },
  {
    id: 'swarm', title: 'Micro-swarms at work',
    place: 'A working deck beside the hull, where a micro-swarm is busy. Tier 1: the same nano-matter as the envoy\'s body.',
    brief: `Two micro-swarms at work on a deck by the hull wall. In the foreground, a damaged robot stands still while a glittering cloud of tiny machines swirls around it, like sunlit dust: its missing forearm is being rebuilt from the elbow down, cube by tiny cube, half finished. Further back, a second swarm crawls over a breach in the hull wall as a shimmering grain, filling it from the edges inward. A feed line of grey matter powder runs to the swarm from a canister. Other robots watch or keep working. Far off, a dark corner where an idle swarm lies dormant as a faint dull dust on the floor.`,
    materials: {
      original: ['Micro-swarm: glittering cloud of tiny machines', 'Matter feed canister and line', 'Hull wall: dark titanium alloy and nano-matter skin', 'Deck plates'],
      adapted: ['Robot-made repair stand', 'Cable bundles'],
      decay: ['Dormant swarm as dull dust', 'A hull breach', 'Dust'],
    },
  },
  {
    id: 'assembly', title: 'Beam assembly',
    place: 'A gap in a working deck, bridged on the spot by beam assembly at a great cost in energy. Tier 1: the builders\' peak technology.',
    brief: `Robots stand at the edge of a gap where a walkway has collapsed into a deep shaft. Three heavy emitters on the walls project converging beams of light into the gap, shaping a field; a glowing cloud of nano-particles is fed in from a matter line, and inside the field cubes snap into place layer by layer, building a new bridge that is half finished, its completed part solid and its leading edge still a glowing swirl. Thick power cables to the emitters glow hot; a nearby lamp bank has dimmed from the power draw. Heat shimmer around the emitters.`,
    materials: {
      original: ['Assembly emitters: heavy alloy housings with sapphire optics', 'Beams: bright white-gold', 'Nano-particle cloud and new bridge of fused cubes', 'Heavy power cables, glowing hot'],
      adapted: ['Robot-made bracket mounting one emitter', 'Hand-run matter line'],
      decay: ['The collapsed walkway', 'Dimmed lamps', 'Scorch around the emitters'],
    },
  },
];

export const section = (id, key) => (key && SECTIONS[key]) || sectionOf(id);

export function prompt(c) {
  const m = c.materials, s = section(c.id, c.section);
  return `${STYLE}

THIS CONCEPT: ${c.title}. Where: ${c.place}
SECTION: ${s.name}. ${s.look}
${c.view ? `VIEW (this overrides CAMERA above): ${c.view}\n` : ''}${c.brief}
MATERIALS (show them clearly):
- Original: ${m.original.join('; ')}.
- Robots' adaptations: ${m.adapted.join('; ')}.
- Decay: ${m.decay.join('; ')}.`;
}
