// Screenshots of the systems overlay and the machine markers: the overlay in each room with the ship healthy, an overview,
// the pump broken partway into the cascade (power fading, the shaft going dark), the dark shaft and hold next to the lit bay,
// a shield taking hits, going down and its ring, a patched pump. Saves to tools/out/shots/ov-*.png
// Builds its own test page (tools/out/overlay.html from overlay-entry.js), so it works before the game wires the overlay in.
// Run: node tools/checks/film-overlay.mjs
import { build } from 'esbuild';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

mkdirSync('tools/out', { recursive: true });
const r = await build({
  entryPoints: ['tools/checks/overlay-entry.js'],
  bundle: true,
  minify: true,
  format: 'iife',
  write: false,
  target: 'es2022',
  logLevel: 'warning',
});
const js = r.outputFiles[0].text.replace(/<\/script/gi, '<\\/script');
writeFileSync(
  'tools/out/overlay.html',
  readFileSync('src/page.html', 'utf8').replace('/*BUNDLE*/', () => js),
);
process.env.PAGE_URL = pathToFileURL('tools/out/overlay.html').href;
const { run, shot, close } = await import('../page.mjs');

const nap = ms => new Promise(r => setTimeout(r, ms)),
  // move the local fighter (and its sword) to a spot, standing still
  put = (x, z) =>
    run(`(() => { const s = __demo.sim, F = s.F, y = F.root.translation().y; F.root.setTranslation({ x: ${x}, y, z: ${z} }, true);
      F.root.setLinvel({ x: 0, y: 0, z: 0 }, true); s.S.rb.setTranslation({ x: ${x}, y: 1.5, z: ${z} }, true); F.gait.place(F.pos.set(${x}, 0, ${z}), F.facing); })()`),
  fresh = async () => {
    await run(`__demo.sim.cfg.map = 'ship'; __demo.sim.cfg.mobs = 0; __demo.setFoe('none'); __demo.reset()`);
    await nap(300);
    await run('__ov.fresh(); __ov.on = true; __demo.view.zoom = 27');
  },
  sys = x => run(`(() => { const s = __demo.sim.systems; return ${x}; })()`),
  status = () =>
    sys(
      `s.rooms().map(o => o.id + ' ' + o.power.toFixed(2)).join(', ') + ' | heat ' + s.node('reactor').heat.toFixed(2) + ' | pump ' + s.node('pump').health.toFixed(2) + ' | shield ' + s.node('shield_reactor').charge.toFixed(2)`,
    );
try {
  // 1. healthy ship, overlay on, in each room
  for (const [name, x, z] of [
    ['bay', 0, 2],
    ['reactor', 3, -17],
    ['chamber', -8.5, -18.5],
    ['shaft', 14, -1],
    ['hold', 15, 19],
  ]) {
    await fresh();
    await put(x, z);
    await nap(1600);
    await shot('ov-' + name);
    console.log(name, await status());
  }
  // the whole graph from high up
  await fresh();
  await put(6, -6);
  await run('__demo.view.zoom = 48');
  await nap(1800);
  await shot('ov-overview');
  // the same room with the overlay off: only the markers
  await run('__demo.view.zoom = 27; __ov.on = false');
  await put(-8.5, -18.5);
  await nap(1400);
  await shot('ov-chamber-off');

  // 2. the pump broken: watch the cascade
  await fresh();
  await put(9, -1);
  await nap(800);
  await sys(`(s.damage('pump', 1000), s.node('pump').broken)`);
  await sys('(s.step(12), 0)');
  await nap(700);
  await shot('ov-cascade-mid');
  console.log('cascade 12 s', await status());
  await sys('(s.step(12), 0)');
  await nap(1500);
  await shot('ov-cascade-late');
  console.log('cascade 24 s', await status());
  await run('__ov.on = false');
  await nap(700);
  await shot('ov-dark-shaft');
  await put(12, 12);
  await nap(1600);
  await shot('ov-dark-hold');
  await run('__ov.on = true');
  await put(-11, -19.6);
  await nap(1600);
  await shot('ov-pump-broken');
  await run('__demo.view.zoom = 48');
  await put(6, -6);
  await nap(1800);
  await shot('ov-overview-cascade');
  await run('__demo.view.zoom = 27');
  // a stopgap on the pump
  await sys(`(s.patch('pump'), 0)`);
  await nap(1400);
  await shot('ov-pump-patched');
  console.log('patched', await status());

  // 3. a shield taking hits, then going down
  await fresh();
  await put(-8.5, -18.5);
  await run('__ov.on = false');
  await nap(1400);
  await shot('ov-shield-full');
  await run(
    `(() => { const s = __demo.sim.systems; let k = 0; const t = setInterval(() => { s.damage('pump', 7); if (++k > 5) clearInterval(t); }, 120); })()`,
  );
  await nap(330);
  await shot('ov-shield-hit');
  console.log('after hits', await status());
  await sys(`(s.damage('breaker', 60), 0)`);
  await nap(120);
  await shot('ov-shield-collapse');
  await nap(700);
  await shot('ov-shield-down');
  console.log('shield down', await status());

  // 4. forcing the chamber door: its health over the doorway, sparks on each blow
  await fresh();
  await run('__ov.on = false');
  await put(-3, -17);
  await nap(1200);
  await run(
    `(() => { const s = __demo.sim.systems; let k = 0; const t = setInterval(() => { s.damage('chamber_door', 30); if (++k > 3) clearInterval(t); }, 150); })()`,
  );
  await nap(500);
  await shot('ov-door-forced');
  console.log('door', await sys(`JSON.stringify(s.node('chamber_door'))`));
} finally {
  close();
}
