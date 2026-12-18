// The host itself (tools/host.mjs bundles and starts this). One fight, stepped at the simulation's own rate;
// every 4 steps each connected player gets the state, and only the part shapes they have not seen.
import http from 'node:http';
import { readFileSync } from 'node:fs';
import { WebSocketServer } from 'ws';
import { Sim, ready, DT } from '../src/sim.js';
import { Driver } from '../src/drive.js';
import { encodeState, readIntent, Seen } from '../src/net.js';
import { V3 } from '../src/math.js';

const PORT = +process.env.PORT || 8080,
  SLOTS = Math.max(1, +process.env.PLAYERS || 2),
  EVERY = 4, // steps between two messages: 120 / 4 = 30 a second
  FULL = 1 << 20; // a player this far behind on receiving gets no new message until they catch up

await ready();
const sim = new Sim({ players: SLOTS, mobs: 6, map: process.env.MAP || 'ship' }), // MAP=arena for the open disc
  slots = new Array(SLOTS).fill(null), // { ws, drive, intent, seen, events, sent, bytes }
  page = readFileSync('index.html', 'utf8').replace('<script', '<script>window.VC_NET = 1</script><script');

let byId = new Map(),
  n = 0;
const ids = () => (byId = new Map([...sim.parts].map(p => [p.id, p])));

// Do something as one player's fighter, then hand the names back.
const as = (i, fn) => {
  sim.bind(sim.crew[i]);
  fn(sim.crew[i].F);
  sim.bind(sim.crew[sim.me]);
};

function command(i, o) {
  if (o.k === 'equip' && ['sword', 'mallet', 'gun', 'mines'].includes(o.v)) as(i, () => sim.equip(o.v));
  if (o.k === 'stroke' && ['auto', 'across', 'down'].includes(o.v)) sim.crew[i].F.stroke = o.v;
  if (o.k === 'respawn') sim.respawnMonster();
  if (o.k === 'gravity' && Number.isFinite(+o.v)) sim.setGravity(Math.max(0, Math.min(1.5, +o.v)));
  if (o.k === 'foe') sim.cfg.foe = String(o.v);
  if (o.k === 'reset') {
    // everyone keeps their weapon and their way of swinging
    const kept = sim.crew.map(c => [c.F.arm, c.F.stroke]);
    sim.reset();
    sim.crew.forEach((c, j) => {
      as(j, F => {
        if (F.arm !== kept[j][0]) sim.equip(kept[j][0]);
        F.stroke = kept[j][1];
      });
    });
    for (const s of slots) if (s) s.drive = new Driver();
    ids();
  }
}

const server = http.createServer((req, res) => {
  if (req.url !== '/' && req.url !== '/index.html') return res.writeHead(404).end();
  res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' }).end(page);
});
const wss = new WebSocketServer({ server });
wss.on('connection', (ws, req) => {
  const i = slots.indexOf(null);
  if (i < 0) {
    ws.send(JSON.stringify({ say: `The game is full (${SLOTS} players)` }));
    return ws.close();
  }
  const me = (slots[i] = { ws, drive: new Driver(), intent: null, seen: new Seen(), events: [], bytes: 0, sent: 0 });
  console.log(`player ${i + 1} joined from ${req.socket.remoteAddress}`);
  ws.send(JSON.stringify({ say: `You are player ${i + 1}` }));
  ws.on('message', data => {
    let o;
    try {
      o = JSON.parse(data);
    } catch {
      return;
    }
    if (o.t === 'in') me.intent = readIntent(o, byId);
    if (o.t === 'press') as(i, () => me.drive.press(sim, String(o.k), !!o.rmb));
    if (o.t === 'cmd') command(i, o);
  });
  ws.on('close', () => {
    slots[i] = null;
    console.log(`player ${i + 1} left`);
    // the fighter stays where it is and stops: nobody steers it now
    as(i, F => sim.steer(new V3(), F.aim, false, false, null, null));
  });
});

// ---- the clock: steps at a fixed rate whatever the timer does, and waits while nobody plays
const stat = { steps: 0, ms: 0, worst: 0 };
let acc = 0,
  last = performance.now();
function loop() {
  const now = performance.now();
  acc = Math.min(acc + (now - last) / 1000, 0.25);
  last = now;
  if (!slots.some(Boolean)) acc = 0;
  while (acc >= DT) {
    acc -= DT;
    ids();
    slots.forEach((s, i) => s && s.intent && as(i, () => s.drive.steer(sim, s.intent)));
    const t = performance.now();
    sim.step();
    const ms = performance.now() - t;
    stat.steps++;
    stat.ms += ms;
    stat.worst = Math.max(stat.worst, ms);
    for (const s of slots) if (s) s.events.push(...sim.events);
    sim.events.length = 0;
    if (++n % EVERY) continue;
    slots.forEach((s, i) => {
      if (!s || s.ws.bufferedAmount > FULL) return;
      const buf = encodeState(sim, i, s.seen, s.events);
      s.events = [];
      s.ws.send(buf);
      s.bytes += buf.byteLength;
      s.sent++;
    });
  }
  setTimeout(loop, 1);
}
loop();
setInterval(() => {
  if (!stat.steps) return;
  const who = slots
    .map(
      (s, i) =>
        s && `p${i + 1} ${(s.bytes / 5 / 1024).toFixed(1)} KB/s (${(s.bytes / s.sent / 1024).toFixed(1)} KB each)`,
    )
    .filter(Boolean)
    .join(', ');
  console.log(
    `${(stat.steps / 5).toFixed(0)} steps/s, step ${(stat.ms / stat.steps).toFixed(2)} ms (worst ${stat.worst.toFixed(1)}), parts ${sim.parts.size} | ${who}`,
  );
  stat.steps = stat.ms = stat.worst = 0;
  for (const s of slots) if (s) s.bytes = s.sent = 0;
}, 5000);
server.listen(PORT, () => console.log(`VoxelClash host: http://localhost:${PORT}  (${SLOTS} players)`));
