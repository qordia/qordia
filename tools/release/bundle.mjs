// `node tools/release/bundle.mjs <out>`: bundles `sign.mjs`, with the built CLI it signs with and
// everything they import, into `<out>/dist/sign.mjs`, with the CLI's WebAssembly where the CLI finds
// it, in `<out>/wasm/`. The release's signing job runs it from a checkout with nothing installed, so
// that no dependency runs beside the key (docs/adr/0021-releases-and-updates.md).
import { cpSync, mkdirSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { build } from 'esbuild';

const [out, ...rest] = process.argv.slice(2);
if (out === undefined || rest.length > 0) {
  console.error('Usage: node tools/release/bundle.mjs <out>');
  process.exit(2);
}

const folder = resolve(out);
rmSync(folder, { recursive: true, force: true });
mkdirSync(join(folder, 'wasm'), { recursive: true });
await build({
  entryPoints: ['tools/release/sign.mjs'],
  outfile: join(folder, 'dist', 'sign.mjs'),
  bundle: true,
  platform: 'node',
  format: 'esm',
  target: 'node22',
  // ES modules first, as jsonc-parser's `main` is UMD, which loads its own files when it runs.
  mainFields: ['module', 'main'],
  // For the CommonJS packages bundled, which `require` Node's own modules.
  banner: {
    js: "import { createRequire } from 'node:module'; const require = createRequire(import.meta.url);",
  },
  logLevel: 'warning',
});
cpSync(join('packages', 'cli', 'wasm', 'cli_bg.wasm'), join(folder, 'wasm', 'cli_bg.wasm'));
console.log(`Bundled the signing of a release into ${folder}`);
