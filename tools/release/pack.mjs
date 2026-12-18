// `node tools/release/pack.mjs <folder> [--build]`: packs into <folder> what a release would publish,
// from the runtime this computer built, first with `--build`, for `pnpm test:create` to install on a computer with only Node.js:
//   packages/  the tarballs of our packages that a new desk installs, and the runtime's package for
//              this platform, with the signed statement of its files;
//   mirror/    the release's files as `QORDIA_RUNTIME_MIRROR` serves them.
// It signs with a key made for this run alone, which only the CLI it packs trusts, and keeps no
// private key. M9's release pipeline signs with the real key instead.
import { generateKeyPairSync } from 'node:crypto';
import {
  chmodSync,
  cpSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { TARGET, buildRuntime } from '../runtime/launch.mjs';
import { npmPack } from '../runtime/node.mjs';
import { run, untar } from '../runtime/programs.mjs';

const [out, ...flags] = process.argv.slice(2);
if (out === undefined || flags.some((flag) => flag !== '--build')) {
  console.error('Usage: node tools/release/pack.mjs <folder> [--build]');
  process.exit(2);
}

/** The packages a new desk installs, beside what they depend on. */
const ROOTS = ['@qordia/cli', 'create-qordia', '@qordia/module', '@qordia/node'];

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
const built = pathToFileURL(resolve('packages/cli/dist/index.js')).href;
/** @type {unknown} */
const loaded = await import(built);
const cli = /** @type {typeof import('../../packages/cli/src/index')} */ (loaded);
/** @type {unknown} */
const cliManifest = JSON.parse(readFileSync('packages/cli/package.json', 'utf8'));
const { version } = /** @type {{ version: string }} */ (cliManifest);
const key = generateKeyPairSync('ec', { namedCurve: 'P-256' }).privateKey;

run('pnpm', [...select('--filter-prod'), 'pack', '--pack-destination', packages], '.');
// pnpm passes over a filter that names no package of the workspace.
for (const root of ROOTS) {
  const prefix = `${root.replace(/^@/, '').replace('/', '-')}-`;
  if (!readdirSync(packages).some((file) => file.startsWith(prefix))) {
    throw new Error(`${root} is not a package of this workspace`);
  }
}
trustOnly(join(packages, `qordia-cli-${version}.tgz`), cli.publicJwk(key));
const platform = cli.runtimePlatform(process.platform, process.arch);
await packRuntime(platform, version);
console.log(`Packed ${String(readdirSync(packages).length)} packages, and the runtime ${version}`);
console.log(`for ${platform}, into ${folder}`);

/**
 * Packs the runtime this computer built as the npm package of `platform`, with the statement of its
 * files signed by `key`, into `packages`, and copies what a release publishes into the mirror. The
 * package is checked first as the CLI checks it once npm installs it.
 * @param {import('../../packages/cli/src/index').RuntimePlatform} platform
 * @param {string} version
 */
async function packRuntime(platform, version) {
  const staging = join(folder, 'staging');
  const files = join(staging, 'runtime');
  mkdirSync(files, { recursive: true });
  cpSync(join('packages', `runtime-${platform}`, 'package.json'), join(staging, 'package.json'));
  const program = copyRuntime(files);
  const built = { [platform]: { program, folder: files } };
  const statement = cli.runtimeStatement(version, built, (await cli.runtimeLimits()).files);
  const bytes = Buffer.from(`${JSON.stringify(statement, null, 2)}\n`);
  const jws = cli.signRuntime(key, version, bytes);
  writeFileSync(join(staging, cli.STATEMENT), bytes);
  writeFileSync(join(staging, cli.SIGNATURE), jws);
  await checkRuntime(staging, platform, version);
  const [packed] = npmPack([staging], packages);
  if (packed === undefined) throw new Error('npm packed nothing');
  const mirror = join(folder, 'mirror', `v${version}`);
  mkdirSync(mirror, { recursive: true });
  const name = cli.statementName(version);
  cpSync(packed.tarball, join(mirror, basename(packed.tarball)));
  writeFileSync(join(mirror, name), bytes);
  writeFileSync(join(mirror, `${name}.jws`), jws);
  rmSync(staging, { recursive: true, force: true });
}

/**
 * Fails unless the CLI, trusting only `key`, takes the runtime package in `staging` as `version`'s.
 * @param {string} staging
 * @param {import('../../packages/cli/src/index').RuntimePlatform} platform
 * @param {string} version
 */
async function checkRuntime(staging, platform, version) {
  const cache = join(folder, 'checked');
  const keys = JSON.stringify({ keys: [cli.publicJwk(key)] });
  const mirror = 'https://mirror.invalid/';
  const say = () => undefined;
  await cli.resolveRuntime({ version, platform, cache, keys, mirror, installed: staging, say });
  rmSync(cache, { recursive: true, force: true });
}

/**
 * Copies the runtime `tauri build` made into the folder `files`, and returns the path of its program
 * there: on Windows the program and its modules beside it, on macOS its app.
 * @param {string} files
 */
function copyRuntime(files) {
  if (process.platform === 'darwin') {
    cpSync(join(TARGET, 'debug', 'bundle', 'macos', 'Qordia.app'), join(files, 'Qordia.app'), {
      recursive: true,
    });
    return 'Qordia.app/Contents/MacOS/qordia-shell';
  }
  const program = process.platform === 'win32' ? 'qordia-shell.exe' : 'qordia-shell';
  cpSync(join(TARGET, 'debug', program), join(files, program));
  cpSync(join(TARGET, 'debug', 'modules'), join(files, 'modules'), { recursive: true });
  chmodSync(join(files, program), 0o755);
  return program;
}

/**
 * Repacks the CLI's tarball `file` so that it trusts only the runtime key `jwk`.
 * @param {string} file
 * @param {Record<string, string>} jwk
 */
function trustOnly(file, jwk) {
  const unpacked = join(folder, 'cli');
  mkdirSync(unpacked, { recursive: true });
  untar(file, unpacked);
  const root = join(unpacked, 'package');
  writeFileSync(join(root, 'runtime-keys.json'), `${JSON.stringify({ keys: [jwk] }, null, 2)}\n`);
  rmSync(file);
  run('npm', ['pack', '--ignore-scripts', '--pack-destination', dirname(file)], root);
  rmSync(unpacked, { recursive: true, force: true });
}
