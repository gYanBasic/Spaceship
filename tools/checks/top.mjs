import { Sim, ready } from '../../src/sim.js';
await ready();
const w = {},
  where = {},
  beh = { n: 0, side: 0, back: 0 };
let gaps = [],
  secs = 0,
  guards = 0,
  falls = 0,
  acts = {};
for (let g = 0; g < 8; g++) {
  const s = new Sim({ life: 99999, foe: 'any' });
  let last = -1,
    lastS = null,
    lastT = -9;
  for (let k = 0; k < 7200; k++) {
    const to = s.M.pos.clone().sub(s.F.pos).setY(0),
      go = to.length() > 2.6;
    const f = Math.abs(
      Math.atan2(Math.sin(Math.atan2(-to.x, -to.z) - s.M.yaw), Math.cos(Math.atan2(-to.x, -to.z) - s.M.yaw)),
    );
    if (s.M.down <= 0) {
      beh.n++;
      if (f > 2.2) beh.back++;
      else if (f > 1) beh.side++;
    }
    s.steer(go ? to.normalize() : to.set(0, 0, 0), s.M.pos.clone().setY(0));
    if (k % 45 === 0) s.use(['attack', 'attack', 'attack', 'thrust', 'bash'][(Math.random() * 5) | 0]);
    const a0 = s.M.act;
    s.step();
    if (s.M.act && s.M.act !== a0) acts[s.M.act.kind] = (acts[s.M.act.kind] || 0) + 1;
    for (const e of s.events) {
      if (e.type === 'guarded') guards++;
      if (e.type === 'fall') falls++;
      if (e.type === 'shove') {
        where[e.where] = (where[e.where] || 0) + 1;
        lastS = e;
        lastT = k;
      }
      if (e.type === 'topple') {
        const key =
          s.F.mode + ' ' + (k - lastT < 60 ? lastS.where + ' ' + Math.round(lastS.J / 1000) + 'k' : 'no shove');
        w[key] = (w[key] || 0) + 1;
        if (last > 0) gaps.push((k - last) / 120);
        last = k;
      }
    }
    s.events.length = 0;
  }
}
gaps.sort((a, b) => a - b);
const N = 8;
console.log(
  'falls/min',
  falls / N,
  'topples/min',
  (Object.values(w).reduce((a, b) => a + b, 0) / N).toFixed(1),
  'median gap',
  gaps[gaps.length >> 1],
  's',
  JSON.stringify(w),
  'shoves',
  JSON.stringify(where),
  'fighter is beside',
  (((beh.side / beh.n) * 100) | 0) + '%',
  'behind',
  (((beh.back / beh.n) * 100) | 0) + '%',
  'guards',
  guards,
  JSON.stringify(acts),
);
