// The ship's rooms (map: 'ship'): where everyone starts, whether the giant and the robots find their way through the doors,
// whether anything ends up inside a wall or outside the rooms, whether bolts and mines stop at walls, locked doors, guard posts,
// and what the rooms cost per step. Run: node tools/check.mjs rooms   (SEED=n for other dice)
import { Sim, ready } from '../../src/sim.js';
import { V3 } from '../../src/math.js';
import { encodeState, Seen, Mirror } from '../../src/net.js';
// fixed dice, so a run can be repeated: SEED=7 node tools/check.mjs rooms
let seed = +process.env.SEED || 1;
Math.random = () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
await ready();

const f = (v, n = 1) => v.toFixed(n),
  where = (s, p) => {
    const r = s.map.roomAt(p.x, p.z),
      d = s.map.doorAt(p.x, p.z);
    return r ? r.id : d ? 'door ' + d.id : 'OUTSIDE';
  },
  idle = s => {
    for (const c of s.crew) {
      s.bind(c);
      s.steer(new V3(), c.F.pos.clone().add(new V3(0, 0, -3)));
    }
    s.bind(s.crew[s.me]);
  };
// inside a wall, a machine or a shut door, or out of every room and doorway (a body may touch a wall, not be in it)
const inside = (s, p) =>
  s.map.solids.some(b => p.x > b.x0 + 0.05 && p.x < b.x1 - 0.05 && p.z > b.z0 + 0.05 && p.z < b.z1 - 0.05) ||
  (!s.map.roomAt(p.x, p.z) && !s.map.doorAt(p.x, p.z));
let bad = 0;
const fail = msg => {
  bad++;
  console.log('  FAIL', msg);
};

// ---- 1. starts, and the giant and the robots coming to the fighters
for (const players of [1, 2]) {
  const s = new Sim({ map: 'ship', mobs: 6, players, life: 99999, foe: 'any' });
  console.log(`\n${players} fighter(s): start`);
  for (const c of s.crew) {
    console.log(`  fighter ${c.i} at ${f(c.F.pos.x)}, ${f(c.F.pos.z)} in ${where(s, c.F.pos)}`);
    if (where(s, c.F.pos) !== 'fab_bay') fail('fighter does not start in the bay');
  }
  console.log(`  giant at ${f(s.M.pos.x)}, ${f(s.M.pos.z)} in ${where(s, s.M.pos)}`);
  const posts = s.map.guards.map(g => new V3(g.x, 0, g.z)),
    spots = s.map.rooms.flatMap(r => r.robots).map(p => new V3(p.x, 0, p.z)),
    fromMap = p => spots.some(q => q.distanceTo(p) < 2) || posts.some(q => q.distanceTo(p) < 2.2);
  const born = s.mobs.map(z => z.pos.clone());
  console.log(
    `  robots: ${s.mobs.length} (${s.mobs.filter(z => z.guard).length} guards) in ${[...new Set(born.map(p => where(s, p)))].join(', ')}`,
  );
  if (!born.every(fromMap)) fail('a robot started away from the map spots');
  let giantAt = -1,
    first = -1,
    ms = 0,
    out = 0,
    worst = '',
    spawned = 0,
    strays = 0,
    chamber = 0;
  const arrived = new Set(),
    stay = new Map(),
    T = 120;
  let brief = 0;
  for (let k = 0; k < 120 * T; k++) {
    idle(s);
    const t0 = performance.now();
    s.step();
    ms += performance.now() - t0;
    for (const e of s.events)
      if (e.type === 'zarrive' && k > 0) {
        spawned++;
        if (!fromMap(e.p)) strays++;
      }
    s.events.length = 0;
    const near = p => Math.min(...s.crew.map(c => Math.hypot(c.F.pos.x - p.x, c.F.pos.z - p.z)));
    if (giantAt < 0 && near(s.M.pos) < 7) giantAt = s.time;
    for (const z of s.mobs)
      if (z.alive && !z.guard && near(z.pos) < 2.5 && !arrived.has(z.id)) {
        arrived.add(z.id);
        if (first < 0) first = s.time;
      }
    if (k % 30) continue;
    // nothing standing inside a wall or outside the rooms; no robot in the locked chamber or cage
    const bodies = [
      ...s.crew.filter(c => c.F.up).map(c => ['fighter', c.F.pos]),
      ['giant', s.M.pos],
      ...s.mobs.filter(z => z.alive && !z.rag).map(z => ['robot', z.pos]),
    ];
    for (const [n, p] of bodies) {
      if (inside(s, p)) {
        out++;
        worst = `${n} at ${f(p.x)}, ${f(p.z)} (${where(s, p)})`;
      }
      const r = s.map.roomAt(p.x, p.z);
      if (r && (r.id === 'reactor_chamber' || r.id === 'gravity_cage')) chamber++;
    }
    for (const p of s.parts) {
      if (!p.rb || p.attached || !p.col || p.col.collisionGroups() === 0) continue; // the dead sink through the floor on purpose
      const c = p.world(new V3(...p.b.mid));
      if (inside(s, c) || c.y < -0.5) {
        const n = (stay.get(p) || 0) + 1;
        stay.set(p, n);
        brief++;
        if (n === 4) {
          out++; // pressed in for a second: stuck, not just squeezed for a moment
          worst = `${p.owner === 'Z' ? 'robot' : p.owner === 'M' ? 'giant' : p.owner === 'F' ? 'fighter' : 'loose'} piece (${p.role}) at ${f(c.x)}, ${f(c.y)}, ${f(c.z)}`;
        }
      } else stay.delete(p);
    }
  }
  const mobsIn = s.mobs.filter(z => z.alive).map(z => where(s, z.pos));
  console.log(
    `  giant within 7 m of a fighter after ${giantAt < 0 ? 'never' : f(giantAt) + ' s'} (it walks in from the reactor room)`,
  );
  console.log(
    `  robots within 2.5 m of a fighter: first after ${first < 0 ? 'never' : f(first) + ' s'}, ${arrived.size} in all within ${T} s`,
  );
  console.log(
    `  robots now in: ${[...new Set(mobsIn)].join(', ')}; ${spawned} came in later, ${strays} away from the map spots`,
  );
  console.log(
    `  bodies or pieces stuck inside walls or outside rooms: ${out}${out ? ' (last: ' + worst + ')' : ''}; pieces squeezed into a wall for a moment: ${brief}; bodies in a locked room: ${chamber}`,
  );
  console.log(`  step ${f(ms / (120 * T), 2)} ms`);
  if (giantAt < 0 || giantAt > 30) fail('the giant did not reach the fighters in 30 s');
  if (first < 0 || first > 90) fail('no robot reached the fighters in 90 s');
  if (out) fail('something ended up inside a wall or outside the rooms');
  if (strays) fail('a robot came in away from the map spots');
  if (chamber) fail('a robot or the giant got into a locked room');
}

