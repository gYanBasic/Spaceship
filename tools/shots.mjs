// Plays one exchange and saves frames.
// node tools/shots.mjs <name> <skill> <foe> <start distance> <json settings> <seconds after the skill starts...>
import { run, shot, close } from './page.mjs';
await run("__demo.sim.cfg.map = 'arena'"); // these films were made for the open arena; the page starts in the ship
const [name = 'a', skill = 'attack', foe = 'none', near = '2.3', cfg = '{}', ...times] = process.argv.slice(2);
try {
  const t0 =
    await run(`(() => { const d = __demo, skill = '${skill}', near = ${near}; d.stop(); Object.assign(d.sim.cfg, ${cfg}); d.setFoe('${foe}'); d.reset(); d.used = false;
    d.go = () => { const s = d.sim, to = s.M.pos.clone().sub(s.F.pos).setY(0), far = to.length() > near && !d.used; s.steer(far ? to.clone().normalize() : to.clone().set(0, 0, 0), s.M.pos.clone().setY(0), skill === 'block' && !far); if (!far && !d.used) { d.used = true; if (skill !== 'block') s.use(skill); } d.step(1 / 60); };
    while (!d.used && d.sim.time < 6) d.go(); return d.sim.time; })()`);
  for (const t of times.map(Number)) {
    const log = await run(
      `(() => { const d = __demo; while (d.sim.time < ${t0 + t}) d.go(); return JSON.stringify(d.sim.log); })()`,
    );
    await shot(`${name}-${t.toFixed(2)}`);
    console.log(t, log);
  }
} finally {
  close();
}
