// the sword thrust from a few distances: does it reach, hit, run through, and come back cleanly? And Q does nothing with the gun.
import { Sim, ready } from '../../src/sim.js';
import { V3 } from '../../src/math.js';
await ready();
for (const [foe, start] of [
  ['none', 4.5],
  ['none', 3],
  ['none', 6],
  ['any', 4.5],
]) {
  const N = 12,
    n = { hit: 0, fell: 0 },
    how = {};
  let moved = 0,
    harm = 0,
    dur = 0;
  for (let i = 0; i < N; i++) {
    const s = new Sim({ foe, life: 99999 });
    for (let k = 0; k < 400 && s.F.pos.distanceTo(s.M.pos.clone().setY(0)) > start; k++) {
      s.steer(s.M.pos.clone().sub(s.F.pos).setY(0).normalize(), s.M.pos.clone().setY(0));
      s.step();
    }
    for (let k = 0; k < i * 4; k++) {
      s.steer(new V3(), s.M.pos.clone().setY(0));
      s.step();
    }
    const a = s.F.pos.clone();
    s.log.harm = 0;
    s.use('thrust');
    let t = 0;
    for (let k = 0; k < 150; k++) {
      s.steer(new V3(), s.M.pos.clone().setY(0), false, false, s.M.body);
      s.step();
      for (const e of s.events) {
        if (e.type === 'meet') n.hit++;
        if (e.type === 'fall') n.fell++;
      }
      s.events.length = 0;
      if (['draw', 'thrust'].includes(s.F.mode)) t = k;
    }
    moved += s.F.pos.distanceTo(a);
    harm += s.log.harm;
    dur += t / 120;
    for (const c of s.log.contest) how[c] = (how[c] || 0) + 1;
    s.world.free();
  }
  console.log(
    `${foe} from ${start} m`.padEnd(16),
    'hit',
    n.hit + '/' + N,
    'fell',
    n.fell,
    '| moved',
    (moved / N).toFixed(1),
    'm in',
    (dur / N).toFixed(2),
    's | harm',
    (harm / N).toFixed(1),
    JSON.stringify(how),
  );
}
{
  const s = new Sim({ arm: 'gun', foe: 'none' });
  s.use('thrust');
  s.use('slam');
  s.use('block');
  s.step();
  console.log('gun takes Q:', !!s.F.queued, '| gun blocks:', (s.steer(new V3(), new V3(), true), s.F.block));
}
{
  const s = new Sim({ arm: 'sword', foe: 'none' });
  s.use('slam');
  console.log('sword takes leap slam:', !!s.F.queued);
}
