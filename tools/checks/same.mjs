// A fingerprint of one scripted fight with fixed dice: if a change is meant to leave single-player play exactly as it was,
// this prints the same lines before and after it. Run: node tools/check.mjs same
import { Sim, ready } from '../../src/sim.js';
import { V3 } from '../../src/math.js';

let seed = 12345;
Math.random = () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
await ready();

const r = x => x.toFixed(3);
for (const arm of ['sword', 'mallet', 'gun', 'mines']) {
  const s = new Sim({ arm, mobs: 6, foe: 'any' });
  s.equip(arm);
  let events = 0;
  for (let k = 0; k < 120 * 30; k++) {
    const F = s.F,
      near = s.mobs.filter(z => z.alive).sort((a, b) => a.pos.distanceTo(F.pos) - b.pos.distanceTo(F.pos))[0],
      foe = k % 1200 < 600 && near ? near.pos : s.M.pos,
      to = foe.clone().sub(F.pos).setY(0),
      d = to.length(),
      mark = k % 1200 < 600 && near ? near.parts.torso || null : s.M.body;
    s.steer(
      d > 2.2 ? to.normalize() : new V3(),
      foe.clone().setY(arm === 'gun' ? 1.2 : 0),
      k % 700 > 640,
      k % 900 > 820,
      mark,
      arm === 'gun' && mark ? mark.world(new V3(...mark.b.mid)) : null,
    );
    if (k % 40 === 0) s.use('attack');
    if (k % 333 === 0) s.use(arm === 'sword' ? 'thrust' : arm === 'mallet' ? 'slam' : 'bash');
    if (k % 517 === 0) s.use('dodge');
    s.step();
    events += s.events.length;
    s.events.length = 0;
  }
  let sum = 0;
  for (const p of s.parts) sum += p.p.x * 1.3 + p.p.y * 0.7 + p.p.z + p.grid.count * 1e-3;
  console.log(
    arm.padEnd(7),
    'fighter',
    r(s.F.pos.x),
    r(s.F.pos.z),
    s.F.mode,
    '| giant',
    r(s.M.hp),
    r(s.M.pos.x),
    r(s.M.pos.z),
    '| robots',
    s.mobs.filter(z => z.alive).length,
    '| parts',
    s.parts.size,
    r(sum),
    '| cut',
    s.log.cut,
    '| events',
    events,
  );
}
