import { run, shot, close } from '../page.mjs';
await run("__demo.sim.cfg.map = 'arena'"); // these films were made for the open arena; the page starts in the ship
const go = n => run(`__demo.go(${n})`),
  seq = async (name, ns) => {
    for (const [i, n] of ns.entries()) {
      await go(n);
      await shot(name + i);
    }
  };
try {
  await run(`(() => { const d = __demo; d.stop(); d.go = (n, hold) => { if (hold !== undefined) d.hold = hold; for (let i = 0; i < n; i++) { const S = d.sim, m = S.M.alive ? S.M.pos : d.was, to = m.clone().sub(S.F.pos).setY(0), far = d.walk && to.length() > d.walk; d.was = m.clone(); S.steer(far ? to.normalize() : to.set(0, 0, 0), m.clone().setY(0), !!d.block, !!d.hold, S.M.body, m.clone().setY(d.high || 3.4)); d.step(1 / 60); if (d.zoomin) d.view.focus.copy(S.F.pos).setY(1); } };
    d.set = (arm, walk, zoom, foe) => { d.setFoe(foe || 'none'); d.reset(); d.hold = d.block = false; d.walk = walk; d.view.zoom = zoom; d.sim.equip(arm); d.go(150); }; })()`);
  await run(`__demo.zoomin = true; __demo.set('mallet', 0, 13)`);
  await shot('a0');
  await run(`__demo.block = true; __demo.go(40)`);
  await shot('a1');
  await run(`__demo.set('gun', 0, 13)`);
  await shot('a2');
  await run(`__demo.sim.use('attack'); __demo.go(14)`);
  await shot('a3');
  await run(`__demo.zoomin = false; __demo.set('mallet', 3, 22); __demo.sim.use('bash'); __demo.go(75, true)`);
  await shot('m0');
  await run('__demo.hold = false');
  await seq('n', [8, 5, 4, 10]);
  await run(`__demo.set('gun', 7, 24); __demo.sim.use('attack'); __demo.go(9)`);
  await shot('b0');
  await run(`__demo.go(30); __demo.sim.use('bash'); __demo.go(80, true)`);
  await shot('b1');
  await run('__demo.hold = false');
  await go(20);
  await shot('b2');
  await go(35);
  await shot('b3');
  await run(`__demo.set('sword', 2.8, 24); __demo.sim.M.hp = 1; __demo.sim.use('attack')`);
  await seq('c', [26, 4, 10, 25, 40, 60]);
  await run(
    `__demo.set('sword', 2.8, 24); __demo.sim.cfg.stroke = 'down'; __demo.sim.M.hp = 1; __demo.sim.use('attack')`,
  );
  await seq('e', [26, 4, 10, 25, 40, 60]);
  await run(`__demo.sim.cfg.stroke = 'auto'`);
  await run(`__demo.set('mallet', 2.9, 24); __demo.sim.M.hp = 1; __demo.sim.use('attack')`);
  await seq('f', [34, 5, 10, 20, 40, 60]);
  await run(`__demo.high = 4.5; __demo.set('gun', 7, 24); __demo.sim.M.hp = 1; __demo.sim.use('attack')`);
  await seq('g', [14, 6, 14, 25, 40, 60]);
  await run(
    `__demo.high = 4.3; __demo.set('gun', 6, 24); __demo.sim.M.hp = 6; __demo.sim.use('bash'); __demo.go(80, true)`,
  );
  await run('__demo.hold = false');
  await seq('h', [16, 20, 14, 20, 40, 60]);
} finally {
  close();
}
