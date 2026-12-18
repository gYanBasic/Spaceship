// films the new pieces up close: one robot in front of the fighter, struck by each weapon; then a pack; then the overhead mallet stroke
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
  await run(`(() => { const d = __demo; d.stop(); const V = d.sim.F.pos.constructor;
    d.go = (n) => { for (let i = 0; i < n; i++) { const S = d.sim, z = d.target, p = z && z.alive ? (z.parts.torso || z.parts.pelvis || z.parts.head) : null, aim = p ? z.pos.clone() : d.aimAt || S.F.pos.clone().add(new V(0, 0, -3)), to = aim.clone().sub(S.F.pos).setY(0); S.steer(d.walk && to.length() > d.walk ? to.normalize() : new V(), aim, !!d.block, !!d.hold, p, p ? p.world(new V(...p.b.mid)) : null); d.step(1 / 60); d.view.focus.copy(S.F.pos).lerp(aim, 0.45).setY(1); } };
    d.put = (x, z) => { const S = d.sim, y = S.F.root.translation().y; S.F.root.setTranslation({ x, y, z }, true); S.S.rb.setTranslation({ x, y: 1.5, z }, true); S.F.gait.place(new V(x, 0, z), S.F.facing); };
    d.one = (arm, zoom, dist = 2.2) => { d.setFoe('none'); d.sim.cfg.mobs = 1; d.reset(); d.sim.equip(arm); d.view.zoom = zoom; d.walk = 0; d.hold = d.block = false; d.aimAt = null; d.put(10, 10); const z = d.target = d.sim.mobs[0]; z.mode = 'walk'; z.stall = 99; z.root.setTranslation({ x: 10, y: 0.88, z: 10 - dist }, true); z.yaw = 0; z.gait.place(new V(10, 0, 10 - dist), 0); for (const k in z.parts) z.parts[k].save(); d.go(20); }; })()`);
  await run(`__demo.one('sword', 11, 3.2); __demo.go(40)`);
  await shot('z-near');
  await run(`__demo.target.mode = 'reach'; __demo.target.t = 0`);
  await seq('z-reach', [30, 14]);
  await run(`__demo.one('sword', 11, 2.4); __demo.sim.use('attack')`);
  await seq('z-cut', [14, 4, 3, 5, 12, 40]);
  await run(`__demo.one('sword', 11, 3.6); __demo.sim.use('thrust')`);
  await seq('z-thrust', [16, 5, 5, 12, 40]);
  await run(`__demo.one('mallet', 11, 2.2); __demo.sim.use('attack')`);
  await seq('z-mallet', [24, 6, 5, 12, 40]);
  await run(
    `__demo.one('gun', 12, 5); __demo.sim.use('attack'); __demo.go(30); __demo.sim.use('attack'); __demo.go(30); __demo.sim.use('attack')`,
  );
  await seq('z-gun', [4, 30]);
  await run(
    `__demo.sim.use('attack'); __demo.go(30); __demo.sim.use('attack'); __demo.go(30); __demo.sim.use('attack')`,
  );
  await seq('z-gunkill', [3, 10, 40]);
  await run(
    `__demo.one('sword', 11, 2.4); __demo.sim.cfg.stroke = 'down'; __demo.sim.M.root; __demo.sim.use('attack')`,
  );
  await seq('z-down', [16, 6, 6, 30]);
  await run(`__demo.sim.cfg.stroke = 'auto'; __demo.go(120)`);
  await shot('z-after');
  // the mallet overhead into the giant: the hands
  await run(
    `(() => { const d = __demo; d.setFoe('none'); d.sim.cfg.mobs = 0; d.reset(); d.sim.equip('mallet'); d.view.zoom = 11; d.target = null; d.walk = 0; d.put(0, 4.6); d.aimAt = new d.sim.F.pos.constructor(0, 0, 0); d.go(90); d.sim.cfg.stroke = 'down'; d.sim.use('attack'); })()`,
  );
  await seq('z-over', [5, 5, 5, 5, 5, 5, 5, 8]);
  await run(`__demo.sim.cfg.stroke = 'auto'`);
  await run(
    `(() => { const d = __demo; d.setFoe('none'); d.sim.cfg.mobs = 6; d.reset(); d.view.zoom = 24; d.target = null; d.put(9, 9); for (const z of d.sim.mobs) z.mode = 'walk'; d.aimAt = new d.sim.F.pos.constructor(0, 0, 0); })()`,
  );
  await go(500);
  await shot('z-pack');
} finally {
  close();
}
