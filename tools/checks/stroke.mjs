// which stroke does the fighter pick, and does it hit what was pointed at?
import { Sim, ready } from '../../src/sim.js';
import { V3, yawDir, yawOf } from '../../src/math.js';
await ready();
const run = (name, target, down, stroke) => {
  let over = 0,
    hit = 0,
    N = 12,
    seen = 0,
    fell = 0,
    some = 0,
    hs = [];
  for (let i = 0; i < N; i++) {
    const s = new Sim({ foe: 'none', stroke });
    for (let k = 0; k < i * 9 + 20; k++) s.step();
    if (down) {
      s.M.daze = 9;
      for (let k = 0; k < 130; k++) s.step();
      s.M.down = 5;
    }
    const p = target(s.M);
    if (!p) continue;
    seen++;
    const c = p.world(new V3(...p.b.mid));
    hs.push(c.y);
    const out = c.clone().sub(s.M.pos).setY(0);
    if (out.length() < 0.5) out.copy(yawDir(s.M.yaw));
    const sd = new V3(out.z, 0, -out.x).normalize().multiplyScalar(i % 2 ? 1 : -1),
      at =
        p.limb && c.y < 3.4
          ? c.clone().addScaledVector(sd.add(out.normalize().multiplyScalar(0.4)).normalize(), 1.9)
          : down
            ? c.clone().addScaledVector(sd, 3)
            : s.M.pos.clone().addScaledVector(out.normalize(), 2.7),
      y = s.F.root.translation().y;
    s.F.root.setTranslation({ x: at.x, y, z: at.z }, true);
    const aim = p.limb && c.y < 3.4 ? c.clone().setY(0) : s.M.pos.clone().setY(0);
    s.F.facing = s.F.aimYaw = yawOf(aim.clone().sub(at).setY(0));
    const look = () => s.spotOn(p);
    s.S.rb.setTranslation({ x: at.x, y: 1.6, z: at.z }, true);
    for (let k = 0; k < 40; k++) {
      s.steer(new V3(), look(), false, false, p);
      s.step();
    }
    s.events.length = 0;
    s.use('attack');
    let touched = false,
      any = false,
      o = null;
    const n0 = p.grid.parted.reduce((a, b) => a + !!b, 0);
    for (let k = 0; k < 90; k++) {
      s.steer(new V3(), look(), false, false, p);
      s.step();
      if (o === null && s.F.mode === 'swing') o = s.F.over;
      if (p.grid.parted.some(Boolean)) touched = true;
      if (s.F.mode === 'swing') for (const q of s.parts) if (q.owner === 'M' && q.grid.parted.some(Boolean)) any = true;
    }
    if (!s.F.up) fell++;
    if (o) over++;
    if (touched) hit++;
    if (any) some++;
  }
  console.log(
    name.padEnd(28),
    stroke.padEnd(7),
    'height',
    (hs.reduce((a, b) => a + b, 0) / hs.length).toFixed(1),
    'downward',
    over + '/' + seen,
    'hit it',
    hit + '/' + seen,
    'hit any part',
    some,
    'fell',
    fell,
  );
};
for (const st of ['auto', 'across']) {
  run('standing, body', m => m.body, 0, st);
  run('standing, shin', m => m.leg[1].segs[1], 0, st);
  run('standing, tail tip', m => m.tail.segs.at(-1), 0, st);
  run('fallen, tail middle', m => m.tail.segs[2], 1, st);
  run('fallen, tail tip', m => m.tail.segs.at(-1), 1, st);
  run('fallen, forearm', m => m.arm[1].segs[1], 1, st);
  run('fallen, body', m => m.body, 1, st);
}
