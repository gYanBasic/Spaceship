// The host of a shared game: runs the one real fight and sends it to each player's page.
//   node tools/host.mjs            (after: node build.mjs)   then open http://localhost:8080 in two windows, or http://<this PC>:8080 from another
//   PORT=9000 PLAYERS=3 node tools/host.mjs   (MAP=arena plays the open disc instead of the ship)
// It bundles itself on first start like the checks do, and runs the bundle.
import { buildSync } from 'esbuild';
import { fileURLToPath } from 'node:url';
if (!process.env.VC_HOST_BUNDLED) {
  const out = 'tools/out/host.mjs';
  buildSync({
    entryPoints: [fileURLToPath(import.meta.url).replace(/host\.mjs$/, 'host-run.mjs')],
    bundle: true,
    format: 'esm',
    platform: 'node',
    outfile: out,
    logLevel: 'warning',
    external: ['ws'],
  });
  const { execFileSync } = await import('node:child_process');
  execFileSync('node', [out], { stdio: 'inherit', env: { ...process.env, VC_HOST_BUNDLED: '1' } });
}
