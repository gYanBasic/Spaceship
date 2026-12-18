// the shape of one swing, as the real blade moves: speed every 2 frames
import { Sim, ready } from '../../src/sim.js';
import { V3, yawOf, wrap } from '../../src/math.js';
await ready();
for (const [name, far] of [
  ['in the air', 1],
  ['into the monster', 0],
]) {
  const s = new Sim({ foe: 'none' });
  for (let k = 0; k < 400; k++) {
    const d = s.M.pos.clone().sub(s.F.pos).setY(0);
    s.steer(far || d.length() < 2.7 ? new V3() : d.normalize(), s.M.pos.clone().setY(0));
    s.step();
  }
  s.use('attack');
  let prev = null,
    row = [],
    modes = [];
  for (let k = 0; k < 110; k++) {
    s.steer(new V3(), s.M.pos.clone().setY(0));
    s.step();
    const y = yawOf(new V3(0, 0, 1).applyQuaternion(s.S.q));
    if (k % 4 === 3) {
      row.push(prev === null ? 0 : Math.round(wrap(y - prev) * 30));
      modes.push(s.F.mode[0]);
    }
    if (k % 4 === 3) prev = y;
    if (k === 0) prev = y;
  }
  console.log(name.padEnd(17), 'one column = 1/30 s, rad/s');
  console.log(row.map(x => String(x).padStart(4)).join(''));
  console.log(modes.map(x => x.padStart(4)).join(''));
}
