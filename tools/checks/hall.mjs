// The great hall (map 'hall', src/hall.js): the fighter starts on the terrace, walks the long bridge to the ring round
// the tower, and drops onto the balcony beside the bridge. Run: node tools/check.mjs hall
import { Sim, ready } from '../../src/sim.js';
import { V3 } from '../../src/math.js';
import { HALL } from '../../src/hall.js';
await ready();
const f = (v, n = 1) => v.toFixed(n);
let bad = 0;
const fail = msg => {
  bad++;
  console.log('  FAIL', msg);
};
const s = new Sim({ map: 'hall', foe: 'none', mobs: 0 }),
  F = s.F,
  y = () => F.root.translation().y - 1.05;
for (let k = 0; k < 60; k++) s.step();
console.log(`start ${f(F.pos.x)}, ${f(F.pos.z)}: y ${f(y(), 2)} on ground ${f(F.gy, 2)}, standing ${F.up}`);
if (!F.up || Math.abs(F.gy) > 0.05) fail('not standing on the terrace');

// walk to the tower along the bridge
const t0 = s.time;
let lowest = 0;
for (let k = 0; k < 120 * 60 && Math.hypot(F.pos.x, F.pos.z) > (HALL.ring[0] + HALL.ring[1]) / 2; k++) {
  const inward = F.pos.clone().setY(0).negate().normalize();
  s.steer(inward, F.pos.clone().addScaledVector(inward, 4));
  s.step();
  lowest = Math.min(lowest, y());
  s.events.length = 0;
}
const r = Math.hypot(F.pos.x, F.pos.z);
console.log(
  `walked the bridge in ${f(s.time - t0)} s: now ${f(r)} m from the middle, ground ${f(F.gy, 2)}, lowest ${f(lowest, 2)}, standing ${F.up}`,
);
if (r > HALL.ring[1] || lowest < -0.3) fail('did not reach the ring along the bridge');

// a step off the bridge onto the balcony
const s2 = new Sim({ map: 'hall', foe: 'none', mobs: 0 }),
  G = s2.F;
for (let k = 0; k < 60; k++) s2.step();
const out = G.pos.clone().setY(0).normalize(),
  side = new V3(-out.z, 0, out.x);
let landed = null;
for (let k = 0; k < 120 * 20; k++) {
  const rr = Math.hypot(G.pos.x, G.pos.z),
    wish = rr > HALL.terrace - 26 ? out.clone().negate() : side.clone();
  s2.steer(wish, G.pos.clone().addScaledVector(wish, 4));
  s2.step();
  if (G.gy < -2 && G.up && G.lift < 0.1) {
    landed = G.gy;
    break;
  }
  s2.events.length = 0;
}
console.log(`stepped off the bridge: ${landed === null ? 'never landed below' : `landed on ground ${f(landed, 2)}`}`);
if (landed === null || landed < -3) fail('did not land on the balcony');
console.log(bad ? `\n${bad} FAILED` : '\nall great hall checks passed');
