// A shared game without the network: two players' fight is encoded every 4 steps and read back into a mirror,
// which must then hold the same parts, cubes and places as the real simulation. Also: how many bytes that takes.
import { Sim, ready } from '../../src/sim.js';
import { Driver } from '../../src/drive.js';
import { encodeState, readIntent, Mirror, Seen } from '../../src/net.js';
import { V3 } from '../../src/math.js';
await ready();
const sim = new Sim({ players: 2, mobs: 6 }),
  views = [0, 1].map(i => ({
    i,
    seen: new Seen(),
    mirror: new Mirror(),
    drive: new Driver(),
    events: [],
    bytes: 0,
    big: 0,
  }));
sim.bind(sim.crew[1]);
sim.equip('gun');
sim.bind(sim.crew[0]);
let bad = 0,
  steps = 0;
const T = 40;
for (let k = 0; k < T * 120; k++) {
  const byId = new Map([...sim.parts].map(p => [p.id, p]));
  for (const v of views) {
    // each one walks at the giant, aims at it and attacks now and then, as a page would send it
    const c = sim.crew[v.i],
      F = c.F,
      to = sim.M.pos.clone().sub(F.pos).setY(0),
      far = to.length() > 3.2;
    const o = readIntent(
      {
        wish: far ? to.normalize().toArray() : [0, 0, 0],
        aim: [sim.M.pos.x, 0.6, sim.M.pos.z],
        on: sim.M.alive ? sim.M.body.id : 0,
        at: [sim.M.pos.x, 1.5, sim.M.pos.z],
        mark: sim.M.alive ? sim.M.body.id : 0,
        hover: 0,
        rmb: false,
        lmb: k % 90 < 4,
        held: false,
      },
      byId,
    );
    sim.bind(c);
    v.drive.steer(sim, o);
    if (k % 90 === 0) v.drive.press(sim, 'attack', false);
  }
  sim.bind(sim.crew[0]);
  sim.step();
  steps++;
  for (const v of views) v.events.push(...sim.events);
  sim.events.length = 0;
  if (k % 4) continue;
  for (const v of views) {
    const buf = encodeState(sim, v.i, v.seen, v.events);
    v.events = [];
    v.bytes += buf.byteLength;
    v.big = Math.max(v.big, buf.byteLength);
    v.mirror.apply(buf);
    v.mirror.events.length = 0;
  }
  // compare one mirror against the truth
  const m = views[0].mirror;
  if (m.parts.size !== sim.parts.size) (bad++, console.log('parts', m.parts.size, sim.parts.size));
  for (const p of sim.parts) {
    const q = m.byId.get(p.id);
    if (!q) {
      bad++;
      continue;
    }
    const off = q.p.distanceTo(p.p);
    if (off > 3e-3) (bad++, bad < 5 && console.log('place', p.id, p.owner, p.role, off));
    if (q.grid.count !== p.grid.count)
      (bad++,
        bad < 5 &&
          console.log(
            'cubes',
            p.id,
            p.owner,
            p.role,
            p.z ? 'robot ' + p.z.id + (p.z.alive ? ' alive' : ' dead') : '',
            p.attached,
            q.grid.count,
            p.grid.count,
            p.version,
          ));
  }
  if (m.crew[1].F.arm !== 'gun' || m.F.i !== 0) bad++;
}
const m = views[1].mirror;
console.log(
  `${T} s, mismatches ${bad}, parts ${sim.parts.size}, robots alive ${sim.mobs.filter(z => z.alive).length}, giant ${sim.M.alive ? 'standing' : 'down'} ${sim.M.hp.toFixed(0)}`,
);
for (const v of views)
  console.log(
    `player ${v.i + 1}: ${(v.bytes / T / 1024).toFixed(1)} KB/s, biggest message ${(v.big / 1024).toFixed(1)} KB`,
  );
console.log(
  'player 2 mirror: me',
  m.me,
  'arm',
  m.arm,
  'bolts',
  m.bolts.length,
  'mines',
  m.mines.length,
  'time',
  m.time.toFixed(2),
);
