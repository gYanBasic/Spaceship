// a minute against six small robots (the giant passive or fighting): how fast each weapon clears them, how they end, and what they do to the fighter
import { Sim, ready } from '../../src/sim.js';
import { V3 } from '../../src/math.js';
await ready();
const bad = s => [...s.parts].some(p => p.rb && !(Math.abs(p.rb.translation().y) < 40)) || !Number.isFinite(s.F.pos.x);
for (const foe of ['none', 'any'])
  for (const arm of ['sword', 'mallet', 'gun'])
    for (const skill of arm === 'gun' ? ['attack', 'bash'] : ['attack', arm === 'sword' ? 'thrust' : 'slam', 'bash']) {
      const N = 3,
        secs = 45,
        o = {};
      let worst = 0,
        ms = 0,
        steps = 0,
        kills = 0,
        ends = {},
        falls = 0,
        dragged = 0,
        swipes = 0,
        blocked = 0,
        down = 0,
        broken = 0;
      for (let i = 0; i < N; i++) {
        const s = new Sim({ foe, arm, mobs: 6, life: 99999 });
        for (let k = 0; k < 120 * secs; k++) {
          const F = s.F,
            near = s.mobs.filter(z => z.alive).sort((a, b) => a.pos.distanceTo(F.pos) - b.pos.distanceTo(F.pos))[0];
          if (near) {
            const to = near.pos.clone().sub(F.pos).setY(0),
              d = to.length(),
              want = arm === 'gun' ? 5 : skill === 'slam' ? 3.5 : skill === 'thrust' ? 2.8 : 1.7;
            s.steer(
              Math.abs(d - want) < 0.4 ? new V3() : to.normalize().multiplyScalar(Math.sign(d - want)),
              near.pos.clone().setY(arm === 'gun' ? 1.2 : 0),
              false,
              skill === 'bash' && F.mode !== 'guard' && F.load < 0.6,
              near.parts.torso || null,
              arm === 'gun' && near.parts.torso ? near.parts.torso.world(new V3(...near.parts.torso.b.mid)) : null,
            );
            if (Math.abs(d - want) < 1 && !F.queued && k % 30 === 0)
              s.use(skill === 'bash' && arm === 'gun' ? 'bash' : skill);
          } else s.steer(new V3(), new V3());
          const a = performance.now();
          s.step();
          const t = performance.now() - a;
          ms += t;
          steps++;
          worst = Math.max(worst, t);
          for (const e of s.events) {
            if (e.type === 'fall') falls++;
            if (e.type === 'dragged') dragged++;
            if (e.type === 'zhit') swipes++;
            if (e.type === 'block' && e.what === 'robot') blocked++;
            if (e.type === 'zfall') down++;
          }
          s.events.length = 0;
        }
        kills += s.log.robots || 0;
        for (const [k, v] of Object.entries(s.log.robotEnds || {})) ends[k] = (ends[k] || 0) + v;
        broken += bad(s);
        s.world.free();
      }
      console.log(
        `${foe.padEnd(4)} ${arm} ${skill}`.padEnd(20),
        'robots ended per min',
        ((kills / N / secs) * 60).toFixed(1).padStart(5),
        JSON.stringify(ends).padEnd(34),
        '| knocked over',
        (down / N).toFixed(0).padStart(3),
        '| robot hits',
        (swipes / N).toFixed(0).padStart(3),
        'blocked',
        (blocked / N).toFixed(0).padStart(3),
        '| fighter falls',
        (falls / N).toFixed(1),
        'dragged',
        (dragged / N).toFixed(1),
        '|',
        (ms / steps).toFixed(2),
        'ms/step, worst',
        worst.toFixed(0),
        broken ? 'BROKEN ' + broken : '',
      );
    }
