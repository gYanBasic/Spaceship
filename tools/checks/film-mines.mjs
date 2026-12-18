// films the sticky mines: held, in flight, stuck and blinking, the blast, and what it throws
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
  await run(`__demo.one('mines', 11, 5); __demo.go(30)`);
  await shot('m-hold');
  await run(`__demo.sim.use('attack')`);
  await seq('m-robot', [12, 8, 10, 40, 30, 2, 2, 3, 6, 20]);
  // the giant from behind: the blast should throw it forward and down
  await run(
    `(() => { const d = __demo; d.setFoe('none'); d.sim.cfg.mobs = 0; d.reset(); d.sim.equip('mines'); d.view.zoom = 34; d.walk = 0; const M = d.sim.M, V = M.pos.constructor, b = M.pos.clone().setY(0).addScaledVector(new V(Math.sin(M.yaw), 0, Math.cos(M.yaw)), -6.5); d.put(b.x, b.z); d.target = null; d.aimAt = M.pos.clone().setY(0); d.go(40); d.sim.steer(new V(), d.aimAt, false, false, M.body, M.body.world(new V(...M.body.b.mid))); d.sim.F.point = M.body.world(new V(...M.body.b.mid)); d.sim.use('attack'); })()`,
  );
  await seq('m-giant', [20, 50, 30, 2, 3, 6, 15, 40]);
  // four robots coming, three mines on the ground in their way, then E
  await run(
    `(() => { const d = __demo; d.setFoe('none'); d.sim.cfg.mobs = 4; d.reset(); d.sim.equip('mines'); d.view.zoom = 18; d.target = null; d.put(9, 9); const V = d.sim.F.pos.constructor; d.sim.mobs.forEach((z, i) => { const x = 6 + i * 1.6, zz = 4.5; z.root.setTranslation({ x, y: 0.88, z: zz }, true); z.pos.set(x, 0, zz); z.gait.place(z.pos, 0); z.mode = 'walk'; z.stall = 99; }); d.aimAt = new V(8.4, 0, 5); d.go(10); })()`,
  );
  for (const x of [6.8, 8.4, 10]) {
    await run(
      `(() => { const d = __demo, V = d.sim.F.pos.constructor; d.aimAt = new V(${x}, 0, 6.2); d.sim.F.point = null; d.sim.use('attack'); d.go(36); })()`,
    );
  }
  await shot('m-set');
  await run(`__demo.sim.use('bash')`);
  await seq('m-chain', [3, 3, 4, 8, 30]);
} finally {
  close();
}
