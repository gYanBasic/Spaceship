import { run, shot, close } from '../page.mjs';
await run("__demo.sim.cfg.map = 'arena'"); // these films were made for the open arena; the page starts in the ship
try {
  await run(
    `(() => { const d = __demo, s = () => d.sim; d.stop(); d.view.zoom = 15; d.go = (n, o = {}) => { for (let i = 0; i < n; i++) { const S = d.sim, p = o.tail ? S.M.tail.segs[5] : S.M.body, aim = S.spotOn(p), to = aim.clone().sub(S.F.pos).setY(0); S.steer(o.walk && to.length() > o.walk ? to.normalize() : to.set(0, 0, 0), aim, false, false, p); d.step(1 / 60); d.view.focus.copy(S.F.pos).setY(1); } }; d.setFoe('none'); d.reset(); d.go(160, { walk: 2.9 }); d.sim.use('attack'); })()`,
  );
  for (const [i, n] of [5, 9, 3, 3, 3, 3, 5, 8].entries()) {
    await run(`__demo.go(${n})`);
    await shot('s' + i);
  }
  await run(
    `(() => { const d = __demo, S = d.sim; S.M.daze = 9; d.go(60); S.M.down = 9; for (let i = 0; i < 1; i++) d.go(1); const c = S.M.tail.segs[5].p, o = c.clone().sub(S.M.pos).setY(0).normalize(), y = S.F.root.translation().y; S.F.root.setTranslation({ x: c.x + o.z * 2.6, y, z: c.z - o.x * 2.6 }, true); S.S.rb.setTranslation({ x: c.x + o.z * 2.6, y: 1.6, z: c.z - o.x * 2.6 }, true); d.go(50, { tail: true }); S.use('attack'); })()`,
  );
  for (const [i, n] of [5, 9, 3, 3, 3, 3, 5, 8].entries()) {
    await run(`__demo.go(${n}, { tail: true })`);
    await shot('d' + i);
  }
  console.log('downward', await run('__demo.sim.F.over'));
  await run(
    `(() => { const d = __demo; d.view.zoom = 24; d.setFoe('guard'); d.reset(); const S = d.sim, y = S.F.root.translation().y; S.F.root.setTranslation({ x: 5.5, y, z: 0.5 }, true); S.S.rb.setTranslation({ x: 5.5, y: 1.5, z: 0.5 }, true); S.M.yaw = 0; d.go(6); S.use('slam'); })()`,
  );
  for (const [i, n] of [20, 20, 15, 12].entries()) {
    await run(`__demo.go(${n})`);
    await shot('g' + i);
  }
  console.log(
    await run(
      'JSON.stringify([__demo.sim.log.shove, __demo.sim.log.contest, __demo.sim.M.act && __demo.sim.M.act.kind])',
    ),
  );
} finally {
  close();
}
