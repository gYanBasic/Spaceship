// See tools/netplay.mjs.
import WebSocket from 'ws';
import { Mirror } from '../src/net.js';

const HOST = process.env.HOST || 'localhost:8080',
  nap = ms => new Promise(r => setTimeout(r, ms));
process.env.PAGE_URL = `http://${HOST}/`;
const { run, send, shot, close } = await import('./page.mjs');
await nap(1500);
const look = () =>
  run(`(() => { const s = __demo.sim; return s.ready ? { me: s.me, crew: s.crew.length, parts: s.parts.size, arm: s.arm,
    mode: s.F.mode, pos: [s.F.pos.x, s.F.pos.z].map(v => +v.toFixed(2)), robots: s.mobs.filter(z => z.alive).length,
    giant: Math.round(s.M.hp), story: [...document.querySelectorAll('#story li')].map(l => l.textContent) } : 'not yet' })()`);
console.log('page joined   ', JSON.stringify(await look()));

// ---- the bot: player 2, carries the gun, walks toward the giant and shoots it
const bot = new Mirror(),
  ws = new WebSocket(`ws://${HOST}`);
ws.binaryType = 'arraybuffer';
let msgs = 0,
  bytes = 0;
ws.on('message', (data, binary) => {
  if (!binary) return console.log('bot hears     ', String(data));
  msgs++;
  bytes += data.byteLength;
  bot.apply(data);
  bot.events.length = 0;
});
await new Promise(r => ws.on('open', r));
const say = o => ws.send(JSON.stringify(o));
await nap(500);
say({ t: 'cmd', k: 'equip', v: 'gun' });
const t0 = Date.now();
const steer = setInterval(() => {
  if (!bot.ready) return;
  const F = bot.F,
    M = bot.M,
    d = [M.pos.x - F.pos.x, 0, M.pos.z - F.pos.z],
    L = Math.hypot(d[0], d[2]),
    wish = L > 7 ? [d[0] / L, 0, d[2] / L] : [0, 0, 0],
    body = M.body && M.alive ? M.body.id : 0;
  say({
    t: 'in',
    wish,
    aim: [M.pos.x, 0.6, M.pos.z],
    at: [M.pos.x, 1.6, M.pos.z],
    on: body,
    mark: body,
    hover: body,
    rmb: false,
    lmb: true,
    held: false,
  });
}, 16);
const fire = setInterval(() => say({ t: 'press', k: 'attack', rmb: false }), 700);

// ---- the page's player: walk in with real keys, swing with the real mouse
const key = (type, code) => send('Input.dispatchKeyEvent', { type, code, key: code }),
  click = async () => {
    await send('Input.dispatchMouseEvent', {
      type: 'mousePressed',
      button: 'left',
      x: 800,
      y: 380,
      buttons: 1,
      clickCount: 1,
    });
    await nap(80);
    await send('Input.dispatchMouseEvent', {
      type: 'mouseReleased',
      button: 'left',
      x: 800,
      y: 380,
      buttons: 0,
      clickCount: 1,
    });
  };
await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 800, y: 380 });
await key('keyDown', 'KeyW');
await nap(900);
await key('keyUp', 'KeyW');
console.log('page walked   ', JSON.stringify(await look()));
for (let i = 0; i < 8; i++) {
  await click();
  await nap(450);
}
console.log('page swung    ', JSON.stringify(await look()));
await shot('net-page-1');
await nap(4000);
await shot('net-page-2');
const fps = await run(
  `new Promise(ok => { const t = []; let l = performance.now(); const f = n => { t.push(n - l); l = n; t.length < 90 ? requestAnimationFrame(f) : ok(t.sort((a, b) => a - b)[45]); }; requestAnimationFrame(f); })`,
);
console.log('page frame ms (median)', fps.toFixed(1));
console.log('page at end   ', JSON.stringify(await look()));
// ---- commands in a shared game: F (the host keeps each player's own stroke), T, R
const attackLabel = () => run(`document.querySelector('.skill[data-k=attack]').textContent`);
await key('keyDown', 'KeyF');
await key('keyUp', 'KeyF');
await nap(400);
console.log('page F        ', await attackLabel(), '| bot stroke', bot.crew[0].F.stroke, '/', bot.crew[1].F.stroke);
await key('keyDown', 'KeyT');
await key('keyUp', 'KeyT');
await nap(600);
console.log('page T        ', JSON.stringify(await look()));
const before = await run(`[...__demo.sim.parts].map(p => p.id).sort((a, b) => a - b)[0]`);
await key('keyDown', 'KeyR');
await key('keyUp', 'KeyR');
await nap(1500);
const after = await run(`[...__demo.sim.parts].map(p => p.id).sort((a, b) => a - b)[0]`);
console.log(
  'page R        ',
  `lowest part id ${before} -> ${after}`,
  JSON.stringify(await look()),
  '| bot arm',
  bot.crew[1].F.arm,
);
await shot('net-page-3');
const secs = (Date.now() - t0) / 1000;
console.log(
  `bot: player ${bot.me + 1}, arm ${bot.arm}, ${msgs} messages in ${secs.toFixed(1)} s, ${(bytes / secs / 1024).toFixed(1)} KB/s, parts ${bot.parts.size}, bolts now ${bot.bolts.length}, giant ${Math.round(bot.M.hp)}`,
);
clearInterval(steer);
clearInterval(fire);
ws.close();
close();
await nap(300);
process.exit(0);
