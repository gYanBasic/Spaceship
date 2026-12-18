// Presses the real keys and mouse buttons in real time and checks that each one does its job.
import { run, send, shot, close } from './page.mjs';
const nap = ms => new Promise(r => setTimeout(r, ms)),
  key = (type, code) => send('Input.dispatchKeyEvent', { type, code, key: code }),
  btn = (type, button, x, y, buttons) =>
    send('Input.dispatchMouseEvent', { type, button, x, y, buttons, clickCount: 1 });
const state = () =>
    run(
      `(() => { const s = __demo.sim, F = s.F; return { mode: F.mode, block: !!F.block, up: F.sh.up, pos: [F.pos.x, F.pos.z].map(v => +v.toFixed(2)), grip: F.grip, log: s.log.shield.join() }; })()`,
    ),
  say = (n, s) => console.log(n.padEnd(22), JSON.stringify(s));
const over = () =>
  run(
    `(() => { const m = __demo.sim.M.pos.clone().setY(2.5).project(__demo.view.cam); return [(m.x + 1) / 2 * innerWidth, (1 - m.y) / 2 * innerHeight]; })()`,
  );
const watch = async (n, ms) => {
  const seen = new Set();
  for (let i = 0; i < ms / 30; i++) {
    seen.add((await state()).mode);
    await nap(30);
  }
  console.log(n.padEnd(22), [...seen].join(' > '));
};
try {
  // the page starts in the ship; these tests were made for the open arena (the giant close by), so they run there.
  // The ship gets its own part at the end.
  await run("__demo.sim.cfg.map = 'arena'; __demo.sim.cfg.mobs = 0; __demo.setFoe('none'); __demo.reset()");
  await nap(300);
  say('start', await state());
  for (const k of ['KeyW', 'KeyA', 'KeyS', 'KeyD']) {
    const a = (await state()).pos;
    await key('keyDown', k);
    await nap(400);
    await key('keyUp', k);
    const b = await run(
      `(() => { const d = __demo, p = d.sim.F.pos.clone(), q = p.clone(); p.set(${a[0]}, 0, ${a[1]}).project(d.view.cam); q.project(d.view.cam); return [+(q.x - p.x).toFixed(2), +(q.y - p.y).toFixed(2)]; })()`,
    );
    console.log(k, 'moved on screen (right, up)', b);
  }
  let [x, y] = await over();
  await btn('mouseMoved', 'none', x, y, 0);
  await btn('mousePressed', 'left', x, y, 1);
  await btn('mouseReleased', 'left', x, y, 0);
  await watch('left click', 700);
  await btn('mousePressed', 'right', x, y, 2);
  await nap(300);
  say('right held', await state());
  await shot('play-block');
  await btn('mousePressed', 'left', x, y, 3);
  await btn('mouseReleased', 'left', x, y, 2);
  await watch('left while blocking', 600);
  await btn('mouseReleased', 'right', x, y, 0);
  await nap(100);
  say('right released', await state());
  for (const [k, n, ms] of [
    ['Space', 'Space', 600],
    ['KeyE', 'E', 800],
    ['KeyQ', 'Q', 1600],
  ]) {
    await nap(700);
    [x, y] = await over();
    await btn('mouseMoved', 'none', x, y, 0);
    await key('keyDown', k);
    await key('keyUp', k);
    await watch(n, ms);
  }
  const label = () =>
    run("document.querySelector('.skill[data-k=attack]').textContent + ' / ' + __demo.sim.cfg.stroke");
  for (let i = 0; i < 3; i++) {
    await key('keyDown', 'KeyF');
    await key('keyUp', 'KeyF');
    await nap(60);
    console.log('F pressed', await label());
    if (i === 1) {
      await nap(900);
      [x, y] = await over();
      await btn('mouseMoved', 'none', x, y, 0);
      await btn('mousePressed', 'left', x, y, 1);
      await btn('mouseReleased', 'left', x, y, 0);
      await nap(150);
      console.log('swings downward', await run('__demo.sim.F.over'));
      await nap(900);
    }
  }
  // hold E with the mouse on the giant, from a few steps away
  await run("__demo.sim.cfg.mobs = 0; __demo.setFoe('none'); __demo.reset()");
  await nap(400);
  [x, y] = await over();
  await btn('mouseMoved', 'none', x, y, 0);
  await key('keyDown', 'KeyW');
  await nap(520);
  await key('keyUp', 'KeyW');
  [x, y] = await over();
  await btn('mouseMoved', 'none', x, y, 0);
  await key('keyDown', 'KeyE');
  await nap(1500);
  console.log('E held: load', await run('__demo.sim.F.load'), (await state()).mode);
  await shot('play-load');
  await key('keyUp', 'KeyE');
  await nap(1900);
  console.log('released: toppled', await run('__demo.sim.log.toppled'));
  await shot('play-down');
  // every weapon from its own key: what it is called on screen, what its buttons do, and that it can finish the giant
  const press = async (k, ms = 0) => {
      await key('keyDown', k);
      if (ms) await nap(ms);
      await key('keyUp', k);
    },
    aimAt = async () => {
      [x, y] = await over();
      await btn('mouseMoved', 'none', x, y, 0);
    },
    info = () =>
      run(
        `(() => { const s = __demo.sim; return { arm: s.arm, chosen: document.querySelector('#arms .on')?.textContent, buttons: [...document.querySelectorAll('.skill')].map(b => b.textContent.trim()).join(' | '), hp: +s.M.hp.toFixed(0), alive: s.M.alive }; })()`,
      );
  for (const [k, n] of [
    ['Digit1', 'sword'],
    ['Digit2', 'mallet'],
    ['Digit3', 'gun'],
  ]) {
    await run("__demo.sim.cfg.mobs = 0; __demo.setFoe('none'); __demo.reset()");
    await press(k);
    await nap(500);
    say('weapon ' + n, await info());
    await aimAt();
    if (n !== 'gun') {
      await key('keyDown', 'KeyW');
      await nap(620);
      await key('keyUp', 'KeyW');
      await aimAt();
    }
    await btn('mousePressed', 'left', x, y, 1);
    await nap(900);
    if (n === 'gun') console.log('bolts in the air', await run('__demo.sim.bolts.length'));
    await shot(`play-${n}`);
    await nap(700);
    await btn('mouseReleased', 'left', x, y, 0);
    await nap(400);
    say('  after LMB held', { hp: (await info()).hp });
    await aimAt();
    await key('keyDown', 'KeyE');
    await nap(1400);
    console.log('  E held', (await state()).mode, 'load', await run('__demo.sim.F.load'));
    await key('keyUp', 'KeyE');
    await nap(450);
    await shot(`play-${n}-e`);
    await nap(1500);
    say('  after E', { hp: (await info()).hp });
    if (n === 'gun') {
      await aimAt();
      await press('KeyQ');
      await nap(300);
      const a = await state();
      await btn('mousePressed', 'right', x, y, 2);
      await nap(300);
      const b = await state();
      await btn('mouseReleased', 'right', x, y, 0);
      say('  gun Q / RMB', { afterQ: a.mode, blockHeld: b.block });
    }
    await run('__demo.sim.M.hp = 1');
    if (n !== 'gun') {
      for (let i = 0; i < 40; i++) {
        const d = await run(
          `(() => { const s = __demo.sim, c = __demo.view.cam, a = s.F.pos.clone().project(c), b = s.M.pos.clone().setY(0).project(c); return { x: (b.x - a.x) * 1.8, y: b.y - a.y, far: s.F.pos.distanceTo(s.M.pos.clone().setY(0)) }; })()`,
        );
        if (d.far < 2.5) break;
        await press(Math.abs(d.x) > Math.abs(d.y) ? (d.x > 0 ? 'KeyD' : 'KeyA') : d.y > 0 ? 'KeyW' : 'KeyS', 110);
      }
    }
    await aimAt();
    await btn('mousePressed', 'left', x, y, 1);
    await nap(1500);
    await btn('mouseReleased', 'left', x, y, 0);
    await shot(`play-${n}-kill`);
    say('  last blow', { alive: (await info()).alive });
    await nap(1500);
    await press('KeyT');
    await nap(700);
    say('  T', { alive: (await info()).alive, hp: (await info()).hp });
  }
  // sticky mines from key 4: throw two at the giant, then E sets them off
  {
    await run("__demo.sim.cfg.mobs = 0; __demo.setFoe('none'); __demo.reset()");
    await press('Digit4');
    await nap(500);
    say('weapon mines', await info());
    await aimAt();
    const hp0 = (await info()).hp;
    for (let i = 0; i < 2; i++) {
      await btn('mousePressed', 'left', x, y, 1);
      await nap(120);
      await btn('mouseReleased', 'left', x, y, 0);
      await nap(700);
    }
    say(
      '  thrown',
      JSON.parse(
        await run(
          "JSON.stringify({ out: __demo.sim.mines.length, stuck: __demo.sim.mines.filter(m => m.part || m.ground).length, on: __demo.sim.mines.map(m => m.part ? (m.part.owner === 'M' ? 'giant' : 'other') : m.ground ? 'ground' : 'air') })",
        ),
      ),
    );
    await shot('play-mines');
    await press('KeyE');
    await nap(120);
    await shot('play-blast');
    await nap(600);
    say('  after E', {
      out: await run('__demo.sim.mines.length'),
      blasts: await run('__demo.sim.log.blasts'),
      hp: (await info()).hp,
      was: hp0,
    });
  }
  const order = [];
  for (let i = 0; i < 4; i++) {
    await press('KeyX');
    await nap(150);
    order.push((await info()).arm);
  }
  console.log('X goes through', order.join(' > '));
  // small robots: the page's own pack, walked up to with WASD and fought with the mouse and Q
  await run("__demo.sim.cfg.mobs = 4; __demo.sim.cfg.stroke = 'auto'; __demo.setFoe('none'); __demo.reset()");
  await press('Digit1');
  await nap(1500);
  console.log('robots on the field', await run('__demo.sim.mobs.filter(z => z.alive).length'));
  const near = () =>
    run(
      `(() => { const s = __demo.sim, c = __demo.view.cam, z = s.mobs.filter(z => z.alive && !z.rag).sort((a, b) => a.pos.distanceTo(s.F.pos) - b.pos.distanceTo(s.F.pos))[0]; if (!z) return null; const a = s.F.pos.clone().project(c), b = z.pos.clone().project(c), m = z.pos.clone().setY(1).project(c); return { x: (b.x - a.x) * 1.8, y: b.y - a.y, far: s.F.pos.distanceTo(z.pos), at: [(m.x + 1) / 2 * innerWidth, (1 - m.y) / 2 * innerHeight] }; })()`,
    );
  let blows = 0;
  for (let i = 0; i < 160 && blows < 14; i++) {
    const d = await near();
    if (!d) {
      await nap(200);
      continue;
    }
    [x, y] = d.at;
    await btn('mouseMoved', 'none', x, y, 0);
    if (d.far > 2.2) {
      await press(Math.abs(d.x) > Math.abs(d.y) ? (d.x > 0 ? 'KeyD' : 'KeyA') : d.y > 0 ? 'KeyW' : 'KeyS', 140);
      continue;
    }
    blows++;
    if (blows % 3 === 0) await press('KeyQ');
    else {
      await btn('mousePressed', 'left', x, y, 1);
      await nap(120);
      await btn('mouseReleased', 'left', x, y, 0);
    }
    await nap(700);
  }
  console.log(
    'robots ended',
    await run('JSON.stringify([__demo.sim.log.robots, __demo.sim.log.robotEnds, __demo.sim.log.robotsDown])'),
    'blows',
    blows,
  );
  await shot('play-robots');
  const skill = { Digit1: 'thrust', Digit2: 'slam', Digit3: 'attack', Digit4: 'attack' };
  for (const arm of ['Digit1', 'Digit2', 'Digit3', 'Digit4']) {
    await run("__demo.sim.cfg.mobs = 6; __demo.setFoe('any'); __demo.reset()");
    await press(arm);
    const fps = await run(
      `new Promise(ok => { const t = []; let a = performance.now(); const f = () => { const b = performance.now(); t.push(b - a); a = b; if (t.length % 45 === 0) __demo.sim.use(['attack', '${skill[arm]}', 'bash'][t.length / 45 % 3]); t.length < 900 ? requestAnimationFrame(f) : (t.sort((x, y) => x - y), ok({ median: t[450], p95: t[855], worst: t[899] })); }; f(); })`,
    );
    console.log('frame ms', arm, fps);
  }
  // the ship, the page's own map: real keys walk the fighter into walls, which hold; the giant comes in through the big door
  {
    await run("__demo.sim.cfg.map = 'ship'; __demo.sim.cfg.mobs = 6; __demo.setFoe('any'); __demo.reset()");
    await press('Digit1');
    await nap(500);
    const ship = () =>
      run(
        `JSON.stringify((() => { const s = __demo.sim, F = s.F, m = s.map, r = m.roomAt(F.pos.x, F.pos.z), g = m.roomAt(s.M.pos.x, s.M.pos.z); return { room: r ? r.id : 'doorway', pos: [+F.pos.x.toFixed(2), +F.pos.z.toFixed(2)], inWall: !m.walkable(F.pos.x, F.pos.z) && !m.doorAt(F.pos.x, F.pos.z), giant: g ? g.id : 'doorway', giantGap: +Math.hypot(s.M.pos.x - F.pos.x, s.M.pos.z - F.pos.z).toFixed(1), robots: s.mobs.filter(z => z.alive).length, machines: s.machines.size }; })())`,
      ).then(JSON.parse);
    say('ship start', await ship());
    for (const [k, ms] of [
      ['KeyA', 3500],
      ['KeyS', 3500],
      ['KeyD', 2500],
    ]) {
      await key('keyDown', k);
      await nap(ms);
      await key('keyUp', k);
      say('ship held ' + k, await ship());
    }
    await shot('play-ship-wall');
    await nap(2500);
    say('ship later', await ship());
    await shot('play-ship');
    const fps = await run(
      `new Promise(ok => { const t = []; let a = performance.now(); const f = () => { const b = performance.now(); t.push(b - a); a = b; t.length < 600 ? requestAnimationFrame(f) : (t.sort((x, y) => x - y), ok({ median: t[300], p95: t[570], worst: t[599] })); }; f(); })`,
    );
    console.log('frame ms ship', fps);
  }
  await shot('play-end');
} finally {
  close();
}
