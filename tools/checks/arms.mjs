// each weapon: how long to kill, what it does on the way, and what the killing blow leaves behind
import { Sim, ready } from '../../src/sim.js';
import { V3 } from '../../src/math.js';
await ready();
const bad = s => {
  for (const p of s.parts)
    if (p.rb) {
      const t = p.rb.worldCom();
      if (!Number.isFinite(t.x + t.y + t.z) || Math.abs(t.y) > 30) {
        console.log(
          'stray',
          p.role,
          p.limb && p.limb.name,
          p.grid.count,
          p.attached,
          !!p.joint,
          s.log.finish,
          t.x,
          t.y,
          t.z,
        );
        return true;
      }
    }
  return !Number.isFinite(s.F.pos.x);
};
for (const arm of ['sword', 'mallet', 'gun'])
  for (const skill of {
    sword: ['attack', 'bash', 'thrust'],
    mallet: ['attack', 'bash', 'slam'],
    gun: ['attack', 'bash'],
  }[arm]) {
    const N = 8,
      o = { killed: 0, topple: 0, stagger: 0, fall: 0, bad: 0 },
      kinds = {};
    let secs = 0,
      pieces = 0,
      big = 0,
      worst = 0,
      gone = 0;
    for (let i = 0; i < N; i++) {
      const s = new Sim({ foe: 'any', arm });
      let t = 0,
        dead = -1,
        load = 0;
      const start = [...s.parts].filter(p => p.owner === 'M').reduce((a, p) => a + p.grid.count, 0);
      for (let k = 0; k < 120 * 150 && (dead < 0 || k < dead + 360); k++) {
        const m = s.M.pos,
          to = m.clone().sub(s.F.pos).setY(0),
          want = skill === 'slam' ? 5 : arm === 'gun' ? 7 : 2.7,
          far = to.length() - want;
        s.steer(
          dead >= 0
            ? new V3()
            : s.F.pos.length() > 17
              ? s.F.pos.clone().negate().normalize()
              : Math.abs(far) < 0.3
                ? new V3()
                : to.normalize().multiplyScalar(Math.sign(far)),
          m.clone().setY(0),
          false,
          skill === 'bash' && s.F.mode !== 'guard' && s.F.load < 0.95,
          s.M.body,
          m.clone().setY(m.y + 0.6),
        );
        if (
          dead < 0 &&
          !s.F.queued &&
          (!['slam', 'thrust'].includes(skill) || k % 150 === 0) &&
          ((arm === 'gun' && skill === 'attack') || Math.abs(far) < 0.8 || skill === 'slam')
        )
          s.use(skill);
        const a = performance.now();
        s.step();
        worst = Math.max(worst, performance.now() - a);
        t++;
        for (const e of s.events) {
          if (e.type in o) o[e.type]++;
        }
        s.events.length = 0;
        if (!s.M.alive && dead < 0) {
          dead = k;
          o.killed++;
          secs += t / 120;
          kinds[s.log.finish || 'other'] = (kinds[s.log.finish || 'other'] || 0) + 1;
        }
      }
      if (bad(s)) o.bad++;
      if (dead >= 0) {
        const d = [...s.parts].filter(p => p.owner !== 'F');
        pieces += d.length;
        big += d.filter(p => p.grid.count > 300).length;
        gone += 1 - d.reduce((a, p) => a + p.grid.count, 0) / start;
      }
      s.world.free();
    }
    console.log(
      (arm + ' ' + skill).padEnd(15),
      'kills',
      o.killed + '/' + N,
      'in',
      (secs / Math.max(1, o.killed)).toFixed(0).padStart(3),
      's | ends by',
      JSON.stringify(kinds),
      '| pieces after',
      (pieces / Math.max(1, o.killed)).toFixed(0),
      '(big',
      (big / Math.max(1, o.killed)).toFixed(0) + ')',
      'burned away',
      ((100 * gone) / Math.max(1, o.killed)).toFixed(0) + '%',
      '| staggers',
      (o.stagger / N).toFixed(1),
      'topples',
      (o.topple / N).toFixed(1),
      'falls',
      (o.fall / N).toFixed(1),
      o.bad ? 'BROKEN ' + o.bad : '',
      '| worst step',
      worst.toFixed(0),
      'ms',
    );
  }
