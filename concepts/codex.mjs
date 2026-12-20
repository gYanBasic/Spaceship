// Generate concept images through the Codex CLI's built-in image generation
// (the user's ChatGPT plan; no API key).
//   node concepts/codex.mjs                 all concepts not yet made
//   node concepts/codex.mjs plasma ring     only these      --force  remake
import { access, copyFile, mkdir, readdir, stat, writeFile } from 'node:fs/promises';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import os from 'node:os';
import path from 'node:path';
import { prompt } from './concepts.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));

const gen = path.join(os.homedir(), '.codex', 'generated_images');
const args = process.argv.slice(2);
const setName = args.includes('--set') ? args[args.indexOf('--set') + 1] : null;
const ids = args.filter((a, i) => !a.startsWith('--') && args[i - 1] !== '--set');
const mod = await import(setName ? `./${setName}.mjs` : './concepts.mjs');
const { concepts } = mod;
const promptOf = mod.prompt ?? prompt;
const out = path.join(here, 'out', setName ?? 'tech');
const force = args.includes('--force');

async function codexExe() {
  const base = path.join(os.homedir(), 'AppData', 'Local', 'OpenAI', 'Codex', 'bin');
  const dirs = await readdir(base);
  const found = [];
  for (const d of dirs) { const p = path.join(base, d, 'codex.exe'); try { found.push([(await stat(p)).mtimeMs, p]); } catch {} }
  if (!found.length) throw new Error('codex.exe not found under ' + base);
  return found.sort((a, b) => b[0] - a[0])[0][1];
}
const exe = await codexExe();

// Newest image Codex wrote after `since`, wherever it put it.
async function newest(since) {
  let best = null;
  const walk = async (d) => {
    for (const e of await readdir(d, { withFileTypes: true }).catch(() => [])) {
      const p = path.join(d, e.name);
      if (e.isDirectory()) await walk(p);
      else if (/\.(png|webp|jpe?g)$/i.test(e.name)) { const t = (await stat(p)).mtimeMs; if (t > since && (!best || t > best[0])) best = [t, p]; }
    }
  };
  await walk(gen);
  return best?.[1];
}

function run(text, log, refs = []) {
  return new Promise((resolve) => {
    const p = spawn(exe, ['exec', '--skip-git-repo-check', '--ephemeral', '-s', 'workspace-write', '-C', here, '-i', path.join(here, 'ref', 'robot.png'), ...refs.flatMap((r) => ['-i', path.join(here, r)]), '-'], { stdio: ['pipe', 'pipe', 'pipe'] });
    let buf = '';
    p.stdout.on('data', (d) => (buf += d)); p.stderr.on('data', (d) => (buf += d));
    p.on('close', async (code) => { await writeFile(log, buf); resolve(code); });
    p.stdin.end(text);
  });
}

async function make(c, n) {
  const name = `${String(n).padStart(2, '0')}-${c.id}`;
  const png = path.join(out, `${name}.png`);
  if (!force) { try { await access(png); console.log(`skip ${name} (exists)`); return true; } catch {} }
  const brief = promptOf(c);
  const text = `$imagegen Generate exactly ONE image from the brief below: landscape 3:2 (1536x1024), high quality. The first attached picture is the reference for the robots' design only.
Save the generated PNG as ${path.relative(here, png).replace(/\\/g, '/')} in the current directory. Do not write code, do not edit any other file, and do not generate more than one image.

${brief}`;
  const t0 = Date.now();
  const code = await run(text, path.join(out, `${name}.log`), c.refs);
  try { await access(png); } catch {
    const img = await newest(t0);
    if (img) await copyFile(img, png);
  }
  try { await access(png); } catch { console.log(`FAILED ${name} (codex exit ${code}); see out/${name}.log`); return false; }
  await writeFile(path.join(out, `${name}.json`), JSON.stringify({ via: 'codex imagegen', prompt: brief }, null, 2));
  console.log(`made ${name} in ${((Date.now() - t0) / 1000).toFixed(0)} s`);
  return true;
}

await mkdir(out, { recursive: true });
let fails = 0;
const todo = concepts.map((c, i) => [c, i + 1]).filter(([c]) => !ids.length || ids.includes(c.id));
for (let i = 0; i < todo.length; i += 3) {
  const ok = await Promise.all(todo.slice(i, i + 3).map(([c, n]) => make(c, n)));
  fails += ok.filter((x) => !x).length;
}
console.log(fails ? `${fails} failed` : 'all done');
process.exit(fails ? 1 : 0);
