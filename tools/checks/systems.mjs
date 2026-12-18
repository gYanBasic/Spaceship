// The ship's systems on their own (no Sim): does the cascade unfold in an order and at a pace a player can follow?
// Run: node tools/check.mjs systems
import { Systems } from '../../src/systems.js';

const HZ = 120, // the simulation's step rate
  pc = v => (v * 100).toFixed(0).padStart(3) + '%',
  vec = g => '[' + g.map(c => (Math.abs(c) < 0.005 ? '0' : c.toFixed(2))).join(', ') + ']';

// What one event says, in a line.
function say(e) {
  const x = { ...e };
  delete x.type;
  delete x.id;
  delete x.room;
  delete x.t;
  const more = Object.entries(x)
    .map(([k, v]) => `${k} ${v}`)
    .join(', ');
  return `${e.type.padEnd(16)} ${e.id}${more ? '  (' + more + ')' : ''}`;
}
// A line about the whole ship at this moment.
function status(s) {
  const r = s.node('reactor'),
    rooms = s
      .rooms()
      .map(o => `${o.id} ${pc(o.power)}`)
      .join('  '),
    shaft = s.room('shaft');
  return `heat ${r.heat.toFixed(2)} output ${pc(r.output)} coolant ${pc(r.coolant)} | ${rooms} | shaft g ${vec(shaft.gravity)}`;
}

// Run a scenario: seconds long, with actions at given times, scrap delivered every `every` seconds (0: never),
// a status line every `show` seconds, and every event printed as it happens.
function run(title, seconds, { at = [], every = 4, show = 2, quiet = [], line = status } = {}) {
  console.log('\n-- ' + title);
  const s = new Systems(),
    todo = [...at].sort((a, b) => a[0] - b[0]);
  let robots = 0,
    lastShow = -1,
    lastDeliver = 0;
  for (let k = 0; k <= seconds * HZ; k++) {
    const t = k / HZ;
    while (todo.length && todo[0][0] <= t + 1e-9) {
      const [when, what, f] = todo.shift();
      f(s);
      console.log(`${when.toFixed(1).padStart(6)} s  >> ${what}`);
    }
    if (every && t - lastDeliver >= every - 1e-9) {
      lastDeliver = t;
      s.deliver('fabricator', s.take('scrap_hold', 5));
    }
    s.step(1 / HZ);
    for (const e of s.events) {
      if (e.type === 'robot_ready') robots++;
      if (!quiet.includes(e.type)) console.log(`${e.t.toFixed(1).padStart(6)} s  ${say(e)}`);
    }
    s.events.length = 0;
    const tick = Math.floor(t / show + 1e-9);
    if (show && tick !== lastShow) {
      lastShow = tick;
      console.log(`${t.toFixed(1).padStart(6)} s  ${line(s)}`);
    }
  }
  return { s, robots };
}

// 1. Nothing goes wrong: everything powered, robots built while haulers bring scrap, gravity normal.
{
  const { s, robots } = run('steady: 30 s, scrap delivered every 4 s', 30, { show: 10 });
  const f = s.node('fabricator');
  console.log(
    `   robots built ${robots}; fabricator scrap ${f.scrap.toFixed(0)}, hold pile ${s.node('scrap_hold').scrap.toFixed(0)}; ship gravity ${s.node('throttle').strength}`,
  );
}

// 2. The pump is broken at 5 s and nobody answers.
const breakPump = [5, 'pump broken', s => s.damage('pump', 1000)];
run('pump broken at 5 s, no answer', 40, { at: [breakPump], quiet: ['robot_ready'] });

// 3. The ship answers: a stopgap at 12 s; separately, the bypass through the hold opened at 15 s;
// then a late answer after the cascade has begun (stopgap at 26 s, bypass at 30 s).
const patchPump = [12, 'repair robots patch the pump (stopgap)', s => s.patch('pump')],
  openBypass = [15, 'robots open the bypass through the cargo hold', s => s.set('bypass_hold', 'open', 1)];
