import { Sim, ready } from '../../src/sim.js';
await ready();
const M = 12,
  sev = {};
let falls = 0,
  top = 0,
  cut = 0,
  dead = 0,
  dis = 0;
for (let g = 0; g < M; g++) {
  const s = new Sim({ life: 99999, foe: 'any' });
  for (let k = 0; k < 7200; k++) {
    const to = s.M.pos.clone().sub(s.F.pos).setY(0),
      go = to.length() > 2.6;
    s.steer(go ? to.normalize() : to.set(0, 0, 0), s.M.pos.clone().setY(0));
    if (k % 45 === 0) s.use(['attack', 'attack', 'attack', 'thrust', 'bash'][(Math.random() * 5) | 0]);
    s.step();
    for (const e of s.events) {
      if (e.type === 'sever') sev[e.what] = (sev[e.what] || 0) + 1;
      if (e.type === 'fall') falls++;
      if (e.type === 'disarm') dis++;
    }
    s.events.length = 0;
  }
  cut += s.log.cut;
  top += s.log.toppled;
  dead += !s.M.alive;
}
console.log(
  'per minute of nonstop attacking: cut off',
  (Object.values(sev).reduce((a, b) => a + b, 0) / M).toFixed(2),
  JSON.stringify(sev),
  'cubes',
  (cut / M) | 0,
  'falls',
  falls / M,
  'topples',
  top / M,
  'disarms',
  dis / M,
  'killed',
  dead,
  'of',
  M,
);