// ---- 2. bolts and mines stop at walls
{
  const s = new Sim({ map: 'ship', mobs: 0, foe: 'none', arm: 'gun' });
  s.equip('gun');
  const F = s.F,
    wallX = s.map.rooms.find(r => r.id === 'fab_bay').x0; // the bay's west wall, inner face
  let scorch = null,
    far = 0;
  for (let k = 0; k < 240; k++) {
    s.steer(new V3(), new V3(-30, 1.2, 0), false, false, null, new V3(-30, 1.2, 0));
    if (k % 30 === 0) s.use('attack');
    s.step();
    for (const b of s.bolts) far = Math.min(far, b.p.x);
    for (const e of s.events) if (e.type === 'scorch' && e.ground && Math.abs(e.p.y) > 0.2) scorch = e;
    s.events.length = 0;
  }
  console.log(
    `\nbolts fired west: farthest bolt x ${f(far, 2)}, wall face at ${wallX}; scorch on the wall at ${scorch ? f(scorch.p.x, 2) + ', ' + f(scorch.p.y, 2) : 'none'}`,
  );
  if (!scorch || far < wallX - 0.6) fail('a bolt went through the wall');
  // a beam
  s.reset();
  s.equip('gun');
  let beamEnd = null;
  for (let k = 0; k < 240; k++) {
    s.steer(new V3(), new V3(-30, 1.2, 0), false, k < 90, null, new V3(-30, 1.2, 0)); // hold E to load, then let go
    if (k === 2) s.use('bash');
    s.step();
    s.events.length = 0;
    if (s.F.beam && s.F.beam.b) beamEnd = s.F.beam.b.clone();
  }
  console.log(`beam west: ends at x ${beamEnd ? f(beamEnd.x, 2) : 'no beam'}`);
  if (!beamEnd || beamEnd.x < wallX - 0.6) fail('the beam went through the wall');
  // mines lobbed at a spot behind the wall
  s.reset();
  s.equip('mines');
  const stuck = [];
  for (let k = 0; k < 360; k++) {
    const aim = new V3(-16, 0, 0);
    s.steer(new V3(), aim, false, false, null, aim);
    if (k % 90 === 0) s.use('attack');
    s.step();
    for (const e of s.events) if (e.type === 'stick') stuck.push(e);
    s.events.length = 0;
    for (const m of s.mines) if (m.p.x < wallX - 1.05) fail('a mine flew through the wall');
  }
  console.log(
    `mines lobbed over the west wall: ${stuck.map(e => `${e.what} at ${f(e.p.x, 2)}, ${f(e.p.y, 2)}`).join('; ') || 'none stuck'}`,
  );
  if (!stuck.some(e => e.what === 'wall')) fail('no mine stuck to the wall');
}