const quiet = ['robot_ready'];
run('pump broken at 5 s, stopgap at 12 s (lasts 30 s)', 50, { at: [breakPump, patchPump], quiet, show: 4 });
run('pump broken at 5 s, bypass opened at 15 s', 30, { at: [breakPump, openBypass], quiet, show: 3 });
run('pump broken at 5 s, late answer: stopgap at 26 s, bypass at 30 s', 45, {
  at: [
    breakPump,
    [26, 'repair robots patch the pump (stopgap)', s => s.patch('pump')],
    [30, 'robots open the bypass through the cargo hold', s => s.set('bypass_hold', 'open', 1)],
  ],
  quiet,
  show: 3,
});
run('pump broken at 5 s, bypass at 15 s, then the player breaks the bypass line at 25 s', 45, {
  at: [breakPump, openBypass, [25, 'player breaks the bypass line', s => s.damage('bypass_hold', 1000)]],
  quiet,
  show: 5,
});

// The player goes for the breaker instead: each blow costs the least important rooms their power.
run('breaker hit for 25 hp at 3 s, 6 s and 9 s, then repaired at 14 s', 18, {
  at: [
    [3, 'breaker hit', s => s.damage('breaker', 25)],
    [6, 'breaker hit', s => s.damage('breaker', 25)],
    [9, 'breaker hit', s => s.damage('breaker', 25)],
    [14, 'breaker repaired', s => s.repair('breaker', 80)],
  ],
  quiet,
  show: 3,
});

// 4. Full recovery once the pump is repaired.
run('pump broken at 5 s, repaired in steps from 28 s', 50, {
  at: [
    breakPump,
    [28, 'repair +20 hp', s => s.repair('pump', 20)],
    [30, 'repair +20 hp', s => s.repair('pump', 20)],
    [32, 'repair +20 hp', s => s.repair('pump', 20)],
  ],
  quiet: ['robot_ready'],
});

// 5. The haulers stop: the fabricator works through its stock and starves; a late delivery wakes it.
{
  const fab = s => {
    const f = s.node('fabricator');
    return `fabricator scrap ${f.scrap.toFixed(0)}, ${f.building ? 'building ' + pc(f.progress) : 'idle'}${f.starved ? ' (starved)' : ''}`;
  };
  const { robots } = run('no scrap delivered; then 10 scrap at 40 s', 60, {
    every: 0,
    show: 5,
    line: fab,
    at: [[40, 'a hauler finally delivers 10 scrap', s => s.deliver('fabricator', 10)]],
  });
  console.log(`   robots built ${robots}`);
}

// 6. Gravity: throttle to 0, then 1.5; the shaft stays sideways while its device has power; then the device is switched off.
{
  const g = s => {
    const ship = s.room('cargo_hold'),
      shaft = s.room('shaft');
    return `throttle ${s.node('throttle').level}  ship strength ${ship.strength.toFixed(2)}  hold g ${vec(ship.gravity)}  shaft g ${vec(shaft.gravity)}`;
  };
  run('gravity: throttle 0 at 2 s, 1.5 at 8 s, gravity device off at 16 s, back on at 22 s', 28, {
    show: 1,
    line: g,
    quiet: ['robot_ready'],
    at: [
      [2, 'throttle to 0', s => s.set('throttle', 'level', 0)],
      [8, 'throttle to 1.5', s => s.set('throttle', 'level', 1.5)],
      [16, 'gravity device switched off', s => s.set('gravity_device', 'on', 0)],
      [22, 'gravity device back on', s => s.set('gravity_device', 'on', 1)],
    ],
  });
}

