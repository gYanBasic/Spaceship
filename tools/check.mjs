// node tools/check.mjs face rate ...   bundles and runs the named files from tools/checks (no graphics needed)
import { execFileSync } from 'node:child_process';
import { buildSync } from 'esbuild';
for (const n of process.argv.slice(2)) {
  console.log('== ' + n);
  const outfile = `tools/out/check-${n}.mjs`;
  buildSync({
    entryPoints: [`tools/checks/${n}.mjs`],
    bundle: true,
    format: 'esm',
    platform: 'node',
    outfile,
    logLevel: 'warning',
  });
  execFileSync('node', [outfile], { stdio: 'inherit' });
}