// ---- 3. locked doors: shut while the machine that holds them works, open when it stops or when the door is forced
{
  const s = new Sim({ map: 'ship', mobs: 0, foe: 'none' }),
    m = s.map,
    a = new V3(2, 0, -16),
    b = new V3(-9, 0, -18),
    door = m.doors.find(d => d.id === 'chamber_door'),
    run = n => {
      for (let k = 0; k < n; k++) s.step();
      s.events.length = 0;
    };
  console.log(
    `\nlocked doors: ${m.doors
      .filter(d => d.lock)
      .map(d => `${d.id} (${JSON.stringify(d.lock)})`)
      .join(', ')}`,
  );
  run(30);
  const shut = m.route(a, b, 0.45),
    keyed = m.route(a, b, { r: 0.45, keys: ['lock_chamber'] }),
    ray = m.ray(new V3(-3, 1, -18), new V3(-1, 0, 0), 6);
  console.log(`  to the chamber while its lock works: stuck ${!!shut.stuck}, next ${f(shut.p.x)}, ${f(shut.p.z)}`);
  console.log(`  routed as if the lock were off: stuck ${!!keyed.stuck}, next ${f(keyed.p.x)}, ${f(keyed.p.z)}`);
  console.log(`  a line at the shut door stops at x ${ray ? f(ray.p.x, 2) : 'nothing'}`);
  if (!shut.stuck || keyed.stuck || !ray || ray.p.x < door.rect[2] - 0.01) fail('a locked door does not hold');
  s.systems.set('lock_chamber', 'on', 0); // the lock stops working (as if broken or cut off)
  run(30);
  const open = m.route(a, b, 0.45),
    ray2 = m.ray(new V3(-3, 1, -18), new V3(-1, 0, 0), 6);
  console.log(
    `  lock switched off: door locked ${door.locked}; stuck ${!!open.stuck}, next ${f(open.p.x)}, ${f(open.p.z)}; the line now stops at x ${ray2 ? f(ray2.p.x, 2) : 'nothing'}`,
  );
  if (door.locked || open.stuck || (ray2 && ray2.p.x > door.rect[0])) fail('the door stayed shut without its lock');
  // a fighter walks into the chamber through the open door, and is kept out once the lock works again
  const walk = (to, n) => {
    for (let k = 0; k < n; k++) {
      const w = s.route(s.F.pos, to, 0.4).sub(s.F.pos).setY(0);
      s.steer(w.length() > 0.3 ? w.normalize() : new V3(), to);
      s.step();
    }
    s.events.length = 0;
    return where(s, s.F.pos);
  };
  console.log(`  fighter walks to the chamber: ends in ${walk(b, 120 * 25)}`);
  if (where(s, s.F.pos) !== 'reactor_chamber') fail('the fighter could not walk through an open door');
  walk(new V3(2, 0, -16), 120 * 8);
  s.systems.set('lock_chamber', 'on', 1);
  run(30);
  console.log(`  fighter out, lock on: door locked ${door.locked}; fighter tries: ends in ${walk(b, 120 * 10)}`);
  if (!door.locked || where(s, s.F.pos) === 'reactor_chamber')
    fail('the door did not shut again, or the fighter walked through');
  // forcing: the door itself has health and armour
  const light = [],
    heavy = [];
  for (let k = 0; k < 3; k++) {
    s.hitMachine('chamber_door', 3, door.at);
    light.push(s.systems.lastHit.dealt);
  }
  let hits = 0;
  while (!s.systems.node('chamber_door').broken && hits < 200) {
    s.hitMachine('chamber_door', 12, door.at);
    heavy.push(s.systems.lastHit.dealt);
    hits++;
  }
  run(30);
  console.log(
    `  forcing the door: chops do ${light.join(', ')}; slams (12) break it in ${hits} blows; door locked ${door.locked}`,
  );
  if (light.some(d => d > 0) || hits >= 200 || door.locked)
    fail('the door cannot be forced, or light blows get through');
}

