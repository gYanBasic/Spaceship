// sticky mines: do they stick, does the blast throw things straight away from it, chains, E, the fighter's own safety, and how fast they kill
import { Sim, ready } from '../../src/sim.js';
import { V3, yawDir } from '../../src/math.js';
import { MINE } from '../../src/mines.js';
await ready();
const plant = (s, at, fuse = 0.01) => {
  const m = {
    id: 0,
    p: at.clone(),
    pp: at.clone(),
    v: new V3(),
    t: 0,
    fuse,
    part: null,
    l: null,
    n: new V3(0, 1, 0),
    ground: true,
    gone: false,
  };
  s.mines.push(m);
  return m;
};
const idle = (s, n, aim = new V3()) => {
  for (let k = 0; k < n; k++) {
    s.steer(new V3(), aim);
    s.step();
  }
};
const mid = p => p.world(new V3(...p.b.mid)),
  deg = r => ((r * 180) / Math.PI).toFixed(0);
const put = (s, z, x, zz) => {
  z.root.setTranslation({ x, y: 0.88, z: zz }, true);
  z.root.setLinvel({ x: 0, y: 0, z: 0 }, true);
  z.pos.set(x, 0, zz);
  z.gait.place(z.pos, z.yaw);
};

// 1. one robot, a mine on the ground beside it at 8 angles and 3 distances: which way does it go, and how fast?
for (const d of [0.5, 1.2, 2.2, 3]) {
  let err = 0,
    sp = 0,
    down = 0,
    dead = 0,
    n = 0;
  for (let i = 0; i < 8; i++) {
    const s = new Sim({ foe: 'none', mobs: 1, life: 99999 }),
      z = s.mobs[0],
      c = new V3(-6, 0, -4);
    put(s, z, c.x, c.z);
    idle(s, 30);
    const u = yawDir((i / 8) * Math.PI * 2);
    plant(s, c.clone().addScaledVector(u, -d).setY(0.06));
    let v = new V3();
    for (let k = 0; k < 40; k++) {
      s.steer(new V3(), new V3());
      s.step();
      const P = z.parts.pelvis || z.parts.torso;
      if (k === 20 && P) v = P.rb ? new V3().copy(P.rb.linvel()) : new V3().copy(z.root.linvel());
    }
    const flat = v.clone().setY(0);
    if (flat.length() > 0.3) {
      err += flat.normalize().angleTo(u);
      n++;
    }
    sp += v.length();
    down += z.rag || !z.alive ? 1 : 0;
    dead += z.alive ? 0 : 1;
    s.world.free();
  }
  console.log(
    `robot, mine ${d} m away`.padEnd(26),
    'thrown',
    n + '/8',
    '| off the line',
    n ? deg(err / n) + ' deg' : '-',
    '| speed',
    (sp / 8).toFixed(1),
    'm/s | knocked over',
    down,
    '| destroyed',
    dead,
  );
}

// 2. the giant, a mine on the ground 2 m from it, in front, at the side and behind: which way it is pushed, and does it go down?
for (const [name, a] of [
  ['front', 0],
  ['side', Math.PI / 2],
  ['back', Math.PI],
]) {
  let err = 0,
    moved = 0,
    top = 0,
    harm = 0,
    daze = 0;
  const N = 4;
  for (let i = 0; i < N; i++) {
    const s = new Sim({ foe: 'none', life: 99999 });
    idle(s, 60);
    const m = s.M,
      u = yawDir(m.yaw + a),
      at = m.pos.clone().setY(0).addScaledVector(u, 2.4).setY(0.06),
      p0 = m.pos.clone();
    plant(s, at);
    s.log.harm = 0;
    let dz = 0;
    for (let k = 0; k < 90; k++) {
      s.steer(new V3(), new V3());
      s.step();
      dz = Math.max(dz, m.daze);
      for (const e of s.events) if (e.type === 'topple') top++;
      s.events.length = 0;
    }
    const dm = m.pos.clone().sub(p0).setY(0);
    moved += dm.length();
    err += dm.length() > 0.05 ? dm.normalize().angleTo(u.clone().negate()) : Math.PI;
    harm += s.log.harm;
    daze += dz;
    s.world.free();
  }
  console.log(
    `giant, mine at its ${name}`.padEnd(26),
    'pushed',
    (moved / N).toFixed(2),
    'm | off the line',
    deg(err / N),
    'deg | most daze',
    (daze / N).toFixed(2),
    '| went down',
    top + '/' + N,
    '| harm',
    (harm / N).toFixed(1),
  );
}

