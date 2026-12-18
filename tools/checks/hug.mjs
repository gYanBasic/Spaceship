// stand pressed against the monster and hold left click: does each attack stay one clean sweep?
import { Sim, ready } from '../../src/sim.js';
import { V3, yawOf, wrap } from '../../src/math.js';
await ready();
for (const [name, push] of [
  ['standing close', 0],
  ['walking into it', 1],
]) {
  let swings = 0,
    arcs = [],
    flips = 0,
    secs = 0,
    starts = [],
    dis = 0,
    move = 0,
    n = 0,
    gaps = [];
  for (let i = 0; i < 12; i++) {
    const s = new Sim({ foe: 'none' });
    for (let k = 0; k < 600 && s.F.pos.distanceTo(s.M.pos.clone().setY(0)) > 1.35; k++)
      (s.steer(s.M.pos.clone().sub(s.F.pos).setY(0).normalize(), s.M.pos.clone().setY(0)), s.step());
    for (let k = 0; k < i * 5; k++) s.step();
    const d0 = s.roomAhead();
    let first = 0;
    let mode = '',
      prev = null,
      lw = 0,
      arc = 0,
      last = 0;
    s.events.length = 0;
    for (let k = 0; k < 600; k++) {
      const to = s.M.pos.clone().sub(s.F.pos).setY(0);
      s.steer(push ? to.clone().normalize() : new V3(), s.M.pos.clone().setY(0));
      if (!s.F.queued && ['guard', 'recover'].includes(s.F.mode)) s.use('attack');
      s.step();
      const y = yawOf(new V3(0, 0, 1).applyQuaternion(s.S.q)),
        w = prev === null ? 0 : wrap(y - prev) * 120;
      prev = y;
      if (Math.sign(w) !== Math.sign(lw) && Math.abs(w - lw) > 1.5) flips++;
      lw = w;
      if (s.F.mode === 'swing') arc += w / 120;
      if (mode === 'swing' && s.F.mode !== 'swing') {
        arcs.push(Math.abs(arc) * 57.3);
        if (!first) {
          first = 1;
          gaps.push([d0, s.roomAhead()]);
        }
        swings++;
        arc = 0;
      }
      mode = s.F.mode;
      for (const e of s.events) if (e.type === 'disarm') dis++;
      s.events.length = 0;
    }
    secs += 5;
  }
  arcs.sort((a, b) => a - b);
  console.log(
    name.padEnd(16),
    'swings per second',
    (swings / secs).toFixed(2),
    '| sweep: typical',
    arcs[arcs.length >> 1]?.toFixed(0),
    'deg, worst tenth',
    arcs[(arcs.length / 10) | 0]?.toFixed(0),
    '| blade reversals per swing',
    (flips / swings).toFixed(1),
    '| disarms',
    dis,
    '| room before and after the first swing',
    gaps
      .map(g => g.map(x => x.toFixed(1)).join('>'))
      .slice(0, 4)
      .join(' '),
  );
}
{
  const s = new Sim({ foe: 'none' });
  s.F.wish.set(1, 0, 0);
  const a = s.F.pos.clone();
  s.steer(new V3(1, 0, 0), new V3());
  s.use('dodge');
  let t = 0,
    top = 0;
  do {
    s.steer(new V3(t ? 0 : 1, 0, 0), new V3());
    s.step();
    t++;
    top = Math.max(top, Math.hypot(s.F.root.linvel().x, s.F.root.linvel().z));
  } while (s.F.mode === 'dodge');
  console.log('dodge', s.F.pos.distanceTo(a).toFixed(1), 'm in', (t / 120).toFixed(2), 's, top speed', top.toFixed(1));
}