// 7. The other player's mirror: snapshot size, and a load gives the same picture.
{
  const { s } = run('snapshot during a cascade (pump broken, breaker hit and patched)', 20, {
    show: 0,
    quiet: [
      'robot_ready',
      'overheating',
      'throttled',
      'unpowered',
      'powered',
      'shed',
      'restored',
      'gravity_lost',
      'gravity_restored',
      'broken',
      'damaged',
      'patched',
    ],
    at: [
      breakPump,
      [6, 'breaker hit', s => s.damage('breaker', 60)],
      [8, 'breaker patched', s => s.patch('breaker', 0.6, 20)],
    ],
  });
  const snap = s.snapshot(),
    text = JSON.stringify(snap),
    copy = new Systems();
  copy.load(JSON.parse(text));
  // the largest difference between the two pictures, over every number in rooms and links
  const nums = o =>
      JSON.stringify([o.rooms(), o.links()])
        .match(/-?[\d.]+(e-?\d+)?/g)
        .map(Number),
    a = nums(s),
    b = nums(copy),
    worst = a.length === b.length ? Math.max(...a.map((v, i) => Math.abs(v - b[i]))) : Infinity;
  console.log(`   snapshot ${text.length} bytes: ${text}`);
  console.log(
    `   mirror after load: largest difference ${worst.toFixed(4)} (${worst < 0.01 ? 'fine' : 'TOO BIG'}); events from load: ${copy.events.length}`,
  );
  console.log('   links now:');
  for (const l of s.links())
    console.log(`     ${l.flow.padEnd(8)} ${l.from} -> ${l.to}  ${pc(l.amount)} of ${l.capacity}`);
}

// 8. Breaking in is hard. Hits in the weapons' own units (HARM in src/arms.js: swing 6, thrust 11, mallet 9, slam 12, bolt 1.7),
// at each weapon's pace, on one machine: when does its shield fall, and when does it break, if ever?
function siege(title, plan, seconds = 120) {
  const s = new Systems();
  let down = null,
    broken = null,
    stopped = 0,
    soaked = 0,
    dealt = 0,
    hits = 0;
  for (let k = 0; k <= seconds * HZ; k++) {
    const t = k / HZ;
    for (const p of plan) {
      const on = !p.pause || t % p.pause[0] < p.pause[0] - p.pause[1]; // [cycle, seconds off]: off to fight the guards
      if (on && t >= (p.from ?? 0) && t < (p.to ?? seconds) && k % Math.round(p.every * HZ) === 0) {
        s.damage(p.id, p.size);
        const h = s.lastHit;
        hits++;
        soaked += h.shield;
        dealt += h.dealt;
        if (h.armor || h.sealed) stopped++;
      }
    }
    s.step(1 / HZ);
    for (const e of s.events) {
      if (e.type === 'shield_down' && down === null) down = e.t;
      if (e.type === 'broken' && e.id === plan.at(-1).id && broken === null) broken = e.t;
    }
    s.events.length = 0;
  }
  const last = s.node(plan.at(-1).id);
  console.log(
    `${title.padEnd(58)} shield down ${down === null ? 'never' : down.toFixed(1) + ' s'}, ` +
      `${broken === null ? `not broken (health ${pc(last.health)})` : `broken at ${broken.toFixed(1)} s`}; ` +
      `${hits} hits, ${stopped} stopped by armour, ${soaked.toFixed(0)} soaked, ${dealt.toFixed(0)} dealt`,
  );
}
console.log('\n-- breaking in: one player hitting nonstop unless noted, for up to 120 s');
siege('reactor, slam (12) every second', [{ id: 'reactor', size: 12, every: 1 }]);
siege('pump, laser bolts (1.7, four a second)', [{ id: 'pump', size: 1.7, every: 0.25 }]);
siege('pump, sword swings (6, every 0.83 s)', [{ id: 'pump', size: 6, every: 0.83 }]);
siege('pump, sword thrusts (11, every 1.2 s)', [{ id: 'pump', size: 11, every: 1.2 }]);
siege('pump, mallet blows (9, every second)', [{ id: 'pump', size: 9, every: 1 }]);
siege('pump, mallet, 3 s off in every 8 to fight guards', [{ id: 'pump', size: 9, every: 1, pause: [8, 3] }]);
siege('pump, two players: mallet and thrusts', [
  { id: 'pump', size: 9, every: 1 },
  { id: 'pump', size: 11, every: 1.2 },
]);
siege('shield machine first (mallet, 0 to 12 s), then the pump', [
  { id: 'shield_reactor', size: 9, every: 1, to: 12 },
  { id: 'pump', size: 9, every: 1, from: 12 },
]);
siege('breaker, mallet', [{ id: 'breaker', size: 9, every: 1 }]);
siege('gravity device, mallet', [{ id: 'gravity_device', size: 9, every: 1 }]);
