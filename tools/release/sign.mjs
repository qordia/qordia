// `node tools/release/sign.mjs <artifacts> <out>`: signs the release of the runtime that
// `runtime.mjs` built on each platform, whose artifacts are the folders `<artifacts>/runtime-*`, and
// writes into `<out>` each platform's npm package in `packages/` and what the release publishes in
// `mirror/v<version>/` (docs/adr/0021-releases-and-updates.md). The statement lists the versions in
// `withdrawn.json`, which every release since one was withdrawn lists again.
//
// It signs with the release key in AWS KMS whose ARN `QORDIA_RELEASE_KMS_KEY` holds, or, while the
// key before it signs a last release, with the P-256 key in PKCS #8 PEM that `QORDIA_RELEASE_KEY`
// holds (docs/adr/0022-release-key.md). It checks each package against
// `packages/cli/runtime-keys.json`, which the CLI and launcher of this commit trust, so that it
// refuses a key they do not, and a tag unless that file holds the next key, which signs after it. A
// run with neither, as for a pull request, signs with a key made for the run instead, and checks
// against that; a tag's run never does. `bundle.mjs` bundles it for the release, as the CLI is
// built first.
import { mkdirSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

import * as cli from '@qordia/cli';
import { untar } from '../runtime/programs.mjs';
import { releaseVersion, runtimeProgram } from './build.mjs';
import { kmsSigner } from './kms.mjs';
import { checkNextKey, releaseRuntime, runtimeFiles, testSigning } from './mirror.mjs';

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
const tag = process.env['GITHUB_REF_TYPE'] === 'tag';
const signing = await signingOf(folder);
if (tag) checkNextKey(signing.keys, signing.signer.kid);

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

/**
 * What signs this run's release into `folder`.
 * @param {string} folder
 * @returns {Promise<import('./mirror.mjs').Signing>}
 */
async function signingOf(folder) {
  // GitHub gives a secret or variable that it does not have as ''.
  const pem = process.env['QORDIA_RELEASE_KEY'] ?? '';
  const kms = process.env['QORDIA_RELEASE_KMS_KEY'] ?? '';
  if (pem === '' && kms === '') {
    if (tag) {
      throw new Error('A tag is signed with QORDIA_RELEASE_KMS_KEY, which this run does not have');
    }
    console.log('Signing with a key made for this run, which no CLI on npm trusts.');
    return testSigning(folder);
  }
  const signer = pem === '' ? kmsSigner(kms) : cli.pemSigner(pem);
  return { cli, signer, keys: readFileSync(KEYS, 'utf8'), folder };
}
