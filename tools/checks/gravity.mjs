// Jumping, and what changing gravity does: how high and how long a jump is at each strength, and whether the fighter,
// the giant, the robots and loose pieces stay sane when gravity weakens, vanishes or grows. Run: node tools/check.mjs gravity
import { Sim, ready } from '../../src/sim.js';
import { V3 } from '../../src/math.js';
let seed = +process.env.SEED || 1;
Math.random = () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
await ready();
const f = (v, n = 1) => v.toFixed(n);
let bad = 0;
const fail = msg => {
  bad++;
  console.log('  FAIL', msg);
};
const hold = s => s.steer(new V3(), s.F.pos.clone().add(new V3(0, 0, -3)));

// ---- 1. a standing jump at each strength (arena, nothing else around)
console.log('jumps (arena, no monster, no robots):');
for (const g of [1.5, 1, 0.5, 0.2, 0]) {
  const s = new Sim({ foe: 'none', gravity: g, mobs: 0 });
  s.M.alive && s.respawnMonster && 0;
  for (let k = 0; k < 120; k++) {
    hold(s);
    s.step();
  }
  s.events.length = 0;
  s.use('jump');
  let top = 0,
    t = 0,
    landed = null;
  for (let k = 0; k < 120 * 12 && landed === null; k++) {
    hold(s);
    s.step();
    t += 1 / 120;
    top = Math.max(top, s.F.air);
    for (const e of s.events) if (e.type === 'land') landed = t;
    s.events.length = 0;
  }
  console.log(
    `  gravity ${f(g * 100, 0)}%: highest ${f(top, 2)} m, ${landed === null ? 'still in the air after 12 s' : 'down after ' + f(landed, 2) + ' s'}; standing after: ${s.F.up}`,
  );
  if (g >= 0.5 && landed === null) fail(`no landing at ${g * 100}%`);
  if (g === 1 && (top < 0.8 || top > 1.5)) fail('a normal jump is not about a metre');
}

// ---- 1b. zero gravity: jump, float to the roof, then Space again boosts back down
{
  const s = new Sim({ foe: 'none', gravity: 0, mobs: 0 });
  for (let k = 0; k < 120; k++) {
    hold(s);
    s.step();
  }
  s.use('jump');
  let landed = null,
    top = 0;
  for (let k = 0; k < 120 * 15 && landed === null; k++) {
    if (k === 120 * 3) s.use('jump');
    hold(s);
    s.step();
    top = Math.max(top, s.F.air);
    for (const e of s.events) if (e.type === 'land') landed = k / 120;
    s.events.length = 0;
  }
  console.log(
    `  zero gravity, Space again after 3 s: highest ${f(top, 2)} m, ${landed === null ? 'never down' : 'down after ' + f(landed, 2) + ' s'}`,
  );
  if (landed === null) fail('the booster does not bring the fighter down in zero gravity');
}

// ---- 2. a fight going on while gravity changes: 20 s at each strength, robots and the giant in
for (const g of [0.5, 0.2, 0, 1.5]) {
  const s = new Sim({ mobs: 6, gravity: 1 });
  for (let k = 0; k < 120 * 3; k++) {
    hold(s);
    s.step();
  }
  s.setGravity(g);
  let high = 0,
    gone = 0,
    giantUp = 0,
    n = 0,
    debrisHigh = 0;
  for (let k = 0; k < 120 * 20; k++) {
    hold(s);
    if (k % 150 === 0) s.use('attack');
    s.step();
    s.events.length = 0;
    if (k % 12 === 0) {
      n++;
      if (s.M.alive && s.M.pos.y > 0) giantUp++;
      for (const z of s.mobs) if (z.alive) high = Math.max(high, z.root.translation().y);
      for (const p of s.parts) if (!p.attached && p.p.y > debrisHigh) debrisHigh = p.p.y;
    }
  }
  for (const p of s.parts) if (p.p.y > 60 || Math.abs(p.p.x) > 200 || Math.abs(p.p.z) > 200) gone++;
  const nan = [...s.parts].some(p => !Number.isFinite(p.p.x + p.p.y + p.p.z));
  console.log(
    `gravity ${f(g * 100, 0)}% for 20 s with a fight: fighter standing ${s.F.up}, at height ${f(s.F.air, 2)}; giant ${s.M.alive ? 'alive' : 'down'} at ${f(s.M.pos.y, 2)} m; robots' bodies highest ${f(high, 2)} m; loose pieces highest ${f(debrisHigh, 1)} m, flown far away ${gone}; NaN ${nan}`,
  );
  if (nan) fail('a body went to NaN');
}

// ---- 3. the ship: the engine throttle sets gravity, and the field follows it
{
  const s = new Sim({ map: 'ship', mobs: 0, foe: 'none' });
  s.setGravity(0);
  const seen = [];
  for (let k = 0; k < 120 * 6; k++) {
    hold(s);
    s.step();
    if (k % 120 === 119) seen.push(f(s.gNow, 2));
    s.events.length = 0;
  }
  console.log(`\nship, throttle set to 0: gravity each second ${seen.join(', ')}`);
  if (s.gNow !== 0) fail('the ship did not reach zero gravity');
  s.systems.damage('throttle', 1e6);
  s.setGravity(1);
  for (let k = 0; k < 120 * 2; k++) s.step();
  console.log(`  throttle broken, set back to 100%: gravity ${f(s.gNow, 2)} (a broken throttle is stuck)`);
}
console.log(bad ? `\n${bad} FAILED` : '\nall gravity checks passed');
