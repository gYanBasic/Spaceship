// Screenshots of the ship's conduits (pipes, cable trays, the scrap belt): each room with the ship healthy, the same with the
// O overlay on (it should light up the very pipes and trays the room shows), then the pump broken: dead coolant pipes, and
// dark cable lights in the rooms that were shed. Uses the built page (npm run -s build first).
// Saves to tools/out/shots/conduits/*.png. Run: node tools/checks/film-conduits.mjs
import { mkdirSync } from 'node:fs';
mkdirSync('tools/out/shots/conduits', { recursive: true });
const { run, shot, close } = await import('../page.mjs');

const nap = ms => new Promise(r => setTimeout(r, ms)),
  put = (x, z) =>
    run(`(() => { const s = __demo.sim, F = s.F, y = F.root.translation().y; F.root.setTranslation({ x: ${x}, y, z: ${z} }, true);
      F.root.setLinvel({ x: 0, y: 0, z: 0 }, true); s.S.rb.setTranslation({ x: ${x}, y: 1.5, z: ${z} }, true); F.gait.place(F.pos.set(${x}, 0, ${z}), F.facing); })()`),
  fresh = async () => {
    await run(`__demo.sim.cfg.map = 'ship'; __demo.sim.cfg.mobs = 0; __demo.setFoe('none'); __demo.reset()`);
    await nap(300);
    await run('__demo.view.flows = false; __demo.view.zoom = 22');
  },
  sys = x => run(`(() => { const s = __demo.sim.systems; return ${x}; })()`),
  status = () =>
    sys(
      `s.rooms().map(o => o.id + ' ' + o.power.toFixed(2)).join(', ') + ' | heat ' + s.node('reactor').heat.toFixed(2) + ' | links ' + s.links().map(l => l.flow[0] + l.amount.toFixed(1)).join(' ')`,
    ),
  SPOTS = [
    ['bay', -3, 1],
    ['reactor', 12, -21],
    ['chamber', -7.5, -18.5],
    ['shaft', 14, 0],
    ['hold', 20, 21],
  ];
try {
  await fresh();
  console.log('frame', await run('__demo.sim.systems ? "systems" : "none"'));
  for (const [name, x, z] of SPOTS) {
    await put(x, z);
    await run('__demo.view.flows = false');
    await nap(1600);
    await shot('conduits/' + name);
    await run('__demo.view.flows = true');
    await nap(900);
    await shot('conduits/' + name + '-overlay');
  }
  console.log('healthy', await status());
  // the pump broken: let the cascade run its course
  await run('__demo.view.flows = false');
  await sys(`(s.damage('pump', 1000), s.node('pump').broken)`);
  await sys('(s.step(30), 0)');
  await nap(1500);
  console.log('pump broken', await status());
  for (const [name, x, z] of SPOTS) {
    await put(x, z);
    await run('__demo.view.flows = false');
    await nap(1600);
    await shot('conduits/' + name + '-pump-broken');
  }
  await put(-7.5, -18.5);
  await run('__demo.view.flows = true');
  await nap(1200);
  await shot('conduits/chamber-pump-broken-overlay');
  // a close look at each kind
  await fresh();
  await run('__demo.view.zoom = 11');
  for (const [name, x, z] of [
    ['close-chamber', -9, -19],
    ['close-bay', 0, -6],
    ['close-hold', 20, 24],
    ['close-shaft', 13, -3],
  ]) {
    await put(x, z);
    await nap(1500);
    await shot('conduits/' + name);
  }
} finally {
  close();
}
