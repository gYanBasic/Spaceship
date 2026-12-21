// Generate concept images with OpenAI's image model.
//   node concepts/gen.mjs                 all concepts not yet made
//   node concepts/gen.mjs plasma ring     only these
//   --force  remake   --no-ref  skip the robot reference   --quality low|medium|high
// The key comes from OPENAI_API_KEY, or from the Windows user environment (setx).
import { readFile, writeFile, mkdir, access } from 'node:fs/promises';
import { execSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { concepts, prompt } from './concepts.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const out = path.join(here, 'out', 'tech');
const args = process.argv.slice(2);
const flag = (f) => args.includes(f);
const opt = (f, d) => { const i = args.indexOf(f); return i >= 0 ? args[i + 1] : d; };
const ids = args.filter((a, i) => !a.startsWith('--') && !['--quality', '--size', '--model'].includes(args[i - 1]));
const quality = opt('--quality', 'high');
const size = opt('--size', '1536x1024');
const MODELS = [opt('--model'), process.env.CONCEPT_MODEL, 'gpt-image-2.6-sunburst', 'chatgpt-image-latest', 'gpt-image-2.5-sunburst', 'gpt-image-2'].filter(Boolean);

function key() {
  if (process.env.OPENAI_API_KEY) return process.env.OPENAI_API_KEY.trim();
  try {
    const r = execSync('reg query HKCU\\Environment /v OPENAI_API_KEY', { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
    const m = r.match(/OPENAI_API_KEY\s+REG_\w+\s+(\S+)/);
    if (m) return m[1];
  } catch {}
  console.error('No OPENAI_API_KEY: set it with  setx OPENAI_API_KEY "sk-..."  in a terminal.');
  process.exit(1);
}
const KEY = key();
const robot = flag('--no-ref') ? null : await readFile(path.join(here, 'ref', 'robot.png'));
let model = null; // the first model the API accepts, then kept

async function call(m, text) {
  if (robot) {
    const f = new FormData();
    f.append('model', m); f.append('prompt', text); f.append('size', size); f.append('quality', quality); f.append('n', '1');
    f.append('image[]', new Blob([robot], { type: 'image/png' }), 'robot.png');
    return fetch('https://api.openai.com/v1/images/edits', { method: 'POST', headers: { Authorization: `Bearer ${KEY}` }, body: f });
  }
  return fetch('https://api.openai.com/v1/images/generations', {
    method: 'POST', headers: { Authorization: `Bearer ${KEY}`, 'Content-Type': 'application/json' },
    body: JSON.stringify({ model: m, prompt: text, size, quality, n: 1 }),
  });
}

async function make(c, n) {
  const name = `${String(n).padStart(2, '0')}-${c.id}`;
  const png = path.join(out, `${name}.png`);
  if (!flag('--force')) { try { await access(png); console.log(`skip ${name} (exists)`); return; } catch {} }
  const text = prompt(c);
  for (const m of model ? [model] : MODELS) {
    const t0 = Date.now();
    const r = await call(m, text);
    const j = await r.json().catch(() => ({}));
    if (!r.ok) {
      const msg = j.error?.message ?? r.statusText;
      if (!model && /model/i.test(msg) && (r.status === 400 || r.status === 404)) { console.log(`  ${m} refused: ${msg}`); continue; }
      throw new Error(`${name}: ${r.status} ${msg}`);
    }
    model = m;
    await writeFile(png, Buffer.from(j.data[0].b64_json, 'base64'));
    await writeFile(path.join(out, `${name}.json`), JSON.stringify({ model: m, size, quality, ref: !!robot, prompt: text, revised: j.data[0].revised_prompt }, null, 2));
    console.log(`made ${name} with ${m} in ${((Date.now() - t0) / 1000).toFixed(0)} s`);
    return;
  }
  throw new Error('no model accepted the request');
}

await mkdir(out, { recursive: true });
const todo = concepts.map((c, i) => [c, i + 1]).filter(([c]) => !ids.length || ids.includes(c.id));
// The first one alone (it settles which model works), then three at a time.
const fails = [];
const run = (p) => p.catch((e) => { console.error(e.message); fails.push(e.message); });
if (todo.length) await run(make(...todo[0]));
for (let i = 1; i < todo.length; i += 3) await Promise.all(todo.slice(i, i + 3).map((t) => run(make(...t))));
console.log(fails.length ? `${fails.length} failed` : 'all done');
process.exit(fails.length ? 1 : 0);
