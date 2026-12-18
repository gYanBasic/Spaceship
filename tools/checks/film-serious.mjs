// Films the robots and the giant in both looks: each frame is drawn twice, mature then classic, with the fight held still between.
// Build first, then: node tools/checks/film-serious.mjs (ONLY=robot,pack,giant,play,fight films just those).
// Frames go to tools/out/shots/serious/<name>-mature.png and <name>-classic.png
import { mkdirSync } from 'node:fs';
import { run, shot, close } from '../page.mjs';
mkdirSync('tools/out/shots/serious', { recursive: true });
const only = process.env.ONLY,
  want = k => !only || only.split(',').includes(k),
  pair = async name => {
    await run(`(() => { const d = __demo; d.view.look = 'mature'; d.step(0); })()`);
    await shot(`serious/${name}-mature`);
    await run(`(() => { const d = __demo; d.view.look = 'classic'; d.step(0); })()`);
    await shot(`serious/${name}-classic`);
    await run(`(() => { const d = __demo; d.view.look = 'mature'; d.step(0); })()`);
  };
try {
  await run(`(() => { const d = __demo; d.stop(); d.sim.cfg.map = 'arena'; const V = d.sim.F.pos.constructor;
    // each step: face the target robot (or the giant, or a spot), attack on d.every, keep the camera on d.eye or the fighter
    d.go = n => { for (let i = 0; i < n; i++) { const S = d.sim; if (d.near) { const z = S.mobs.filter(z => z.alive).sort((a, b) => a.pos.distanceTo(S.F.pos) - b.pos.distanceTo(S.F.pos))[0]; d.target = z || null; }
      const z = d.target, p = z && z.alive ? (z.parts.torso || z.parts.pelvis || z.parts.head) : d.giant && S.M.alive ? S.M.body : null, aim = z && z.alive ? z.pos.clone() : d.giant ? S.M.pos.clone() : d.aimAt.clone(), to = aim.clone().sub(S.F.pos).setY(0);
      S.steer(d.walk && to.length() > d.walk ? to.normalize() : new V(), aim, false, false, p, p ? p.world(new V(...p.b.mid)) : null);
      if (d.every && (d.k = (d.k || 0) + 1) % d.every === 0) S.use('attack');
      d.step(1 / 60); d.view.focus.copy(d.follow ? d.follow.pos.clone().setY(d.high) : d.eye || S.F.pos.clone().lerp(aim, d.lean || 0).setY(d.high || 1.15)); } };
    d.put = (x, z) => { const S = d.sim, y = S.F.root.translation().y; S.F.root.setTranslation({ x, y, z }, true); S.S.rb.setTranslation({ x, y: 1.5, z }, true); S.F.gait.place(new V(x, 0, z), S.F.facing); };
    d.robot = (m, x, z, yaw) => { m.mode = 'walk'; m.stall = 99; m.root.setTranslation({ x, y: 0.88, z }, true); m.yaw = yaw; m.gait.place(new V(x, 0, z), yaw); for (const k in m.parts) m.parts[k].save(); };
    d.scene = (arm, zoom, x, z, mobs) => { d.setFoe('none'); d.sim.cfg.mobs = mobs; d.reset(); d.sim.equip(arm); d.view.zoom = zoom; d.eye = null; d.follow = null; d.lean = 0; d.high = 1.15; d.target = null; d.near = false; d.giant = false; d.walk = 0; d.every = 0; d.put(x, z); d.aimAt = new V(x + 3, 0, z + 1); }; })()`);
  if (want('robot')) {
    // one robot facing the camera, close; the fighter stands out of frame behind the camera, so the robot looks this way
    await run(`(() => { const d = __demo, V = d.sim.F.pos.constructor, t = 0.62, rx = 6, rz = 2;
      d.scene('sword', 5.5, rx + Math.sin(t) * 6, rz + Math.cos(t) * 6, 1); d.robot(d.sim.mobs[0], rx, rz, t); d.target = d.follow = d.sim.mobs[0]; d.high = 1.0; d.go(90); })()`);
    await pair('robot-close');
    await run(`(() => { const d = __demo, V = d.sim.F.pos.constructor; d.view.turn = 0.62 + 1.2; d.step(0); })()`);
    await pair('robot-side');
    await run(`(() => { const d = __demo; d.view.turn = 0.62; d.view.zoom = 3; d.high = 1.3; d.go(1); })()`);
    await pair('robot-face');
    await run(`(() => { const d = __demo; d.view.turn = 0.62; })()`);
  }
  if (want('pack')) {
    // six robots closing in from all sides, the fighter in the middle
    await run(`(() => { const d = __demo, V = d.sim.F.pos.constructor; d.scene('sword', 18, 9, 9, 6);
      d.sim.mobs.forEach((z, i) => { const a = (i / 6) * 2 * Math.PI + 0.3, r = 3.2 + (i % 2) * 1.3; d.robot(z, 9 + Math.sin(a) * r, 9 + Math.cos(a) * r, a + Math.PI); z.mode = 'walk'; });
      d.aimAt = new V(6, 0, 6); d.go(100); })()`);
    await pair('pack');
  }
  if (want('giant')) {
    // the giant facing the camera: the fighter stands on the camera's side of it
    await run(
      `(() => { const d = __demo, V = d.sim.F.pos.constructor; d.scene('sword', 24, 5, 8, 0); d.giant = true; d.follow = d.sim.M; d.high = 3.2; d.go(160); })()`,
    );
    await pair('giant-close');
    await run(`(() => { const d = __demo; d.view.zoom = 12; d.high = 4.4; d.go(1); })()`);
    await pair('giant-head');
    await run(`(() => { const d = __demo; d.view.zoom = 24; d.high = 3.2; d.go(1); })()`);
    await run(`(() => { const d = __demo; d.view.turn = 0.62 + 2.6; d.step(0); })()`);
    await pair('giant-back');
    await run(`(() => { const d = __demo; d.view.turn = 0.62; })()`);
  }
  if (want('play')) {
    await run(
      `(() => { const d = __demo; d.scene('sword', 27, 3, 7, 0); d.giant = true; d.lean = 0.45; d.high = 2.1; d.go(160); })()`,
    );
    await pair('giant-play');
  }
  if (want('fight')) {
    // robots cut down by the sword, then a mallet among them: cut, broken and holed pieces lying about. The giant stays far off.
    await run(`(() => { const d = __demo, V = d.sim.F.pos.constructor; d.scene('sword', 14, 10, 10, 5);
      d.sim.mobs.forEach((z, i) => { const a = (i / 5) * 2 * Math.PI, r = 2.4 + (i % 2) * 1.2; d.robot(z, 10 + Math.sin(a) * r, 10 + Math.cos(a) * r, a + Math.PI); });
      d.near = true; d.walk = 1.8; d.every = 40; d.kills = n => { const want = (d.sim.log.robots || 0) + n; for (let i = 0; i < 1500 && (d.sim.log.robots || 0) < want; i += 5) d.go(5); d.every = 0; d.go(30); };
      d.kills(3); })()`);
    await pair('fight-sword');
    await run(`(() => { const d = __demo; d.sim.equip('mallet'); d.every = 45; d.kills(2); })()`);
    await pair('fight-mallet');
    // the giant cut through by the sword's killing blow
    await run(
      `(() => { const d = __demo; d.scene('sword', 20, 0, 3.2, 0); d.giant = true; d.walk = 2.8; d.go(150); d.sim.M.hp = 1; d.sim.use('attack'); d.go(110); })()`,
    );
    await pair('fight-giant-cut');
    // the giant holed by the laser
    await run(
      `(() => { const d = __demo; d.scene('gun', 24, 0, 6, 0); d.giant = true; d.follow = d.sim.M; d.high = 2.8; d.go(150); d.every = 25; d.go(600); d.every = 0; d.go(30); })()`,
    );
    await pair('fight-giant-gun');
  }
  if (want('ship')) {
    // in the ship, where the page starts: the fabrication bay, robots around the fighter
    await run(`(() => { const d = __demo, V = d.sim.F.pos.constructor; d.setFoe('none'); d.sim.cfg.map = 'ship'; d.sim.cfg.mobs = 4; d.reset(); d.view.zoom = 20; d.eye = null; d.follow = null; d.lean = 0; d.high = 1.15; d.target = null; d.near = false; d.giant = false; d.walk = 0; d.every = 0;
      const F = d.sim.F.pos; d.aimAt = F.clone().add(new V(0, 0, -3)); d.sim.mobs.forEach((z, i) => { const a = (i / 4) * 2 * Math.PI + 0.4; d.robot(z, F.x + Math.sin(a) * 3, F.z + Math.cos(a) * 3, a + Math.PI); }); d.go(90); })()`);
    await pair('ship-robots');
    await run(
      `(() => { const d = __demo; d.giant = true; d.follow = d.sim.M; d.high = 3; d.view.zoom = 26; d.go(200); })()`,
    );
    await pair('ship-giant');
    await run(`(() => { const d = __demo; d.sim.cfg.map = 'arena'; })()`);
  }
  if (want('toggle')) {
    // L in the page switches every body: count the parts drawn from a finer or repainted body, before and after
    const said =
      await run(`(() => { const d = __demo; d.scene('sword', 16, 9, 9, 3); d.go(10); const n = () => { const c = { F: 0, Z: 0, M: 0 }; for (const [p, m] of d.view.meshes) if (m.src !== p.grid) c[p.owner]++; return d.view.look + ' ' + JSON.stringify(c); };
      const was = n(); dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyL' })); dispatchEvent(new KeyboardEvent('keyup', { code: 'KeyL' })); d.go(2); const now = n();
      dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyL' })); dispatchEvent(new KeyboardEvent('keyup', { code: 'KeyL' })); d.go(2); return was + ' > ' + now + ' > ' + n(); })()`);
    console.log('L key:', said);
  }
} finally {
  close();
}
