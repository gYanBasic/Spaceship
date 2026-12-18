import { run, shot, close } from '../page.mjs';
await run("__demo.sim.cfg.map = 'arena'"); // these films were made for the open arena; the page starts in the ship
try {
  await run(
    `(() => { const d = __demo; d.stop(); d.setFoe('none'); d.reset(); d.t = 0; d.b = h => { const s = d.sim, to = s.M.pos.clone().sub(s.F.pos).setY(0), far = to.length() > 4.8 && !d.used; if (!far && !d.used) { d.used = true; s.use('bash'); } s.steer(far ? to.normalize() : to.set(0, 0, 0), s.M.pos.clone().setY(0), false, h); d.step(1 / 60); }; d.used = false; while (!d.used) d.b(true); })()`,
  );
  const go = async (n, h, name) => {
    await run(`for (let i = 0; i < ${n}; i++) __demo.b(${h})`);
    await shot(name);
  };
  await go(30, true, 'h0');
  await go(48, true, 'h1');
  await go(16, false, 'h2');
  await go(10, false, 'h3');
  await go(18, false, 'h4');
  await go(30, false, 'h5');
  console.log(await run('JSON.stringify([__demo.sim.log.toppled, __demo.sim.log.contest])'));
  await run(
    `(() => { const d = __demo; d.reset(); d.view.zoom = 14; d.r = () => { d.sim.steer(d.sim.F.wish.set(0, 0, 0), d.sim.F.aim.set(0, 0, 0)); d.step(1 / 60); d.view.focus.copy(d.sim.F.pos).setY(0.9); }; for (let i = 0; i < 30; i++) d.r(); d.sim.F.root.setLinvel({ x: -5.5, y: 4.5, z: 3 }, true); d.r(); d.sim.fall(); })()`,
  );
  for (let k = 0; k < 8; k++) {
    await run(`for (let i = 0; i < ${k === 7 ? 50 : 10}; i++) __demo.r()`);
    await shot('r' + k);
  }
} finally {
  close();
}
