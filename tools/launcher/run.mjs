// `pnpm test:launcher`: M9's acceptance for the launcher (docs/adr/0021-releases-and-updates.md),
// on Windows, with the runtime built as two versions and released on a mirror on this computer,
// signed with a key made for this run, which only the debug builds started here trust:
// 1. A desk that pins the older version opens on it, fetched and verified first.
// 2. The runtime the launcher started fetches the newer version its channel offers, and records
//    `update.applied`.
// 3. A desk that pins the newer version runs beside the first.
// 4. A desk with no pin opens on the newer version, and, once it is rolled back, on the older.
// With `--msi`, it then installs their MSIs too, as `msi.mjs` says, which changes the computer, so
// it does so only where `CI` is set.
import { equal } from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';

import { DEBUG, LAUNCHER_BUILD, buildRuntime } from '../release/build.mjs';
import { packRuntime, testSigning } from '../release/mirror.mjs';
import { auditRecords } from '../runtime/audit.mjs';
import {
  forget,
  stopDesk,
  testApp,
  testPolicy,
  webViewQuit,
  writeDesk,
} from '../runtime/launch.mjs';
import { run, serveFolder, stopAll } from '../runtime/programs.mjs';
import { poll } from '../runtime/devtools.mjs';
import { launched, running, runsOn } from './launching.mjs';
import { checkMsis } from './msi.mjs';

const VERSIONS = /** @type {const} */ (['0.0.1', '0.0.2']);
const [OLDER, NEWER] = VERSIONS;
const LAUNCHER = join(DEBUG.folder, 'qordia-launcher.exe');
/** How long the runtime may take to fetch an update: a minute after its desk is up, and the fetch. */
const UPDATES_IN = 4 * 60_000;

const flags = process.argv.slice(2);
if (process.platform !== 'win32' || flags.some((flag) => flag !== '--msi')) {
  console.error('Usage, on Windows, which WebView2 needs: node tools/launcher/run.mjs [--msi]');
  process.exit(2);
}
if (flags.includes('--msi') && process.env['CI'] !== 'true') {
  console.error('--msi installs Qordia for every user, so it runs only on CI, where CI=true.');
  process.exit(2);
}

const folder = mkdtempSync(join(tmpdir(), 'qordia-launcher-'));
const user = join(folder, 'user');
const desks = {
  older: desk('launcher-older', OLDER),
  newer: desk('launcher-newer', NEWER),
  free: desk('launcher-free'),
};
/** @type {{ url: string, stop: () => Promise<void> } | undefined} */
let served;
try {
  const signing = await releases();
  served = await serveFolder(folder);
  const env = {
    ...process.env,
    QORDIA_TEST_RELEASE_KEYS: signing.keys,
    QORDIA_RUNTIME_MIRROR: `${served.url}mirror/`,
    QORDIA_TEST_CHANNELS: `${served.url}channels/`,
    QORDIA_TEST_USER_FOLDER: user,
    // As where the launcher is installed for the user, which a runner's checkout is not.
    ...testPolicy(folder, 'launcher', { UpdateMode: 'self', UpdateChannel: 'stable' }),
  };
  await check(env);
  if (flags.includes('--msi')) {
    await checkMsis({ folder, versions: VERSIONS, launcher: LAUNCHER, env, desk: desks.free });
  }
  console.log('Every check of the launcher passed.');
} finally {
  // Leaves the runtime of a test version in `target/debug`, which each test builds over first.
  await stopAll([
    ...Object.values(desks).flatMap((manifest) => [
      async () => {
        stopDesk(manifest);
        await webViewQuit(manifest);
      },
      () => {
        forget(basename(dirname(manifest)));
      },
    ]),
    () => served?.stop(),
    () => {
      rmSync(folder, { recursive: true, force: true, maxRetries: 5 });
    },
  ]);
}

/**
 * Builds the runtime as each version and releases it on the mirror, with the channel offering the
 * newer, and builds the launcher. Gives what signed the releases.
 */
async function releases() {
  const signing = await testSigning(folder);
  const platform = signing.cli.runtimePlatform(process.platform, process.arch);
  for (const version of VERSIONS) {
    buildRuntime(versioned(version));
    await packRuntime(signing, platform, version);
  }
  run('cargo', ['build', ...LAUNCHER_BUILD], '.');
  mkdirSync(join(folder, 'channels'));
  const channel = JSON.stringify({ channel: 'stable', version: NEWER });
  writeFileSync(join(folder, 'channels', 'stable.json'), channel);
  return signing;
}

/**
 * The checks over the mirror, with the launcher run with `env`.
 * @param {NodeJS.ProcessEnv} env
 */
async function check(env) {
  /** @param {string} manifest */
  const open = async (manifest) => {
    const log = join(folder, `${basename(dirname(manifest))}.log`);
    await launched(LAUNCHER, ['--manifest', manifest], env, log);
    return runsOn(manifest).version;
  };
  equal(await open(desks.older), OLDER, 'a desk that pins a version opens on it');
  for (const fact of [`verified/${OLDER}`, `up/${OLDER}`]) {
    if (!existsSync(join(user, 'facts', fact))) throw new Error(`no fact ${fact}`);
  }
  console.log(`1. A desk that pins ${OLDER} opens on it, fetched and verified first.`);

  const fetched = join(user, 'runtimes', NEWER);
  await poll(
    () => Promise.resolve(existsSync(fetched) || undefined),
    UPDATES_IN,
    'an update',
    1_000,
  );
  const [pid] = running(desks.older).map(({ pid }) => pid);
  const updates = auditRecords(pid ?? 0).filter(({ type }) => type === 'update.applied');
  const applied = JSON.stringify(updates.map(({ update }) => update));
  equal(applied, JSON.stringify([{ from: OLDER, to: NEWER }]), 'update.applied');
  console.log(
    `2. The runtime ${OLDER} fetches ${NEWER}, which its channel offers, and records it.`,
  );

  equal(await open(desks.newer), NEWER, 'a desk that pins the newer version opens on it');
  equal(runsOn(desks.older).version, OLDER, 'the first desk still runs');
  console.log(`3. Desks pinned to ${OLDER} and ${NEWER} run side by side.`);

  equal(await open(desks.free), NEWER, 'a desk with no pin opens on the newest');
  stopDesk(desks.free);
  const rolled = await launched(LAUNCHER, ['--rollback'], env, join(folder, 'rollback.log'));
  if (!rolled.includes(`Qordia ${NEWER} is rolled back`)) throw new Error(`rollback: ${rolled}`);
  equal(await open(desks.free), OLDER, 'a desk with no pin opens on the version before');
  stopDesk(desks.free);
  console.log(`4. A desk with no pin opens on ${NEWER}, and on ${OLDER} once it is rolled back.`);
}

/**
 * The tauri build of the runtime at `version`.
 * @param {string} version
 */
function versioned(version) {
  const config = join(folder, `tauri-${version}.json`);
  writeFileSync(config, JSON.stringify({ version }));
  return { ...DEBUG, args: [...DEBUG.args, '--config', config] };
}

/**
 * Writes the desk `id`, of one app, pinned to `version` if any, and returns its manifest's path.
 * @param {string} id
 * @param {string} [version]
 */
function desk(id, version) {
  const dir = join(folder, id);
  mkdirSync(dir);
  const runtime = version === undefined ? {} : { runtime: { version } };
  const manifest = { platform: { id, name: id }, apps: [testApp('one')], ...runtime };
  return writeDesk(dir, manifest);
}
