// `pnpm test:launcher`: the acceptance of M9 and E7 for the launcher and updates
// (docs/adr/0021-releases-and-updates.md), on Windows, with the runtime built as two versions and
// released on a mirror on this computer, which `UpdateMirrorUrl` names, signed with a key made for
// this run, which only the debug builds started here trust:
// 1. A desk that pins the older version opens on it, fetched and verified first.
// 2. The runtime the launcher started fetches the newer version its channel offers, and records
//    `update.applied`.
// 3. A desk that pins the newer version runs beside the first.
// 4. A desk with no pin opens on the newer version, and, once it is rolled back, on the older.
// 5. A channel that offers the older version, below the newer one verified, is read, and nothing
//    is fetched.
// 6. A channel that offers a newer version whose folder holds the older one's signed release has
//    it refused, with `update.rejected`, and nothing kept.
// 7. With `UpdateMode` managed, a desk with no pin runs past its first look for an update, and
//    asks the mirror for nothing.
// With `--msi`, it then installs their MSIs too, as `msi.mjs` says, which changes the computer, so
// it does so only where `CI` is set.
import { deepEqual, equal } from 'node:assert/strict';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

import { DEBUG, LAUNCHER_BUILD, buildRuntime } from '../release/build.mjs';
import { packRuntime, testSigning } from '../release/mirror.mjs';
import { auditFiles, auditRecords } from '../runtime/audit.mjs';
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
/** The version of a release forged from the older one's files. */
const FORGED = '0.0.3';
const LAUNCHER = join(DEBUG.folder, 'qordia-launcher.exe');
/** How long the runtime may take to fetch an update: a minute after its desk is up, and the fetch. */
const UPDATES_IN = 4 * 60_000;
/** Past a runtime's first look for an update, a minute after its desk is up. */
const FIRST_LOOK = 90_000;
/** How an audit file holds a refused update. */
const REJECTED = '"type":"update.rejected"';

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
/** @type {Served | undefined} */
let served;
try {
  const signing = await releases();
  served = await serveFolder(folder);
  const mirror = `${served.url}mirror/`;
  /** @param {string} mode `UpdateMode`, as where the launcher is installed for the user. */
  const policy = (mode) =>
    testPolicy(folder, 'launcher', { UpdateMode: mode, UpdateMirrorUrl: mirror });
  const env = {
    ...process.env,
    QORDIA_TEST_RELEASE_KEYS: signing.keys,
    QORDIA_TEST_USER_FOLDER: user,
    ...policy('self'),
  };
  await check(env);
  await checkUpdates(env, served);
  // Rewrites the file that `env` names.
  policy('managed');
  await checkManaged(env, served);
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
  offer(NEWER);
  return signing;
}

/** @typedef {Awaited<ReturnType<typeof serveFolder>>} Served */

/**
 * Has the mirror's stable channel offer `version`.
 * @param {string} version
 */
function offer(version) {
  const channel = JSON.stringify({ channel: 'stable', version });
  writeFileSync(join(folder, 'mirror', 'stable.json'), channel);
}

/**
 * Opens the desk `manifest` through the launcher, run with `env`, and gives the version it runs on.
 * @param {string} manifest
 * @param {NodeJS.ProcessEnv} env
 */
async function open(manifest, env) {
  const log = join(folder, `${basename(dirname(manifest))}.log`);
  await launched(LAUNCHER, ['--manifest', manifest], env, log);
  return runsOn(manifest).version;
}

/**
 * The checks over the mirror, with the launcher run with `env`.
 * @param {NodeJS.ProcessEnv} env
 */
