// `node tools/release/pack.mjs <folder> [--build]`: packs into <folder> what a release would publish,
// from the runtime this computer built, first with `--build`, for `pnpm test:create` to install on a
// computer with only Node.js:
//   packages/  the tarballs of our packages that a new desk installs, and the runtime's package for
//              this platform, with the signed statement of its files;
//   mirror/    the release's files as `QORDIA_RUNTIME_MIRROR` serves them.
// It signs with a key made for this run alone, which only the CLI it packs trusts, and keeps no
// private key. M9's release pipeline signs with the real key instead.
import { mkdirSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

import { run, untar } from '../runtime/programs.mjs';
import { buildRuntime, releaseVersion } from './build.mjs';
import { packRuntime, testSigning } from './mirror.mjs';

const [out, ...flags] = process.argv.slice(2);
if (out === undefined || flags.some((flag) => flag !== '--build')) {
  console.error('Usage: node tools/release/pack.mjs <folder> [--build]');
  process.exit(2);
}

/** The packages that a new desk and its parts install, beside what they depend on. */
const ROOTS = [
  '@qordia/cli',
  'create-qordia',
  '@qordia/module',
  '@qordia/node',
  '@qordia/agent',
  '@qordia/copilot',
  '@qordia/testing',
];

const folder = resolve(out);
rmSync(folder, { recursive: true, force: true });
const packages = join(folder, 'packages');
mkdirSync(packages, { recursive: true });

if (flags.includes('--build')) buildRuntime();
// What the roots depend on, but not the runtime's packages, which only the runtime fills.
const ours = [...ROOTS.map((root) => `${root}...`), '!@qordia/runtime-*'];
/** @param {string} flag */
const select = (flag) => ours.flatMap((filter) => [flag, filter]);
// Building them needs their dev dependencies too, such as `@qordia/testing`, which the CLI's theme
// preview bundles, but packing takes only what a desk installs.
run('pnpm', [...select('--filter'), 'build'], '.');
const signing = await testSigning(folder);
const version = releaseVersion();

run('pnpm', [...select('--filter-prod'), 'pack', '--pack-destination', packages], '.');
// pnpm passes over a filter that names no package of the workspace.
for (const root of ROOTS) {
  const prefix = `${root.replace(/^@/, '').replace('/', '-')}-`;
  if (!readdirSync(packages).some((file) => file.startsWith(prefix))) {
    throw new Error(`${root} is not a package of this workspace`);
  }
}
trustOnly(join(packages, `qordia-cli-${version}.tgz`), signing.keys);
const platform = signing.cli.runtimePlatform(process.platform, process.arch);
await packRuntime(signing, platform, version);
console.log(`Packed ${String(readdirSync(packages).length)} packages, and the runtime ${version}`);
console.log(`for ${platform}, into ${folder}`);

/**
 * Repacks the CLI's tarball `file` so that it trusts only the key set `keys`.
 * @param {string} file
 * @param {string} keys
 */
function trustOnly(file, keys) {
  const unpacked = join(folder, 'cli');
  mkdirSync(unpacked, { recursive: true });
  untar(file, unpacked);
  const root = join(unpacked, 'package');
  writeFileSync(join(root, 'runtime-keys.json'), `${keys}\n`);
  rmSync(file);
  run('npm', ['pack', '--ignore-scripts', '--pack-destination', dirname(file)], root);
  rmSync(unpacked, { recursive: true, force: true });
}
