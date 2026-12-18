// the player never attacks: the monster must never be marked. Then: player attacks: it must be.
import { Sim, ready } from '../../src/sim.js';
await ready();
for (const mode of ['stand close', 'run through', 'block', 'dodge', 'bash only', 'attack', 'slam']) {
  let cut = 0,
    marks = 0,
    brush = 0,
    steps = 0,
    falls = 0,
    chop = 0;
  for (let g = 0; g < 6; g++) {
    const s = new Sim({ life: 99999, foe: 'any', arm: mode === 'slam' ? 'mallet' : 'sword' });
    for (let k = 0; k < 2400; k++) {
      const to = s.M.pos.clone().sub(s.F.pos).setY(0),
        go = mode === 'run through' ? true : to.length() > 1.9;
      if (mode === 'run through' && k % 360 > 180) to.negate();
      s.steer(go ? to.normalize() : to.set(0, 0, 0), s.M.pos.clone().setY(0), mode === 'block');
      if (k % 60 === 0) {
        if (mode === 'dodge') s.use('dodge');
        if (mode === 'bash only') s.use('bash');
        if (mode === 'attack' || mode === 'slam') s.use(mode);
      }
      s.step();
      steps++;
      if (s.F.mode === 'chop') chop++;
      for (const e of s.events) if (e.type === 'fall') falls++;
      s.events.length = 0;
      for (const p of s.parts)
        if (p.owner === 'M' && p.grid.dmg) {
          if (k % 40 === 0) for (const q of p.grid.parted) if (q) marks++;
        }
    }
    cut += s.log.cut;
    brush += s.F.brushed || 0;
  }
  console.log(
    mode.padEnd(12),
    'cubes destroyed',
    cut,
    'cubes marked',
    marks,
    'chops',
    chop,
    'time blade is against the monster',
    ((100 * brush) / steps).toFixed(1) + '%',
    'falls/min',
    (falls / 2).toFixed(1),
  );
}
