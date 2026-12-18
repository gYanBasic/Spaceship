// The deep room (map 'deep'): can the fighter walk the spiral ramp down, does it know how high the ground under it is,
// and what happens when it steps off into the pit. Run: node tools/check.mjs deep
import { Sim, ready } from '../../src/sim.js';
import { V3 } from '../../src/math.js';
import { DEEP, deepSolids } from '../../src/deep.js';
await ready();
const f = (v, n = 1) => v.toFixed(n);
let bad = 0;
const fail = msg => {
  bad++;
  console.log('  FAIL', msg);
};
const s = new Sim({ map: 'deep', foe: 'none', mobs: 0 }),
  F = s.F,
  y = () => F.root.translation().y - 1.05;
console.log(`start at ${f(F.pos.x)}, ${f(F.pos.z)}, standing at y ${f(y(), 2)}, ground ${f(F.gy, 2)}`);
for (let k = 0; k < 60; k++) s.step();
console.log(`after 0.5 s: y ${f(y(), 2)}, ground ${f(F.gy, 2)}, standing ${F.up}`);

// walk the ramp: keep going round the hall's middle line, the way it descends (angle increasing)
const mid = (DEEP.pit + DEEP.outer) / 2;
let lowest = 0,
  falls = 0,
  t = 0,
  lastLog = 0;
const lap = [];
for (let k = 0; k < 120 * 70; k++) {
  const a = Math.atan2(F.pos.z, F.pos.x),
    r = Math.hypot(F.pos.x, F.pos.z),
    tan = new V3(-Math.sin(a), 0, Math.cos(a)),
    inward = new V3(-Math.cos(a), 0, -Math.sin(a)).multiplyScalar((r - mid) * 0.4),
    wish = tan.clone().add(inward).normalize();
  s.steer(wish, F.pos.clone().addScaledVector(wish, 4));
  s.step();
  t += 1 / 120;
  if (!F.up) falls++;
  lowest = Math.min(lowest, y());
  if (t - lastLog >= 10) {
    lastLog = t;
    lap.push(`${f(t, 0)} s: y ${f(y(), 1)} (ground ${f(F.gy, 1)}), r ${f(r, 1)}`);
  }
  s.events.length = 0;
}
console.log('walking the spiral:\n  ' + lap.join('\n  '));
console.log(`  lowest ${f(lowest, 1)} m; steps spent fallen ${falls}`);
if (lowest > -DEEP.depth + 3) fail('the fighter did not get far down the spiral');

// off the edge: from the top, walk straight into the pit
const s2 = new Sim({ map: 'deep', foe: 'none', mobs: 0 }),
  G = s2.F;
for (let k = 0; k < 60; k++) s2.step();
let landed = null,
  fell = false,
  low = 0;
for (let k = 0; k < 120 * 8; k++) {
  const inward = G.pos.clone().setY(0).negate().normalize();
  s2.steer(G.pos.length() > 1 ? inward : new V3(), G.pos.clone().add(inward));
  s2.step();
  low = Math.min(low, s2.F.root.translation().y - 1.05);
  for (const e of s2.events) {
    if (e.type === 'land' && landed === null) landed = e;
    if (e.type === 'fall') fell = true;
  }
  s2.events.length = 0;
}
console.log(
  `\nwalked off into the pit: lowest ${f(low, 1)} m, now at y ${f(s2.F.root.translation().y - 1.05, 1)} on ground ${f(s2.F.gy, 1)}; knocked down by the fall ${fell}; standing ${s2.F.up}`,
);
if (s2.F.up && Math.abs(s2.F.root.translation().y - 1.05 - s2.F.gy) > 0.3) fail('standing but not on the ground');

// down the stepping stones: walk round the top floor to the stones' side, then hop from stone to stone
const s3 = new Sim({ map: 'deep', foe: 'none', mobs: 0 }),
  H = s3.F,
  stones = deepSolids()
    .filter(o => o.kind === 'stone')
    .map(o => ({ x: o.c[0], z: o.c[2], top: o.c[1] + o.h[1] }));
for (let k = 0; k < 60; k++) s3.step();
const ring = (DEEP.pit + DEEP.outer) / 2 - 2;
for (let k = 0; k < 120 * 30 && Math.atan2(H.pos.z, H.pos.x) + (H.pos.z < 0 ? 2 * Math.PI : 0) > 3.75; k++) {
  const a = Math.atan2(H.pos.z, H.pos.x),
    r = Math.hypot(H.pos.x, H.pos.z),
    wish = new V3(Math.sin(a), 0, -Math.cos(a))
      .add(new V3(-Math.cos(a), 0, -Math.sin(a)).multiplyScalar((r - ring) * 0.4))
      .normalize();
  s3.steer(wish, H.pos.clone().addScaledVector(wish, 4));
  s3.step();
  s3.events.length = 0;
}
let reached = 0,
  jumps = 0,
  downs = 0;
for (const st of stones) {
  let on = false;
  for (let k = 0; k < 120 * 6 && !on; k++) {
    const to = new V3(st.x - H.pos.x, 0, st.z - H.pos.z),
      d = to.length(),
      wish = d > 0.6 ? to.normalize() : new V3(); // let go of the keys once over the stone
    s3.steer(wish, H.pos.clone().add(to.setY(0)));
    const lv = H.root.linvel(),
      hs = d > 0.01 ? (lv.x * (st.x - H.pos.x) + lv.z * (st.z - H.pos.z)) / d : 0; // speed toward the stone
    if (H.up && H.lift < 0.05 && d > 1.2 && d < hs * 0.7 + 0.2 && H.gy > st.top + 0.5) s3.use('jump'); // jump when the flight (~0.75 s down a stone) carries you there
    s3.step();
    for (const e of s3.events) {
      if (e.type === 'jump') jumps++;
      if (e.type === 'fall') downs++;
    }
    s3.events.length = 0;
    on = H.up && H.lift < 0.1 && Math.abs(H.gy - st.top) < 0.15 && Math.hypot(st.x - H.pos.x, st.z - H.pos.z) < 0.9;
  }
  if (!on) break;
  reached++;
  for (let k = 0; k < 30; k++) s3.step(); // settle
}
const end = H.root.translation().y - 1.05;
console.log(
  `\nstepping stones: reached ${reached} of ${stones.length} (${jumps} jumps, knocked down ${downs} times); now at y ${f(end, 1)} on ground ${f(H.gy, 1)}`,
);
if (reached < stones.length) fail(`stopped at stone ${reached + 1}`);
console.log(bad ? `\n${bad} FAILED` : '\nall deep room checks passed');
