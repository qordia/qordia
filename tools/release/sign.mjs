// `node tools/release/sign.mjs <artifacts> <out>`: signs the release of the runtime that
// `runtime.mjs` built on each platform, whose artifacts are the folders `<artifacts>/runtime-*`, and
// writes into `<out>` each platform's npm package in `packages/` and what the release publishes in
// `mirror/v<version>/` (docs/adr/0021-releases-and-updates.md). The statement lists the versions in
// `withdrawn.json`, which every release since one was withdrawn lists again.
//
// It signs with the P-256 key in PKCS #8 PEM that `QORDIA_RELEASE_KEY` holds, and checks each
// package against `packages/cli/runtime-keys.json`, which the CLI and launcher of this commit trust,
// so that it refuses a key they do not. A run without it, as for a pull request, signs with a key
// made for the run instead, and checks against that; a tag's run never does. `bundle.mjs` bundles
// it for the release, as the CLI is built first.
import { createPrivateKey, generateKeyPairSync } from 'node:crypto';
import { mkdirSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

import * as cli from '../../packages/cli/dist/index.js';
import { untar } from '../runtime/programs.mjs';
import { releaseVersion, runtimeProgram } from './build.mjs';
import { keysOf, releaseRuntime, runtimeFiles } from './mirror.mjs';

const KEYS = 'packages/cli/runtime-keys.json';
const WITHDRAWN = 'tools/release/withdrawn.json';

const [artifacts, out, ...rest] = process.argv.slice(2);
if (artifacts === undefined || out === undefined || rest.length > 0) {
  console.error('Usage: node tools/release/sign.mjs <artifacts> <out>');
  process.exit(2);
}

const folder = resolve(out);
rmSync(folder, { recursive: true, force: true });
mkdirSync(folder, { recursive: true });
/** GitHub gives a secret it does not have as ''. */
const pem =
  process.env['QORDIA_RELEASE_KEY'] === '' ? undefined : process.env['QORDIA_RELEASE_KEY'];
if (pem === undefined && process.env['GITHUB_REF_TYPE'] === 'tag') {
  throw new Error('A tag is signed with QORDIA_RELEASE_KEY, which this run does not have');
}
const key =
  pem === undefined
    ? generateKeyPairSync('ec', { namedCurve: 'P-256' }).privateKey
    : createPrivateKey(pem);
const keys = pem === undefined ? keysOf(cli, key) : readFileSync(KEYS, 'utf8');
/** @type {unknown} */
const parsed = JSON.parse(keys);
if (/** @type {{ keys: unknown[] }} */ (parsed).keys.length === 0) {
  throw new Error(`${KEYS} holds no key: add the public half of QORDIA_RELEASE_KEY to it first`);
}
const signing = { cli, key, keys, folder };
if (pem === undefined)
  console.log('Signing with a key made for this run, which no CLI on npm trusts.');

/** @type {Partial<Record<import('./mirror.mjs').RuntimePlatform, { program: string, folder: string }>>} */
const built = {};
for (const artifact of readdirSync(resolve(artifacts)).filter((name) =>
  name.startsWith('runtime-'),
)) {
  const platform = /** @type {import('./mirror.mjs').RuntimePlatform} */ (
    artifact.slice('runtime-'.length)
  );
  const from = join(resolve(artifacts), artifact);
  const files = runtimeFiles(signing, platform);
  mkdirSync(dirname(files), { recursive: true });
  untar(join(from, `${artifact}.tgz`), dirname(files));
  built[platform] = { program: runtimeProgram(platform.split('-')[0] ?? ''), folder: files };
}
if (Object.keys(built).length === 0) throw new Error(`no runtime-* artifacts in ${artifacts}`);

const version = releaseVersion();
/** @type {unknown} */
const withdrawn = JSON.parse(readFileSync(WITHDRAWN, 'utf8'));
await releaseRuntime(signing, version, built, /** @type {string[]} */ (withdrawn));
rmSync(join(folder, 'staging'), { recursive: true, force: true });
console.log(`Signed the runtime ${version} for ${Object.keys(built).join(', ')}`);
