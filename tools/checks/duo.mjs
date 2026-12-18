// Two fighters in one arena, each with its own weapon and its own target. Does everything still work, and who do the enemies go for?
// Run: node tools/check.mjs duo
import { Sim, ready } from '../../src/sim.js';
import { V3 } from '../../src/math.js';
await ready();

const kits = [
  ['sword', 'gun'],
  ['mallet', 'mines'],
];
for (const [a0, a1] of kits) {
  const s = new Sim({ players: 2, mobs: 6, foe: 'any', life: 3 });
  const arms = [a0, a1];
  s.crew.forEach((c, i) => {
    s.bind(c);
    s.equip(arms[i]);
  });
  const stat = s.crew.map(() => ({ falls: 0, hunted: 0, held: 0 }));
  let giantOn = [0, 0],
    kills = 0,
    bad = 0,
    ms = 0,
    giantDown = null;
  for (let k = 0; k < 120 * 60; k++) {
    s.crew.forEach((c, i) => {
      s.bind(c);
      const F = c.F,
        near = s.mobs.filter(z => z.alive).sort((a, b) => a.pos.distanceTo(F.pos) - b.pos.distanceTo(F.pos))[0],
        onGiant = i === 1 || !near,
        foe = onGiant && s.M.alive ? s.M.pos : near ? near.pos : s.M.pos,
        mark = onGiant ? s.M.body : near.parts.torso || null,
        to = foe.clone().sub(F.pos).setY(0),
        d = to.length(),
        want = arms[i] === 'gun' || arms[i] === 'mines' ? 6 : 1.8;
      s.steer(
        Math.abs(d - want) < 0.5 ? new V3() : to.normalize().multiplyScalar(Math.sign(d - want)),
        foe.clone().setY(arms[i] === 'gun' ? 1.2 : 0),
        false,
        false,
        mark,
        (arms[i] === 'gun' || arms[i] === 'mines') && mark ? mark.world(new V3(...mark.b.mid)) : null,
      );
      if (k % 45 === i * 20) s.use('attack');
      if (arms[i] === 'mines' && k % 200 === 199) s.use('bash');
    });
    const t0 = performance.now();
    s.step();
    ms += performance.now() - t0;
    for (const e of s.events) {
      if (e.type === 'fall' || e.type === 'dragged') stat[e.who].falls++;
      if (e.type === 'zdie') kills++;
      if (e.type === 'down' && giantDown === null) giantDown = s.time;
    }
    s.events.length = 0;
    if (s.M.foe !== undefined) giantOn[s.M.foe]++;
    for (const z of s.mobs) if (z.alive && z.foe !== undefined) stat[z.foe].hunted++;
    s.crew.forEach((c, i) => (stat[i].held += c.F.held));
    if (s.crew.some(c => !Number.isFinite(c.F.pos.x)) || [...s.parts].some(p => !(Math.abs(p.p.y) < 40))) bad++;
  }
  const steps = 120 * 60;
  console.log(
    `${a0} + ${a1}: robots killed ${kills}, giant ${giantDown === null ? 'standing, hp ' + s.M.hp.toFixed(0) : 'killed at ' + giantDown.toFixed(1) + ' s'}, broken states ${bad}, ${(ms / steps).toFixed(2)} ms a step`,
  );
  stat.forEach((t, i) =>
    console.log(
      `  player ${i + 1} (${arms[i]}): falls ${t.falls}, robots after it on average ${(t.hunted / steps).toFixed(1)}, holding on ${(t.held / steps).toFixed(2)}, giant's target ${((giantOn[i] / steps) * 100).toFixed(0)}% of the time`,
    ),
  );
}
