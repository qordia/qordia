// A release of the runtime, signed: each platform's npm package, and its files as
// `QORDIA_RUNTIME_MIRROR` serves them (docs/adr/0021-releases-and-updates.md). The release pipeline
// signs with Qordia's key, and the tests with one made for them.
import { generateKeyPairSync } from 'node:crypto';
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { npmPack } from '../runtime/node.mjs';
import { DEBUG, copyRuntime } from './build.mjs';

/** @typedef {typeof import('../../packages/cli/src/index')} Cli */
/** @typedef {import('../../packages/cli/src/index').RuntimePlatform} RuntimePlatform */

/**
 * What signs a release: the CLI that is built, which knows how, the private key, the key set its
 * packages are checked against, as `runtime-keys.json` holds keys, and the folder that gets
 * `staging/`, `packages/` and `mirror/`.
 * @typedef {{ cli: Cli, key: import('node:crypto').KeyObject, keys: string, folder: string }} Signing
 */

/**
 * What signs a test's release into `folder`: the CLI built in this checkout, and a key made for the
 * test, which only the key set it gives trusts.
 * @param {string} folder
 * @returns {Promise<Signing>}
 */
export async function testSigning(folder) {
  const loaded = /** @type {unknown} */ (
    await import(pathToFileURL(resolve('packages/cli/dist/index.js')).href)
  );
  const cli = /** @type {Cli} */ (loaded);
  const key = generateKeyPairSync('ec', { namedCurve: 'P-256' }).privateKey;
  return { cli, key, keys: keysOf(cli, key), folder };
}

/**
 * The key set that trusts only `key`.
 * @param {Cli} cli
 * @param {import('node:crypto').KeyObject} key
 */
export function keysOf(cli, key) {
  return JSON.stringify({ keys: [cli.publicJwk(key)] });
}

/**
 * The folder for the runtime's files of `platform`'s package, which {@link releaseRuntime} packs.
 * @param {Signing} signing
 * @param {RuntimePlatform} platform
 */
export function runtimeFiles({ cli, folder }, platform) {
  return join(folder, 'staging', platform, cli.RUNTIME_FOLDER);
}

/**
 * Packs the runtime of the debug build as the npm package of `platform` at `version`, as
 * {@link releaseRuntime} does.
 * @param {Signing} signing
 * @param {RuntimePlatform} platform
 * @param {string} version
 */
export async function packRuntime(signing, platform, version) {
  const files = runtimeFiles(signing, platform);
  mkdirSync(files, { recursive: true });
  const program = copyRuntime(DEBUG, files);
  await releaseRuntime(signing, version, { [platform]: { program, folder: files } });
}

/**
 * Releases the runtime `version`, whose files for each platform `built` has in a folder `runtime`
 * of its own: the statement of them all, signed as `signing` says, with the versions `withdrawn`;
 * each platform's npm package in `packages/`, checked first as the CLI checks it once npm installs
 * it; and what a release publishes in `mirror/v<version>/`.
 * @param {Signing} signing
 * @param {string} version
 * @param {Partial<Record<RuntimePlatform, import('../../packages/cli/src/index').BuiltRuntime>>} built
 * @param {string[]} [withdrawn]
 */
export async function releaseRuntime(signing, version, built, withdrawn = []) {
  const { cli, key, folder } = signing;
  const listed = cli.runtimeStatement(version, built, (await cli.runtimeLimits()).files);
  const statement = withdrawn.length > 0 ? { ...listed, withdrawn } : listed;
  const bytes = Buffer.from(`${JSON.stringify(statement, null, 2)}\n`);
  const jws = cli.signRuntime(key, version, bytes);
  const mirror = join(folder, 'mirror', `v${version}`);
  mkdirSync(mirror, { recursive: true });
  const name = cli.statementName(version);
  writeFileSync(join(mirror, name), bytes);
  writeFileSync(join(mirror, `${name}.jws`), jws);
  const packages = join(folder, 'packages');
  mkdirSync(packages, { recursive: true });
  for (const [platform, runtime] of Object.entries(built)) {
    const staging = dirname(runtime.folder);
    const json = readFileSync(join('packages', `runtime-${platform}`, 'package.json'), 'utf8');
    /** @type {unknown} */
    const parsed = JSON.parse(json);
    const manifest = /** @type {Record<string, unknown>} */ (parsed);
    writeFileSync(join(staging, 'package.json'), JSON.stringify({ ...manifest, version }, null, 2));
    writeFileSync(join(staging, cli.STATEMENT), bytes);
    writeFileSync(join(staging, cli.SIGNATURE), jws);
    await checkRuntime(signing, staging, /** @type {RuntimePlatform} */ (platform), version);
    const [packed] = npmPack([staging], packages);
    if (packed === undefined) throw new Error('npm packed nothing');
    cpSync(packed.tarball, join(mirror, basename(packed.tarball)));
    rmSync(staging, { recursive: true, force: true });
  }
}

/**
 * Fails unless the CLI, trusting the keys of `signing`, takes the runtime package in `staging` as
 * `version`'s for `platform`.
 * @param {Signing} signing
 * @param {string} staging
 * @param {RuntimePlatform} platform
 * @param {string} version
 */
async function checkRuntime(signing, staging, platform, version) {
  const cache = join(signing.folder, 'checked');
  const { keys } = signing;
  const mirror = 'https://mirror.invalid/';
  const say = () => undefined;
  await signing.cli.resolveRuntime({
    version,
    platform,
    cache,
    keys,
    mirror,
    installed: staging,
    say,
  });
  rmSync(cache, { recursive: true, force: true });
}
