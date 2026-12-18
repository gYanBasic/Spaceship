// Films the fighter's look: standing up close and at play zoom, mid-swing with each weapon, next to a robot and the giant.
// Build first, then: LOOK=classic node tools/checks/film-look.mjs (or LOOK=mature). Frames go to tools/out/shots/look-<LOOK>-*.png
import { run, shot, close } from '../page.mjs';
const look = process.env.LOOK || 'mature',
  snap = name => shot(`look-${look}-${name}`),
  go = n => run(`__demo.go(${n})`),
  only = process.env.ONLY, // e.g. ONLY=stand,swing films just those groups
  want = k => !only || only.split(',').includes(k);
try {
  await run(`(() => { const d = __demo; d.stop(); d.view.look = '${look}'; const V = d.sim.F.pos.constructor;
    // each step: face the target robot or the spot given, and keep the camera on the fighter (or the spot in d.eye)
    d.go = n => { for (let i = 0; i < n; i++) { const S = d.sim, z = d.target, p = z && z.alive ? (z.parts.torso || z.parts.pelvis || z.parts.head) : null, aim = p ? z.pos.clone() : d.aimAt.clone(), to = aim.clone().sub(S.F.pos).setY(0); S.steer(new V(), aim, false, false, p, p ? p.world(new V(...p.b.mid)) : null); d.step(1 / 60); d.view.focus.copy(d.eye || S.F.pos.clone().lerp(aim, d.lean || 0).setY(d.high || 1.15)); } };
    d.put = (x, z) => { const S = d.sim, y = S.F.root.translation().y; S.F.root.setTranslation({ x, y, z }, true); S.S.rb.setTranslation({ x, y: 1.5, z }, true); S.F.gait.place(new V(x, 0, z), S.F.facing); };
    // a quiet field: the giant passive at the middle, the fighter at (x, z), and one robot (or none) at dx, dz from it, facing it
    d.scene = (arm, zoom, x, z, robot) => { d.setFoe('none'); d.sim.cfg.mobs = robot ? 1 : 0; d.reset(); d.sim.equip(arm); d.view.zoom = zoom; d.eye = null; d.lean = 0; d.high = 1.15; d.target = null; d.put(x, z); d.aimAt = new V(x + 3, 0, z + 1);
      if (robot) { const [dx, dz] = robot, m = d.target = d.sim.mobs[0]; m.mode = 'walk'; m.stall = 99; m.root.setTranslation({ x: x + dx, y: 0.88, z: z + dz }, true); m.yaw = Math.atan2(-dx, -dz); m.gait.place(new V(x + dx, 0, z + dz), m.yaw); for (const k in m.parts) m.parts[k].save(); }
      d.go(20); }; })()`);
  // standing, facing the camera, close
  if (want('stand') || want('portrait')) {
    // a portrait without the sword's red light on it: the mallet, facing the camera, very close
    await run(
      `(() => { const d = __demo; d.scene('mallet', 7, 4, 6); const V = d.sim.F.pos.constructor; d.aimAt = d.sim.F.pos.clone().add(new V(Math.sin(0.62) * 4, 0, Math.cos(0.62) * 4)); d.go(150); })()`,
    );
    await snap('portrait');
    await run(
      `(() => { const d = __demo; const V = d.sim.F.pos.constructor; d.aimAt = d.sim.F.pos.clone().add(new V(Math.sin(0.62 + 1.4) * 4, 0, Math.cos(0.62 + 1.4) * 4)); d.go(120); })()`,
    );
    await snap('portrait-side');
  }
  if (want('stand')) {
    await run(
      `(() => { const d = __demo; d.scene('sword', 9, 4, 6); const V = d.sim.F.pos.constructor; d.aimAt = d.sim.F.pos.clone().add(new V(Math.sin(0.62) * 4, 0, Math.cos(0.62) * 4)); d.go(150); })()`,
    );
    await snap('stand-front');
    // standing, three quarters from the side
    await run(
      `(() => { const d = __demo; const V = d.sim.F.pos.constructor; d.aimAt = d.sim.F.pos.clone().add(new V(4, 0, -1)); d.go(120); })()`,
    );
    await snap('stand-side');
    // the usual view: back three quarters, facing the giant, at play zoom
    await run(
      `(() => { const d = __demo; d.scene('sword', 27, 3, 7); d.aimAt = new d.sim.F.pos.constructor(0, 0, 0); d.lean = 0.45; d.high = 2.1; d.go(150); })()`,
    );
    await snap('play');
    await run(`(() => { const d = __demo; d.view.zoom = 13; d.lean = 0; d.high = 1.15; d.go(30); })()`);
    await snap('stand-back');
  }
  // mid-swing with each weapon, into a robot on the fighter's right
  if (want('swing'))
    for (const [arm, dist, frames] of [
      ['sword', 2.4, [14, 4, 4]],
      ['mallet', 2.3, [22, 6, 5]],
      ['gun', 5, [6, 10]],
      ['mines', 4.5, [8, 6]],
    ]) {
      await run(
        `(() => { const d = __demo; d.scene('${arm}', 13, 6, 6, [${dist}, 0]); d.go(40); d.sim.use('attack'); })()`,
      );
      for (const [i, n] of frames.entries()) {
        await go(n);
        await snap(`${arm}${i}`);
      }
    }
  // scale: the fighter with a robot beside it and the giant behind
  if (want('scale')) {
    await run(
      `(() => { const d = __demo; d.scene('sword', 20, 2.6, 4.4, [-1.7, -0.2]); d.target = null; d.aimAt = new d.sim.F.pos.constructor(0, 0, 0); d.lean = 0.35; d.high = 2; d.go(60); })()`,
    );
    await snap('scale');
    await run(`(() => { const d = __demo; d.view.zoom = 27; d.go(10); })()`);
    await snap('scale-play');
  }
  // the L key switches the look in the page
  if (want('toggle')) {
    const said = await run(
      `(() => { const d = __demo, was = d.view.look; dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyL' })); d.go(5); const now = d.view.look; dispatchEvent(new KeyboardEvent('keyup', { code: 'KeyL' })); dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyL' })); d.go(5); return was + ' > ' + now + ' > ' + d.view.look; })()`,
    );
    console.log('L key:', said);
  }
} finally {
  close();
}
