// Build a board: one numbered card per concept with its picture and materials.
//   node concepts/board.mjs [--set <set>]
// A set in folders (engineering/storage/r07-ground: script concepts/<set>.mjs) gets its board inside its own
// folder, out/<set>/board.html; a flat set (eng, ship) gets concepts/board-<set>.html.
import { writeFile, readdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { section } from './concepts.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const setName = process.argv.includes('--set') ? process.argv[process.argv.indexOf('--set') + 1] : null;
const mod = await import(setName ? `./${setName}.mjs` : './concepts.mjs');
const { concepts } = mod;
const nested = !!setName?.includes('/');
const dir = path.join(here, 'out', setName ?? 'tech');
const sub = nested ? '.' : `out/${setName ?? 'tech'}`;
const title = mod.title ?? (nested ? setName.split('/').join(' / ') : setName === 'eng' ? 'Engineering pilot' : 'Ship technology concepts');
const about = mod.about ?? 'Each technology in its place in the ship, from the game camera, with the materials it is made of.';
const have = new Set(await readdir(dir).catch(() => []));
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
const list = (h, xs) => `<div class="tier"><b>${h}</b><ul>${xs.map((x) => `<li>${esc(x)}</li>`).join('')}</ul></div>`;

const cards = concepts.map((c, i) => {
  const n = i + 1, file = `${String(n).padStart(2, '0')}-${c.id}.png`;
  const img = have.has(file) ? `<a href="${sub}/${file}" target="_blank"><img src="${sub}/${file}" alt="${esc(c.title)}"></a>` : `<div class="none">not made yet</div>`;
  return `<section class="card" data-n="${n}">
  ${img}
  <div class="body">
    <h2><span class="n">#${n}</span> ${esc(c.title)}</h2>
    <p class="place">${esc(c.place)}</p>
    <p class="sect"><b>${esc(section(c.id, c.section).name)}</b>: ${esc(section(c.id, c.section).look)}</p>
    ${c.materials ? `<div class="mats">${list('Original', c.materials.original)}${list('Robots added', c.materials.adapted)}${list('Decay', c.materials.decay)}</div>` : `<p class="place">${esc(c.brief)}</p>`}
    <div class="vote"><button data-v="keep">Keep</button><button data-v="drop">Drop</button><input placeholder="note"></div>
  </div>
</section>`;
}).join('\n');

const boardFile = nested ? path.join(dir, 'board.html') : path.join(here, setName ? `board-${setName}.html` : 'board.html');
await writeFile(boardFile, `<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>${title}</title>
<style>
:root { color-scheme: dark; --bg:#16161b; --card:#202028; --line:#33333d; --text:#e6e4ee; --dim:#9a98a8; --keep:#5fbf7f; --drop:#d06060; }
body { margin:0; background:var(--bg); color:var(--text); font:15px/1.45 system-ui, sans-serif; }
header { padding:24px 32px 8px; } h1 { margin:0 0 6px; font-size:22px; } header p { margin:0; color:var(--dim); max-width:70ch; }
main { display:grid; grid-template-columns:repeat(auto-fill, minmax(560px, 1fr)); gap:20px; padding:20px 32px 40px; }
.card { background:var(--card); border:1px solid var(--line); border-radius:10px; overflow:hidden; }
.card.keep { border-color:var(--keep); } .card.drop { opacity:.45; }
.card img { display:block; width:100%; aspect-ratio:3/2; object-fit:cover; }
.none { aspect-ratio:3/2; display:grid; place-items:center; color:var(--dim); background:#1a1a20; }
.body { padding:14px 16px 16px; } h2 { margin:0 0 4px; font-size:18px; } .n { color:var(--dim); font-weight:500; }
.place { margin:0 0 6px; color:var(--dim); }
.sect { margin:0 0 10px; font-size:13px; color:var(--dim); } .sect b { color:var(--text); }
.mats { display:grid; grid-template-columns:1.3fr 1fr 1fr; gap:12px; font-size:13px; }
.tier b { font-size:12px; text-transform:uppercase; letter-spacing:.05em; color:var(--dim); } .tier ul { margin:4px 0 0; padding-left:16px; }
.vote { display:flex; gap:8px; margin-top:12px; } .vote button { padding:6px 14px; border-radius:6px; border:1px solid var(--line); background:#2a2a33; color:var(--text); cursor:pointer; }
.keep .vote [data-v=keep] { background:var(--keep); color:#111; } .drop .vote [data-v=drop] { background:var(--drop); color:#111; }
.vote input { flex:1; padding:6px 10px; border-radius:6px; border:1px solid var(--line); background:#1a1a20; color:var(--text); }
footer { padding:0 32px 40px; } textarea { width:100%; height:120px; background:#1a1a20; color:var(--text); border:1px solid var(--line); border-radius:6px; }
</style></head><body>
<header><h1>${esc(title)}</h1><p>${esc(about)} Mark each Keep or Drop and add a note; the summary at the bottom collects your marks to paste back.</p></header>
<main>
${cards}
</main>
<footer><b>Your marks</b> <button id="copy" style="margin-left:10px;padding:6px 14px;border-radius:6px;border:1px solid var(--line);background:#2a2a33;color:var(--text);cursor:pointer">Copy all marks</button><textarea id="out" readonly></textarea></footer>
<script>
const KEY = 'voxelclash-concepts${setName ? '-' + setName : ''}';
const st = JSON.parse(localStorage.getItem(KEY) || '{}');
const cards = [...document.querySelectorAll('.card')];
function sync() {
  localStorage.setItem(KEY, JSON.stringify(st));
  document.getElementById('out').value = cards.map(c => { const s = st[c.dataset.n] || {}; return s.v || s.note ? '#' + c.dataset.n + ' ' + (s.v || '-').toUpperCase() + (s.note ? ': ' + s.note : '') : ''; }).filter(Boolean).join('\\n');
}
for (const c of cards) {
  const s = st[c.dataset.n] ||= {};
  if (s.v) c.classList.add(s.v);
  const inp = c.querySelector('input'); inp.value = s.note || '';
  inp.oninput = () => { s.note = inp.value; sync(); };
  for (const b of c.querySelectorAll('button')) b.onclick = () => {
    s.v = s.v === b.dataset.v ? '' : b.dataset.v;
    c.classList.remove('keep', 'drop'); if (s.v) c.classList.add(s.v); sync();
  };
}
sync();
document.getElementById('copy').onclick = async (e) => { const t = document.getElementById('out'); try { await navigator.clipboard.writeText(t.value); } catch { t.select(); document.execCommand('copy'); } e.target.textContent = 'Copied'; setTimeout(() => e.target.textContent = 'Copy all marks', 1500); };
</script></body></html>
`);
console.log(`${path.relative(here, boardFile)}: ${concepts.length} cards, ${concepts.filter((c, i) => have.has(`${String(i + 1).padStart(2, '0')}-${c.id}.png`)).length} with pictures`);