// ---- 3b. weapons on machines, and the fabricator's robots
{
  const s = new Sim({ map: 'ship', mobs: 0, foe: 'none' }),
    fab = s.machines.get('fabricator'),
    aim = fab.p.clone().setY(1.2),
    got = [];
  const shoot = (arm, n, every, fire = 'attack') => {
    s.reset();
    s.equip(arm);
    got.length = 0;
    for (let k = 0; k < n; k++) {
      s.steer(new V3(), aim, false, false, null, aim);
      if (k % every === 0) s.use(fire);
      s.step();
      for (const e of s.events) if (e.type === 'machine') got.push(e);
      s.events.length = 0;
    }
    return got.slice();
  };
  const bolts = shoot('gun', 240, 30),
    mines = shoot('mines', 480, 120);
  console.log(
    `\nfabricator (armour 2) from ${f(s.F.pos.x)}, ${f(s.F.pos.z)}: bolts ${bolts.length} hits, ${bolts.filter(e => e.armor).length} stopped by armour; mines ${mines.length} hits, dealt ${mines.map(e => f(e.dealt)).join(', ')}`,
  );
  if (!bolts.length || bolts.some(e => e.dealt > 0))
    fail('bolts did not reach the fabricator, or got through its armour');
  if (!mines.some(e => e.dealt > 0)) fail('mines did no harm to the fabricator');
  // melee: walk up to the fabricator and swing
  s.reset();
  s.equip('sword');
  const front = fab.p.clone().add(new V3(0, 0, fab.box.z1 - fab.p.z + 1.1));
  for (let k = 0; k < 120 * 6; k++) {
    const w = s.route(s.F.pos, front, 0.4).sub(s.F.pos).setY(0);
    s.steer(w.length() > 0.2 ? w.normalize() : new V3(), aim);
    s.step();
  }
  s.events.length = 0;
  const cuts = [];
  for (let k = 0; k < 120 * 6; k++) {
    s.steer(new V3(), aim, false, false, null, aim);
    if (k % 120 === 0) s.use('attack');
    s.step();
    for (const e of s.events) if (e.type === 'machine') cuts.push(e);
    s.events.length = 0;
  }
  console.log(
    `sword at the fabricator from ${f(s.F.pos.x)}, ${f(s.F.pos.z)}: ${cuts.length} hits (${cuts.map(e => e.how + ' ' + f(e.dealt)).join(', ')}); health ${f(s.systems.node('fabricator').health * 100)}%`,
  );
  if (!cuts.some(e => e.dealt > 0)) fail('sword swings do not hurt a machine');
  // robots: in the ship they come out of the fabricator, not from thin air
  const r = new Sim({ map: 'ship', mobs: 3, foe: 'none' });
  let out = 0,
    starved = false;
  for (let k = 0; k < 120 * 60; k++) {
    if (k % 240 === 0)
      for (const z of r.mobs)
        if (z.alive && !z.guard) r.killMob(z, { kind: 'blunt', at: z.pos.clone().setY(1), dir: new V3(0, 0, 1) });
    idle(r);
    r.step();
    for (const e of r.events) {
      if (e.type === 'sys' && e.what === 'robot_out') out++;
      if (e.type === 'sys' && e.what === 'starved') starved = true;
    }
    r.events.length = 0;
  }
  console.log(
    `fabricator: ${out} robots walked out in 60 s while the others were killed every 2 s; ran out of scrap: ${starved}; scrap left ${f(r.systems.node('fabricator').scrap)}, pile ${f(r.systems.node('scrap_hold').scrap)}`,
  );
  if (out < 3) fail('the fabricator does not send robots out');
}

// ---- 4. a shared game: the page's mirror builds the same rooms from the map's name, and follows which doors are shut
{
  const s = new Sim({ map: 'ship', mobs: 2, players: 2 }),
    seen = new Seen(),
    m = new Mirror(),
    send = () => m.apply(encodeState(s, 1, seen, []));
  for (let k = 0; k < 40; k++) s.step();
  send();
  const same =
    m.map &&
    m.map.walls.length === s.map.walls.length &&
    [...m.machines.keys()].join() === [...s.machines.keys()].join() &&
    m.map.doors.every((d, i) => d.locked === s.map.doors[i].locked);
  s.systems.set('breaker', 'on', 0); // the cage door is held by the breaker's power
  for (let k = 0; k < 40; k++) s.step();
  send();
  const open = !m.map.doors.find(d => d.id === 'cage_door').locked,
    sysSame = JSON.stringify(m.systems && m.systems.snapshot()) === JSON.stringify(s.systems.snapshot());
  console.log(
    `\nmirror: map ${m.map ? m.map.name : 'none'}, ${m.map ? m.map.walls.length : 0} wall boxes, ${m.machines.size} machines, same as the host: ${!!same}; cage door opened on the page: ${open}; systems the same: ${sysSame}`,
  );
  if (!same || !open || !sysSame) fail('the mirror does not build the same rooms or systems');
}

// ---- 5. cost per step: the same fight in the arena and in the ship
for (const map of ['arena', 'ship']) {
  const s = new Sim({ map, mobs: 6, life: 99999 });
  let ms = 0;
  for (let k = 0; k < 120 * 30; k++) {
    idle(s);
    const t0 = performance.now();
    s.step();
    ms += performance.now() - t0;
    s.events.length = 0;
  }
  console.log(`\nstep time, ${map}, 6 robots, 30 s: ${f(ms / 3600, 2)} ms`);
}
console.log(bad ? `\n${bad} FAILED` : '\nall rooms checks passed');
