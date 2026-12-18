// Screenshots of the ship's rooms (the page's default map): each room with the fighter in it, against a wall (the cutaway),
// the giant coming through the big door, and a locked door shut and open. Saves to tools/out/shots/rooms-*.png
// Run (after node build.mjs): node tools/checks/film-rooms.mjs
import { run, shot, close } from '../page.mjs';
const nap = ms => new Promise(r => setTimeout(r, ms)),
  // move the local fighter (and its sword) to a spot, standing still
  put = (x, z) =>
    run(`(() => { const s = __demo.sim, F = s.F, y = F.root.translation().y; F.root.setTranslation({ x: ${x}, y, z: ${z} }, true);
      F.root.setLinvel({ x: 0, y: 0, z: 0 }, true); s.S.rb.setTranslation({ x: ${x}, y: 1.5, z: ${z} }, true); F.gait.place(F.pos.set(${x}, 0, ${z}), F.facing); })()`),
  fresh = (mobs, foe) =>
    run(`__demo.sim.cfg.map = 'ship'; __demo.sim.cfg.mobs = ${mobs}; __demo.setFoe('${foe}'); __demo.reset()`),
  where = () =>
    run(
      `(() => { const s = __demo.sim, r = s.map.roomAt(s.F.pos.x, s.F.pos.z); return [r ? r.id : 'doorway', +s.F.pos.x.toFixed(1), +s.F.pos.z.toFixed(1), 'giant', +s.M.pos.x.toFixed(1), +s.M.pos.z.toFixed(1)].join(' '); })()`,
    );
try {
  await fresh(6, 'none');
  await nap(1500);
  await shot('rooms-bay-start');
  console.log('bay start', await where());
  for (const [name, x, z] of [
    ['bay-south-wall', 2, 7.2],
    ['bay-east-door', 8.5, 0],
    ['reactor', 4, -18],
    ['chamber-door', -3.2, -18],
    ['shaft', 14, 0],
    ['hold', 16, 20],
    ['hold-corner', 28, 29],
  ]) {
    await fresh(6, 'none');
    await put(x, z);
    await nap(1800);
    await shot('rooms-' + name);
    console.log(name, await where());
  }
  // the giant walks from the reactor room through the big door toward the fighter in the bay
  await fresh(0, 'any');
  await put(-2, 2);
  await nap(2600);
  await shot('rooms-giant-door');
  console.log('giant at the door', await where());
  // a locked door, then opened
  await fresh(0, 'none');
  await put(-3.2, -16);
  await nap(1500);
  await shot('rooms-locked');
  await run("__demo.sim.unlock('chamber_door')");
  await nap(1500);
  await shot('rooms-unlocked');
  console.log('door open', await run("__demo.sim.map.doors.find(d => d.id === 'chamber_door').locked"));
} finally {
  close();
}
