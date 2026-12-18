import { Sim, ready } from '../../src/sim.js';
await ready();
for (const hold of [0, 0.3, 0.6, 0.9, 1.3]) {
  const n = { topple: 0, stagger: 0, fall: 0 };
  let move = 0;
  for (let i = 0; i < 20; i++) {
    const s = new Sim({ foe: 'none' });
    for (let k = 0; k < i * 7; k++) s.step();
    let used = -1;
    for (let k = 0; k < 600; k++) {
      const d = s.M.pos.clone().sub(s.F.pos).setY(0),
        far = d.length() > 4.6 && used < 0;
      if (!far && used < 0) {
        used = k;
        s.use('bash');
        s.log.pushed = 0;
      }
      s.steer(
        far ? d.normalize() : d.set(0, 0, 0),
        s.M.pos.clone().setY(0),
        false,
        used >= 0 && (k - used) / 120 < hold,
      );
      s.step();
      for (const e of s.events) if (e.type in n) n[e.type]++;
      s.events.length = 0;
    }
    move += s.M.pos.clone().setY(0).length();
  }
  console.log('held', hold, 's', JSON.stringify(n), 'shoved', (move / 20).toFixed(1), 'm');
}
// how far do limp joints ever bend past their range?
import { SKELETON } from '../../src/ragdoll.js';
import { clamp } from '../../src/math.js';
let worst = {},
  n = 0,
  sum = 0,
  spin = 0;
for (let i = 0; i < 40; i++) {
  const s = new Sim({ foe: 'any', footing: 0.2 });
  for (let k = 0; k < 2400; k++) {
    const d = s.M.pos.clone().sub(s.F.pos).setY(0);
    s.steer(d.length() > 2.5 ? d.normalize() : d.set(0, 0, 0), s.M.pos);
    if (k % 100 === 0) s.use(i % 2 ? 'thrust' : 'attack');
    s.step();
    if (!s.F.up && s.F.t > 0.25 && s.F.parts.torso.rb)
      for (const j of SKELETON) {
        const q = s.F.parts[j.a].q.clone().multiply(j.rest).invert().multiply(s.F.parts[j.b].q);
        if (q.w < 0) q.set(-q.x, -q.y, -q.z, -q.w);
        const g = 2 * Math.acos(clamp(q.w, -1, 1)),
          l = Math.hypot(q.x, q.y, q.z) || 1,
          r = [q.x, q.y, q.z].map(x => (x / l) * g),
          o = Math.max(...r.map((x, a) => Math.max(0, j.lo[a] - x, x - j.hi[a]))) * 57.3,
          key = j.b.replace(/[LR]$/, '');
        worst[key] = Math.max(worst[key] || 0, o);
        sum += o;
        n++;
      }
    s.events.length = 0;
  }
}
console.log(
  'samples',
  n,
  'average degrees past the range',
  (sum / n).toFixed(2),
  'worst',
  JSON.stringify(Object.fromEntries(Object.entries(worst).map(([k, v]) => [k, Math.round(v)]))),
);
