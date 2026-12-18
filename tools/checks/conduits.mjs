// The ship's conduits on their own (no Sim, no drawing): where each link runs, what carries it, and that nothing lies where
// it should not. Checks: every link with a body is laid; bodies never sit inside a machine; floor-level pieces only (all below
// the cutaway's wall stub); the same input always gives the same conduits.
// Run: node tools/check.mjs conduits
import { ShipMap, MAPS } from '../../src/map.js';
import { Systems } from '../../src/systems.js';
import { layConduits, conduitsFor, CARRIERS } from '../../src/conduits.js';

const map = new ShipMap(MAPS.ship, 'ship'),
  sys = new Systems(),
  t0 = performance.now(),
  C = conduitsFor(map, sys.links()),
  ms = performance.now() - t0;
let bad = 0;
const fail = s => {
  bad++;
  console.log('  FAIL ' + s);
};
const where = (x, z) => {
  const d = map.doorAt(x, z);
  if (d) return 'door:' + d.id;
  const r = map.nearRoom(x, z);
  return r ? r.id : '?';
};
for (const c of C.list) {
  const len = c.segs.reduce((s, q) => s + q.len, 0),
    kinds = {};
  for (const s of c.segs) kinds[s.kind] = +((kinds[s.kind] || 0) + s.len).toFixed(1);
  const rooms = [];
  for (const s of c.segs) {
    const r = s.room;
    if (r && rooms[rooms.length - 1] !== r) rooms.push(r);
  }
  console.log(
    `${c.key.padEnd(34)} ${(c.carrier || '-').padEnd(5)} ${len.toFixed(1).padStart(5)} m  ${JSON.stringify(kinds)}`,
  );
  console.log(`${''.padEnd(34)} via ${rooms.join(' > ')}`);
  if (c.pts[0].y > 0.45 || c.pts.some(p => p.y > 0.45)) fail(c.key + ': above the wall stub');
}
for (const [i, l] of sys.links().entries())
  if (CARRIERS[l.flow] && !C.byKey.get(`${i}:${l.from}>${l.to}`)) fail(`link ${i} ${l.from}>${l.to} not laid`);
// bodies never inside a machine or prop box (ports end on the face)
const boxes = [...map.machines.values(), ...map.props].map(m => m.box);
for (const r of C.runs) {
  if (r.mount === 'port') continue;
  for (let t = 0; t <= 1; t += 0.1) {
    const x = r.a.x + (r.b.x - r.a.x) * t,
      z = r.a.z + (r.b.z - r.a.z) * t;
    if (boxes.some(b => x > b.x0 + 0.01 && x < b.x1 - 0.01 && z > b.z0 + 0.01 && z < b.z1 - 0.01))
      fail(`run ${r.carrier} ${r.mount} at ${x.toFixed(2)},${z.toFixed(2)} inside a machine`);
  }
}
const byCarrier = {};
for (const r of C.runs) byCarrier[r.carrier + ' ' + r.mount] = (byCarrier[r.carrier + ' ' + r.mount] || 0) + 1;
console.log('runs', C.runs.length, JSON.stringify(byCarrier));
console.log('widest tray', Math.max(...C.runs.filter(r => r.carrier === 'tray').map(r => r.members.length)), 'cables');
const shared = C.runs.filter(r => r.off !== 0);
console.log(
  'pieces moved aside to share a cell',
  shared.length,
  shared.map(r => `${r.carrier}@${where(r.a.x, r.a.z)}`).join(' '),
);
// the same again, laid fresh: identical
const again = layConduits(
  map,
  C.list.map(c => ({ key: c.key, link: c.link, from: c.from, to: c.to, flow: c.flow })),
  (MAPS.ship.conduits || {}).hints || {},
);
if (JSON.stringify(again.runs) !== JSON.stringify(C.runs)) fail('not the same when laid again');
console.log(`laid in ${ms.toFixed(0)} ms; ${bad ? bad + ' FAILED' : 'all fine'}`);
if (bad) process.exitCode = 1;