// 2b. a mine stuck right on a limb: the limb is kicked, the body only as much as the blast came near it
for (const kind of ['tail', 'leg', 'arm']) {
  let moved = 0,
    top = 0,
    harm = 0,
    kick = 0;
  const N = 4;
  for (let i = 0; i < N; i++) {
    const s = new Sim({ foe: 'none', life: 99999 });
    idle(s, 60);
    const m = s.M,
      L = m.limbs.find(L => L.kind === kind),
      p = L.segs[L.segs.length - 1],
      at = mid(p),
      mm = plant(s, at);
    mm.ground = false;
    mm.part = p;
    mm.l = at.clone().sub(p.p).applyQuaternion(p.q.clone().invert());
    mm.ln = new V3(0, 1, 0);
    const p0 = m.pos.clone();
    s.log.harm = 0;
    let v = 0;
    for (let k = 0; k < 90; k++) {
      s.steer(new V3(), new V3());
      s.step();
      if (k === 3 && p.rb) v = new V3().copy(p.rb.linvel()).length();
      for (const e of s.events) if (e.type === 'topple') top++;
      s.events.length = 0;
    }
    moved += m.pos.distanceTo(p0);
    harm += s.log.harm;
    kick += v;
    s.world.free();
  }
  console.log(
    `giant, mine on its ${kind} tip`.padEnd(30),
    'body pushed',
    (moved / N).toFixed(2),
    'm | limb kicked to',
    (kick / N).toFixed(1),
    'm/s | went down',
    top + '/' + N,
    '| harm',
    (harm / N).toFixed(1),
  );
}

// 3. the fighter's own mine at its feet
for (const d of [0.4, 1, 1.8, 2.8]) {
  let fell = 0,
    moved = 0;
  const N = 4;
  for (let i = 0; i < N; i++) {
    const s = new Sim({ foe: 'none', arm: 'mines', life: 99999 });
    idle(s, 30);
    const p0 = s.F.pos.clone();
    plant(
      s,
      p0
        .clone()
        .addScaledVector(yawDir(i * 1.6), d)
        .setY(0.06),
    );
    for (let k = 0; k < 60; k++) {
      s.steer(new V3(), new V3());
      s.step();
      for (const e of s.events) if (e.type === 'fall') fell++;
      s.events.length = 0;
    }
    moved += s.F.pos.distanceTo(p0);
    s.world.free();
  }
  console.log(
    `fighter, own mine ${d} m away`.padEnd(30),
    'thrown off its feet',
    fell + '/' + N,
    '| moved',
    (moved / N).toFixed(2),
    'm',
  );
}

// 4. chains and E
{
  const s = new Sim({ foe: 'none', arm: 'mines' });
  idle(s, 10);
  plant(s, new V3(-8, 0.06, 4));
  plant(s, new V3(-8, 0.06, 5.8), 9);
  plant(s, new V3(-8, 0.06, 12), 9);
  let n = 0;
  for (let k = 0; k < 60; k++) {
    s.step();
    for (const e of s.events) if (e.type === 'blast') n++;
    s.events.length = 0;
  }
  console.log('chain: 3 mines, 1.8 m and 8 m apart: went off', n, '(want 2) | left', s.mines.length);
  s.world.free();
}
{
  const s = new Sim({ foe: 'none', arm: 'mines' });
  idle(s, 10);
  let stuck = 0;
  for (let i = 0; i < 3; i++) {
    s.steer(new V3(), new V3(-3 + i * 3, 0, 2));
    s.use('attack');
    for (let k = 0; k < 60; k++) {
      s.steer(new V3(), new V3(-3 + i * 3, 0, 2));
      s.step();
      for (const e of s.events) if (e.type === 'stick') stuck++;
      s.events.length = 0;
    }
  }
  const before = s.mines.length;
  s.use('bash');
  let n = 0;
  for (let k = 0; k < 40; k++) {
    s.step();
    for (const e of s.events) if (e.type === 'blast') n++;
    s.events.length = 0;
  }
  console.log('E: 3 lobbed, stuck', stuck, '| waiting', before, '| E set off', n, 'within 0.33 s');
  s.world.free();
}