async function check(env) {
  equal(await open(desks.older, env), OLDER, 'a desk that pins a version opens on it');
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

  equal(await open(desks.newer, env), NEWER, 'a desk that pins the newer version opens on it');
  equal(runsOn(desks.older).version, OLDER, 'the first desk still runs');
  console.log(`3. Desks pinned to ${OLDER} and ${NEWER} run side by side.`);

  equal(await open(desks.free, env), NEWER, 'a desk with no pin opens on the newest');
  stopDesk(desks.free);
  const rolled = await launched(LAUNCHER, ['--rollback'], env, join(folder, 'rollback.log'));
  if (!rolled.includes(`Qordia ${NEWER} is rolled back`)) throw new Error(`rollback: ${rolled}`);
  equal(await open(desks.free, env), OLDER, 'a desk with no pin opens on the version before');
  stopDesk(desks.free);
  console.log(`4. A desk with no pin opens on ${NEWER}, and on ${OLDER} once it is rolled back.`);
}

/**
 * The checks of what is offered, with the launcher run with `env`, the mirror `served`, and the
 * desk with no pin on the older version, as rolled back.
 * @param {NodeJS.ProcessEnv} env
 * @param {Served} served
 */
async function checkUpdates(env, served) {
  await openWithOffer(OLDER, env, served);
  await poll(
    () => Promise.resolve(served.asked.includes('/mirror/stable.json') || undefined),
    UPDATES_IN,
    'a check',
    1_000,
  );
  // Had it been taken, it would be fetched as soon as the channel's file was read.
  await sleep(10_000);
  const fetched = served.asked.filter((path) => path.startsWith('/mirror/v'));
  deepEqual(fetched, [], `${OLDER} is offered, and nothing fetched`);
  stopDesk(desks.free);
  console.log(`5. A channel that offers ${OLDER}, below ${NEWER} verified, has nothing fetched.`);

  forge();
  await openWithOffer(FORGED, env, served);
  const [pid = 0] = running(desks.free).map((it) => it.pid);
  const recorded = () =>
    auditFiles(pid).some((file) => readFileSync(file, 'utf8').includes(REJECTED));
  await poll(() => Promise.resolve(recorded() || undefined), UPDATES_IN, 'a refusal', 1_000);
  const record = auditRecords(pid).find(({ type }) => type === 'update.rejected');
  deepEqual(record?.['update'], { from: OLDER, to: FORGED }, 'update.rejected');
  if (!String(record['reason']).includes(`signed as the runtime ${OLDER}`)) {
    throw new Error(`refused for another reason: ${JSON.stringify(record)}`);
  }
  equal(existsSync(join(user, 'runtimes', FORGED)), false, 'the forged release is not kept');
  stopDesk(desks.free);
  console.log(`6. ${FORGED}, which holds ${OLDER}'s signed release, is refused and not kept.`);
}

/**
 * With `UpdateMode` managed, the desk with no pin, opened through the launcher run with `env`, asks
 * the mirror `served` for nothing, past its runtime's first look for an update.
 * @param {NodeJS.ProcessEnv} env
 * @param {Served} served
 */
async function checkManaged(env, served) {
  await openWithOffer(NEWER, env, served);
  await sleep(FIRST_LOOK);
  equal(runsOn(desks.free).version, OLDER, 'the desk still runs');
  deepEqual(served.asked, [], 'what the mirror is asked for');
  stopDesk(desks.free);
  console.log('7. With UpdateMode managed, the mirror is asked for nothing.');
}

/**
 * Opens the desk with no pin, on the older version, with the mirror's channel offering `version`
 * and a check due, and empties what the mirror `served` was asked for.
 * @param {string} version
 * @param {NodeJS.ProcessEnv} env
 * @param {Served} served
 */
async function openWithOffer(version, env, served) {
  offer(version);
  rmSync(join(user, 'facts', 'checked', 'stable'), { force: true });
  served.asked.length = 0;
  equal(
    await open(desks.free, env),
    OLDER,
    'a desk with no pin opens on the version rolled back to',
  );
}

/** Puts the files of the older release on the mirror as those of the forged one. */
function forge() {
  const [version, from] = [FORGED, OLDER];
  const [source, forged] = [
    join(folder, 'mirror', `v${from}`),
    join(folder, 'mirror', `v${version}`),
  ];
  mkdirSync(forged);
  for (const file of readdirSync(source)) {
    copyFileSync(join(source, file), join(forged, file.replace(from, version)));
  }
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
