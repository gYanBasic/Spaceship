// do the arms move like arms? the fastest any piece turns or any elbow and hand travels, in one stroke of each kind
import { Sim, ready } from '../../src/sim.js';
import { V3, wrap } from '../../src/math.js';
await ready();
const ARMP = ['uarmL', 'uarmR', 'farmL', 'farmR', 'torso'];
for (const arm of ['sword', 'mallet'])
  for (const [name, stroke, skill, hold] of [
    ['sideways', 'across', 'attack', 0],
    ['downward', 'down', 'attack', 0],
    ['loaded down', 'down', 'bash', 1],
    ['leap', 'auto', 'slam', 0],
    ['thrust', 'auto', 'thrust', 0],
  ]) {
    if ((arm === 'sword') === (name === 'loaded down' || name === 'leap') || (arm === 'mallet' && name === 'thrust'))
      continue;
    const top = {},
      when = {};
    let spin = 0,
      swing = 0,
      off = 0;
    for (let i = 0; i < 6; i++) {
      const s = new Sim({ foe: 'none', arm, stroke });
      const F = s.F;
      for (let k = 0; k < 60 + i * 13; k++) {
        s.steer(new V3(), new V3(0, 0, 0));
        s.step();
      }
      s.use(skill);
      let phi = F.phi,
        turned = 0,
        last = null;
      for (let k = 0; k < 200; k++) {
        s.steer(new V3(), new V3(0, 0, 0), false, !!hold && k < 130);
        s.step();
        s.events.length = 0;
        if (!F.up || F.rise < 1) break;
        turned += Math.abs(wrap(F.phi - phi));
        phi = F.phi;
        for (const n of ARMP) {
          const p = F.parts[n],
            a = 2 * Math.acos(Math.min(1, Math.abs(p.q.dot(p.pq)))) * 57.3;
          if (a > (top[n] || 0)) {
            top[n] = a;
            when[n] = F.mode + ' ' + F.t.toFixed(2);
          }
        }
        const e = F.parts.farmL.p.clone().sub(F.pos),
          r = F.parts.farmR.p.clone().sub(F.pos);
        if (last) swing = Math.max(swing, e.distanceTo(last[0]), r.distanceTo(last[1]));
        last = [e, r];
      }
      spin = Math.max(spin, turned);
      s.world.free();
    }
    console.log(
      (arm + ' ' + name).padEnd(20),
      'aim turned',
      (spin * 57.3).toFixed(0).padStart(5),
      'deg | fastest elbow',
      (swing * 120).toFixed(0).padStart(3),
      'm/s | degrees in one step:',
      ARMP.map(n => `${n} ${(top[n] || 0).toFixed(0)} (${when[n]})`).join(', '),
    );
  }