// 5. lobbing at real targets: the giant's body, a leg, and a robot
for (const what of ['body', 'leg', 'robot']) {
  let stuck = 0,
    on = {};
  const N = 6;
  for (let i = 0; i < N; i++) {
    const s = new Sim({ foe: 'none', arm: 'mines', mobs: what === 'robot' ? 1 : 0, life: 99999 });
    if (what === 'robot') put(s, s.mobs[0], s.F.pos.x + 2 + i, s.F.pos.z - 4);
    idle(s, 40);
    const tgt = () =>
      what === 'robot'
        ? mid(s.mobs[0].parts.torso)
        : what === 'leg'
          ? mid(s.M.limbs.find(L => L.kind === 'leg').segs[1])
          : mid(s.M.body);
    s.steer(new V3(), tgt().setY(0), false, false, null, tgt());
    s.use('attack');
    for (let k = 0; k < 120; k++) {
      s.steer(new V3(), tgt().setY(0), false, false, null, tgt());
      s.step();
      for (const e of s.events)
        if (e.type === 'stick') {
          stuck++;
          on[e.what] = (on[e.what] || 0) + 1;
        }
      s.events.length = 0;
    }
    s.world.free();
  }
  console.log(`lob at the ${what}`.padEnd(18), 'stuck', stuck + '/' + N, JSON.stringify(on));
}

// 6. killing the giant from about 7 m, lobbing at its body as fast as the launcher allows
for (const foe of ['none', 'any']) {
  const N = 3;
  let secs = 0,
    ends = {},
    falls = 0,
    top = 0,
    kills = 0,
    ms = 0,
    steps = 0,
    worst = 0;
  for (let i = 0; i < N; i++) {
    const s = new Sim({ foe, arm: 'mines' });
    let k = 0;
    for (; k < 120 * 120 && s.M.alive; k++) {
      const F = s.F,
        to = s.M.pos.clone().sub(F.pos).setY(0),
        d = to.length(),
        want = 7,
        c = mid(s.M.body);
      s.steer(
        Math.abs(d - want) < 1 ? new V3() : to.normalize().multiplyScalar(Math.sign(d - want)),
        c.clone().setY(0),
        false,
        false,
        s.M.body,
        c,
      );
      if (F.mode === 'guard' && !F.queued) s.use('attack');
      const a = performance.now();
      s.step();
      const t = performance.now() - a;
      ms += t;
      steps++;
      worst = Math.max(worst, t);
      for (const e of s.events) {
        if (e.type === 'fall') falls++;
        if (e.type === 'topple') top++;
      }
      s.events.length = 0;
    }
    if (!s.M.alive) {
      kills++;
      secs += k / 120;
      ends[s.log.finish] = (ends[s.log.finish] || 0) + 1;
    }
    s.world.free();
  }
  console.log(
    `giant (${foe})`.padEnd(14),
    'killed',
    kills + '/' + N,
    'in',
    kills ? (secs / kills).toFixed(0) : '-',
    's',
    JSON.stringify(ends),
    '| it went down',
    (top / N).toFixed(1),
    '| fighter fell',
    (falls / N).toFixed(1),
    '|',
    (ms / steps).toFixed(2),
    'ms/step, worst',
    worst.toFixed(0),
  );
}

// 7. six robots for 45 s, lobbing at the nearest from about 5 m
{
  const N = 2,
    secs = 45;
  let kills = 0,
    ends = {},
    falls = 0,
    down = 0;
  for (let i = 0; i < N; i++) {
    const s = new Sim({ foe: 'none', arm: 'mines', mobs: 6, life: 99999 });
    for (let k = 0; k < 120 * secs; k++) {
      const F = s.F,
        near = s.mobs.filter(z => z.alive).sort((a, b) => a.pos.distanceTo(F.pos) - b.pos.distanceTo(F.pos))[0];
      if (near) {
        const to = near.pos.clone().sub(F.pos).setY(0),
          d = to.length(),
          c = near.parts.torso ? mid(near.parts.torso) : near.pos.clone().setY(0.9);
        s.steer(
          Math.abs(d - 5) < 0.6 ? new V3() : to.normalize().multiplyScalar(Math.sign(d - 5)),
          c.clone().setY(0),
          false,
          false,
          near.parts.torso || null,
          c,
        );
        if (Math.abs(d - 5) < 1.5 && F.mode === 'guard' && !F.queued) s.use('attack');
      } else s.steer(new V3(), new V3());
      s.step();
      for (const e of s.events) {
        if (e.type === 'fall') falls++;
        if (e.type === 'zfall') down++;
      }
      s.events.length = 0;
    }
    kills += s.log.robots || 0;
    for (const [k, v] of Object.entries(s.log.robotEnds || {})) ends[k] = (ends[k] || 0) + v;
    s.world.free();
  }
  console.log(
    'six robots'.padEnd(14),
    'ended per min',
    ((kills / N / secs) * 60).toFixed(1),
    JSON.stringify(ends),
    '| knocked over',
    (down / N).toFixed(0),
    '| fighter fell',
    (falls / N).toFixed(1),
  );
}
