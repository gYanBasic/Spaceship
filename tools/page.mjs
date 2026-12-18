// Opens the built page through this PC's shared shot service and hands back ways to drive it.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const EQ = createRequire(import.meta.url)('E:/ai3d/tools/edge_service/client.js');
mkdirSync('tools/out/shots', { recursive: true });
const pg = await EQ.page({ w: 1600, h: 900, timeout: +process.env.PAGE_MS || 240000 }),
  ws = new WebSocket(pg.ws),
  wait = new Map();
let id = 0;
await new Promise((ok, no) => {
  ws.onopen = ok;
  ws.onerror = no;
});
ws.onmessage = e => {
  const m = JSON.parse(e.data);
  if (m.id) {
    wait.get(m.id)(m);
    wait.delete(m.id);
  } else if (m.method === 'Runtime.exceptionThrown')
    console.log('PAGE ERROR', JSON.stringify(m.params.exceptionDetails).slice(0, 700));
  else if (m.method === 'Runtime.consoleAPICalled' && ['error', 'warning'].includes(m.params.type))
    console.log(
      m.params.type,
      m.params.args
        .map(a => a.value || a.description)
        .join(' ')
        .slice(0, 900),
    );
};
const send = (method, params = {}) =>
    new Promise(ok => {
      wait.set(++id, ok);
      ws.send(JSON.stringify({ id, method, params }));
    }),
  run = async x => {
    const r = (await send('Runtime.evaluate', { expression: x, awaitPromise: true, returnByValue: true })).result;
    if (r.exceptionDetails) console.log('EVAL', JSON.stringify(r.exceptionDetails).slice(0, 600));
    return r.result && r.result.value;
  };
await send('Runtime.enable');
await send('Page.enable');
await send('Emulation.setDeviceMetricsOverride', { width: 1600, height: 900, deviceScaleFactor: 1, mobile: false });
await send('Page.addScriptToEvaluateOnNewDocument', { source: 'window.__mute = true' }); // the test window is hidden: it must never be heard
await send('Page.navigate', { url: process.env.PAGE_URL || pathToFileURL('index.html').href }); // PAGE_URL: a page the host serves
for (let i = 0; i < 100 && !(await run("document.body && document.body.classList.contains('ready')")); i++)
  await new Promise(r => setTimeout(r, 200));
export { run, send };
export const shot = async name => {
  const r = await send('Page.captureScreenshot', { format: 'png' });
  writeFileSync(`tools/out/shots/${name}.png`, Buffer.from(r.result.data, 'base64'));
};
export const close = () => {
  ws.close();
  pg.release();
};
