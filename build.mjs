// Packs everything into one index.html that opens with a double-click.
import { build } from 'esbuild';
import { readFileSync, writeFileSync } from 'node:fs';
const r = await build({
  entryPoints: ['src/main.js'],
  bundle: true,
  minify: true,
  format: 'iife',
  write: false,
  target: 'es2022',
  logLevel: 'warning',
});
const js = r.outputFiles[0].text.replace(/<\/script/gi, '<\\/script');
writeFileSync(
  'index.html',
  readFileSync('src/page.html', 'utf8').replace('/*BUNDLE*/', () => js),
);
console.log('index.html', (js.length / 1e6).toFixed(1) + ' MB');
