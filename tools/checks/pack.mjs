// six awake robots and a fighter who does not fight back: do they come, swipe, hang on and drag the fighter down? Does a block hold them off?
import { Sim, ready } from '../../src/sim.js';
import { V3, yawDir } from '../../src/math.js';
await ready();
for (const arm of ['sword', 'mallet', 'gun'])
  for (const how of ['stand', 'block', 'circle']) {
    if (how === 'block' && arm === 'gun') continue;
    const N = 3,
      secs = 40,
      n = {};
    let first = 0;
    for (let i = 0; i < N; i++) {
      const s = new Sim({ foe: 'none', arm, mobs: 6, life: 99999 });
      for (const z of s.mobs) {
        z.mode = 'walk';
        z.t = 0;
      }
      s.M.root.setTranslation({ x: 0, y: 3.44, z: -14 }, true);
      for (let k = 0; k < 120 * secs; k++) {
        const F = s.F,
          near = s.mobs.filter(z => z.alive).sort((a, b) => a.pos.distanceTo(F.pos) - b.pos.distanceTo(F.pos))[0],
          at = near ? near.pos.clone() : new V3();
        s.steer(how === 'circle' ? yawDir((k / 120) * 0.9) : new V3(), at, how === 'block');
        s.step();
        for (const e of s.events) {
          const t =
            e.type === 'block'
              ? e.what === 'robot'
                ? 'blocked'
                : null
              : ['zhit', 'fall', 'dragged', 'zfall', 'zswing'].includes(e.type)
                ? e.type
                : null;
          if (t) n[t] = (n[t] || 0) + 1;
          if (e.type === 'zswing' && !first) first = k / 120;
        }
        s.events.length = 0;
      }
      s.world.free();
    }
    console.log(
      `${arm} ${how}`.padEnd(14),
      'first swing at',
      first.toFixed(1),
      's | per minute:',
      Object.entries(n)
        .map(
          ([k, v]) =>
            `${{ zswing: 'swings', zhit: 'landed', blocked: 'blocked', fall: 'fighter falls', dragged: 'dragged down', zfall: 'robots knocked over' }[k]} ${((v / N / secs) * 60).toFixed(1)}`,
        )
        .join(', '),
    );
  }
