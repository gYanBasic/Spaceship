// Two players in a shared game, against a running host (node tools/host.mjs):
// a real page joins as one player, and a bot in this process joins as the other and fights. Screenshots go to tools/out/shots.
//   node tools/netplay.mjs            (host on localhost:8080)
// It bundles itself like the checks do, so it can use the page's own mirror.
import { buildSync } from 'esbuild';
if (!process.env.VC_NETPLAY_BUNDLED) {
  buildSync({
    entryPoints: ['tools/netplay-run.mjs'],
    bundle: true,
    format: 'esm',
    platform: 'node',
    outfile: 'tools/out/netplay.mjs',
    logLevel: 'warning',
    external: ['ws', 'node:*', 'E:/*'],
  });
  const { execFileSync } = await import('node:child_process');
  execFileSync('node', ['tools/out/netplay.mjs'], {
    stdio: 'inherit',
    env: { ...process.env, VC_NETPLAY_BUNDLED: '1' },
  });
}
