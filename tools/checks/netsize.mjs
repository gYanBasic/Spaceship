// Where a shared game's bytes go: per message, head (JSON) vs transforms vs shapes, and which parts change shape most.
import { Sim, ready } from '../../src/sim.js';
import { encodeState, Seen } from '../../src/net.js';
await ready();
const sim = new Sim({ players: 2, mobs: 6 }),
  seen = new Seen(),
  why = new Map();
const part = {},
  evs = {};
let head = 0,
  total = 0,
  shapes = 0,
  msgs = 0,
  ev = [];
sim.cfg.foe = 'any';
for (let k = 0; k < 30 * 120; k++) {
  if (k % 120 === 0) {
    sim.bind(sim.crew[0]);
    sim.use('attack');
  }
  sim.step();
  ev.push(...sim.events);
  sim.events.length = 0;
  if (k % 4) continue;
  for (const p of sim.parts)
    if (seen.shape.get(p.id) !== p.version && seen.shape.has(p.id)) {
      const key = p.owner + ':' + p.role;
      why.set(key, (why.get(key) || 0) + 1);
    }
  const before = new Map(seen.shape),
    buf = encodeState(sim, 0, seen, ev),
    d = new DataView(buf),
    n = d.getUint32(0, true);
  ev = [];
  msgs++;
  total += buf.byteLength;
  head += n;
  const h = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, n)));
  for (const k in h) part[k] = (part[k] || 0) + JSON.stringify(h[k]).length;
  for (const e of h.ev) evs[e.type] = (evs[e.type] || 0) + JSON.stringify(e).length;
  shapes += [...sim.parts].filter(p => before.get(p.id) !== p.version).length;
}
console.log(
  `per message: ${(total / msgs / 1024).toFixed(2)} KB, head ${(head / msgs / 1024).toFixed(2)} KB, shapes/msg ${(shapes / msgs).toFixed(1)}, parts ${sim.parts.size}`,
);
console.log([...why].sort((a, b) => b[1] - a[1]).slice(0, 12));
console.log(Object.fromEntries(Object.entries(part).map(([k, v]) => [k, Math.round(v / msgs)])));
console.log(
  Object.fromEntries(
    Object.entries(evs)
      .sort((a, b) => b[1] - a[1])
      .slice(0, 8)
      .map(([k, v]) => [k, Math.round(v / msgs)]),
  ),
);
