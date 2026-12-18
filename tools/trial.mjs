// Every skill against every answer, from varied starts, with no graphics. Prints how often each thing happened.
// node tools/out/trial.mjs [skill] [foe] [json settings]
import { Sim, ready } from '../src/sim.js';
await ready();
const [, , skill, foe, json] = process.argv,
  N = 20,
  SK = skill && skill !== '-' ? [skill] : ['attack', 'slam', 'bash'],
  FO = foe && foe !== '-' ? [foe] : ['none', 'tail', 'claw', 'wing', 'leg', 'swat'],
  near = { attack: 2.3, slam: 6, bash: 3.6, idle: 4 };
const tally = a =>
  Object.entries(a.reduce((o, x) => ((o[x] = (o[x] || 0) + 1), o), {}))
    .sort((x, y) => y[1] - x[1])
    .slice(0, 5)
    .map(([k, n]) => k + ' ' + n)
    .join(', ');
let worst = 0,
  ms = 0,
  steps = 0;
for (const sk of SK)
  for (const f of FO) {
    if (sk !== 'slam' && (f === 'leg' || f === 'swat')) continue;
    const all = { plan: [], met: [], severed: [], shield: [], contest: [] },
      n = { fell: 0, stagger: 0, toppled: 0, sprung: 0, disarmed: 0, down: 0 };
    let cut = 0,
      push = 0,
      tilt = 0,
      bad = 0;
    for (let i = 0; i < N; i++) {
      const s = new Sim({ foe: f, ...(json ? JSON.parse(json) : {}) });
      for (let k = 0; k < i * 5; k++) s.step();
      s.events.length = 0;
      let used = 0;
      for (let k = 0; k < 480; k++) {
        // walk in, aim at the body, use the skill once (the sword keeps swinging)
        const d = s.M.pos.clone().sub(s.F.pos).setY(0),
          go = d.length() > near[sk];
        s.steer(go && !used ? d.clone().normalize() : d.clone().set(0, 0, 0), s.M.pos.clone().setY(0));
        if (!go && sk !== 'idle' && (sk === 'attack' ? k % 40 === 0 : !used)) {
          s.use(sk);
          used++;
        }
        const a = performance.now();
        s.step();
        const t = performance.now() - a;
        ms += t;
        steps++;
        if (steps > 400) worst = Math.max(worst, t);
        s.events.length = 0;
      }
      const l = s.log;
      for (const k in all) all[k].push(...new Set(l[k]));
      for (const k in n) n[k] += !!l[k];
      cut += l.cut;
      push += l.pushed;
      tilt += l.tilt;
      bad += [...s.parts].some(q => !(q.p.length() < 40));
      s.world.free();
      s.world = null;
    }
    console.log(
      `\n${sk} vs ${f}`.padEnd(18),
      Object.entries(n)
        .filter(x => x[1])
        .map(([k, v]) => k + ' ' + v)
        .join('  '),
      `| cut ${Math.round(cut / N)}, moved ${(push / N).toFixed(2)}m, tilt ${((tilt / N) * 57.3).toFixed(0)} deg${bad ? ', BROKEN ' + bad : ''}`,
    );
    for (const k in all) if (all[k].length) console.log('   ', k.padEnd(8), tally(all[k]));
  }
console.log(`\nout of ${N} each. ${(ms / steps).toFixed(2)} ms per step, worst ${worst.toFixed(1)}`);
