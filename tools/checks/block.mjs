// the same blow against: no block, a reflex block, a held block aimed badly, a held block aimed right at it
import { Sim, ready } from '../../src/sim.js';
import { V3, yawDir, yawOf } from '../../src/math.js';
await ready();
for (const arm of ['sword', 'mallet', 'gun'])
  for (const foe of ['claw', 'wing', 'tail'])
    for (const [name, hold, off] of [
      ['reflex', 0, 0],
      ['reflex, 70 deg off', 0, 1.2],
      ['held, 70 deg off', 1, 1.2],
      ['held, at it', 1, 0],
    ]) {
      const N = 24,
        seen = {};
      let falls = 0,
        move = 0,
        shock = 0,
        hits = 0;
      for (let i = 0; i < N; i++) {
        const s = new Sim({ foe, arm });
        for (let k = 0; k < 360 + i * 9 && s.F.pos.distanceTo(s.M.pos.clone().setY(0)) > 3.6; k++) {
          s.steer(s.M.pos.clone().sub(s.F.pos).setY(0).normalize(), s.M.pos.clone().setY(0));
          s.step();
        }
        s.log.shield.length = 0;
        s.log.shock = 0;
        let a = s.F.pos.clone(),
          far = 0,
          hit = false,
          fell = false;
        for (let k = 0; k < 480; k++) {
          const T = s.F.coming,
            yaw = (T ? T.yaw : yawOf(s.M.pos.clone().sub(s.F.pos))) + off;
          s.steer(new V3(), s.F.pos.clone().addScaledVector(yawDir(yaw), 4), !!hold);
          s.step();
          for (const e of s.events) {
            if (e.type === 'fall') fell = true;
            if (['block', 'thud'].includes(e.type)) hit = true;
          }
          s.events.length = 0;
          far = Math.max(far, s.F.pos.distanceTo(a));
          if (fell) break;
        }
        falls += fell;
        move += far;
        shock += s.log.shock;
        hits += hit;
        for (const x of new Set(s.log.shield.map(x => x.split(' ')[0]))) seen[x] = (seen[x] || 0) + 1;
        s.world.free();
      }
      console.log(
        arm.padEnd(7),
        foe.padEnd(5),
        name.padEnd(19),
        'falls',
        String(falls).padStart(2) + '/' + N,
        ' jolt',
        (shock / N).toFixed(1),
        ' pushed',
        (move / N).toFixed(1),
        'm ',
        JSON.stringify(seen),
      );
    }
