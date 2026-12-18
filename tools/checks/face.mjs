import { Sim, ready } from '../../src/sim.js';
await ready();
const yd = a => ({ x: Math.sin(a), z: Math.cos(a) });
// put the fighter at an angle around the monster, attack at once, see how far the monster goes
for (const [skill, hold, R] of [
  ['slam', 0, 5],
  ['bash', 0, 4],
  ['bash', 0.6, 4],
])
  for (const [name, ang, foe] of [
    ['front', 0, 'none'],
    ['side', Math.PI / 2, 'none'],
    ['side guarded', Math.PI / 2, 'guard'],
    ['back', Math.PI, 'none'],
    ['back, beside tail', 2.6, 'none'],
  ]) {
    const N = 16,
      o = { stagger: 0, topple: 0, fall: 0, guarded: 0 },
      where = {};
    let move = 0;
    for (let i = 0; i < N; i++) {
      const s = new Sim({ foe, arm: skill === 'slam' ? 'mallet' : 'sword' });
      for (let k = 0; k < i * 7; k++) s.step();
      const u = yd(s.M.yaw + ang),
        w = s.F.root.translation();
      s.F.root.setTranslation({ x: s.M.pos.x + u.x * R, y: w.y, z: s.M.pos.z + u.z * R }, true);
      s.F.facing = s.F.aimYaw = Math.atan2(-u.x, -u.z);
      for (let k = 0; k < 4; k++) {
        s.steer(s.F.wish.set(0, 0, 0), s.M.pos.clone().setY(0));
        s.step();
      }
      s.events.length = 0;
      s.log.shove.length = 0;
      const at = s.M.pos.clone();
      s.use(skill);
      let far = 0;
      for (let k = 0; k < 300; k++) {
        s.steer(s.F.wish.set(0, 0, 0), s.M.pos.clone().setY(0), false, k / 120 < hold);
        s.step();
        {
          const d = s.M.pos.clone().sub(at);
          far = Math.max(far, -d.x * u.x - d.z * u.z);
          if (process.env.V && i < 3 && s.events.some(e => e.type === 'fall'))
            console.log(
              name,
              i,
              't',
              k,
              'mode',
              s.F.mode,
              'shock',
              s.log.shock.toFixed(1),
              'contest',
              s.log.contest.join(),
              'last',
              JSON.stringify(s.F.dbg),
            );
        }
        for (const e of s.events) if (e.type in o) o[e.type]++;
        if (process.env.V && i < 3 && name.startsWith('back'))
          for (const e of s.events)
            if (['shove', 'land', 'stopped', 'deflected', 'through', 'fall', 'stagger', 'topple'].includes(e.type))
              console.log(
                '  ',
                name,
                i,
                k,
                e.type,
                e.J | 0,
                e.what || '',
                'F dist',
                s.F.pos.distanceTo(s.M.pos.clone().setY(0)).toFixed(1),
                'vM',
                s.M.speed.toFixed(1),
              );
        s.events.length = 0;
      }
      move += far;
      for (const x of s.log.shove) where[x] = (where[x] || 0) + 1;
    }
    console.log(
      (skill + (hold ? ' loaded' : '')).padEnd(12),
      name.padEnd(13),
      'pushed',
      (move / N).toFixed(2),
      'm',
      JSON.stringify(o),
      JSON.stringify(where),
    );
  }
// same blow to the fighter from each side
for (const [name, ang, up] of [
  ['front', 0],
  ['side', Math.PI / 2],
  ['back', Math.PI],
  ['side, shield there', Math.PI / 2, 1],
]) {
  let k = 0,
    s = new Sim({ foe: 'none' });
  for (let i = 0; i < 60; i++) s.step();
  if (up) {
    s.F.sh.up = true;
    s.F.sh.yaw = s.F.facing + ang;
  }
  console.log('fighter', name, s.fighterGive(s.F.facing + ang).toFixed(2));
}
// can a runner get behind it?
for (const R of [3, 3.6, 4.5]) {
  const s = new Sim({ foe: 'none' });
  let t = 0,
    got = -1;
  for (let k = 0; k < 1200 && got < 0; k++) {
    const d = s.F.pos.clone().sub(s.M.pos).setY(0),
      r = d.length(),
      tan = d
        .clone()
        .set(d.z, 0, -d.x)
        .normalize()
        .addScaledVector(d.normalize(), (R - r) * 1.2)
        .normalize();
    const near = r < R + 0.8;
    if (near && !t) t = k;
    s.steer(near ? tan : d.multiplyScalar(-1), s.M.pos.clone().setY(0));
    s.step();
    const f = s.F.pos.clone().sub(s.M.pos),
      rel = Math.atan2(Math.sin(Math.atan2(f.x, f.z) - s.M.yaw), Math.cos(Math.atan2(f.x, f.z) - s.M.yaw));
    if (t && Math.abs(rel) > 2.5) got = k;
    s.events.length = 0;
  }
  console.log('circling at', R, 'm: behind it after', got < 0 ? 'never' : ((got - t) / 120).toFixed(1) + ' s');
}
