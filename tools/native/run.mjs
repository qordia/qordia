// `pnpm test:native`: a desk on the real runtime starts native apps, which know nothing of Qordia. Each
// gets the arguments that its manifest entry lists, to the letter, and nothing that a page gives. One that
// starts through a launcher runs until its last process ends. A program that needs an administrator, one
// that a link leads out of the desk's folder to, and one that only this user registered do not start. As
// the user quits the desk, a program with unsaved work runs on, and one that closes with the desk is asked
// to, and is ended if it does not. Then policy lets only a publisher's programs start, with the bridge off,
// and a desk from a URL start what policy lists. Windows only. See docs/native-apps.md.
import { deepEqual, equal, match, ok } from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
} from 'node:fs';
import { delimiter, join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

import { auditFiles, auditRecords, logFiles } from '../runtime/audit.mjs';
import { call, evaluate, invoke, openApp, poll, until } from '../runtime/devtools.mjs';
import {
  RUNTIME,
  build,
  drive,
  ended,
  forget,
  testApp,
  testPolicy,
  writeDesk,
} from '../runtime/launch.mjs';
import { serveFolder } from '../runtime/programs.mjs';
import { openTray, pickInTray } from '../runtime/window.mjs';
import {
  Told,
  changedNode,
  compile,
  endAll,
  isAdministrator,
  registerForUser,
  runs,
} from './programs.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

const DIR = resolve('target/native-apps');
const DESK = join(DIR, 'desk');
const LOG = join(DIR, 'runtime.log');
const ID = 'native-test';
/** What no command line takes as it is, written as a manifest writes it, and what the program is to get. */
const HARD = String.raw`"two words" "say \"hi\"" "C:\ends in\\" "" 東京 &calc|%PATH% "/title 東京${'\u3000'}"`;
const GETS = [
  'two words',
  'say "hi"',
  'C:\\ends in\\',
  '',
  '東京',
  '&calc|%PATH%',
  '/title 東京\u3000',
];
/** A program that only this user registered, and whose folder is on the PATH. */
const USERS = 'qordia-native-test.exe';
const PUBLISHER = 'publisher:OpenJS Foundation';
/** Has Node.js run for a minute, for a program that policy knows the publisher of. */
const WAITS = '-e "setTimeout(() => {}, 60000)"';
/**
 * The codes that the apps no desk starts are refused with, and what the reason says. What an
 * administrator's desk starts runs as one too, as on GitHub's runners.
 * @type {Record<string, [string, RegExp]>}
 */
const REFUSED = {
  ...(isAdministrator() ? {} : { admin: ['unavailable', /administrator/] }),
  linked: ['permission_denied', /out of the desk's folder/],
  users: ['not_found', /for all users/],
};

build();
rmSync(DIR, { recursive: true, force: true });
const tools = join(DESK, 'tools');
const program = join(tools, 'app', 'app.exe');
compile(program);
compile(
  join(tools, 'admin', 'admin.exe'),
  `/win32manifest:"${resolve('tools/native/administrator.manifest')}"`,
);
changedNode(join(tools, 'changed', 'node.exe'));
const outside = join(DIR, 'outside');
cpSync(program, join(outside, USERS));
symlinkSync(outside, join(tools, 'linked'), 'junction');
const spy = join(DESK, 'extensions', 'spy');
cpSync('tools/extensions/spy', spy, { recursive: true });
const told = new Told(join(tools, 'app'));

/**
 * The manifest entry of the native app `appId`, whose program is at `path`.
 * @param {string} appId
 * @param {string} path
 * @param {string} [args]
 * @param {object} [native]
 */
const native = (appId, path, args = '', native = {}) => ({
  appId,
  title: appId,
  type: 'native',
  details: { path, arguments: args },
  native,
});
const own = './tools/app/app.exe';
const manifest = {
  platform: { id: ID, name: 'Native test', startWorkspace: 'all' },
  apps: [
    { ...testApp('chart'), permissions: ['apps.launch'] },
    native('told', own, HARD),
    native('work', own, '/work /unsaved'),
    native('stub', own, '/stub', { instances: 'one' }),
    native('closes', own, '/closes', { closeWithDesk: true }),
    native('stays', own, '/stays /unsaved', { closeWithDesk: true }),
    native('admin', './tools/admin/admin.exe'),
    native('linked', `./tools/linked/${USERS}`),
    native('users', USERS),
    native('node', process.execPath, WAITS),
    native('changed', './tools/changed/node.exe', WAITS),
  ],
  workspaces: [{ id: 'all', title: 'All', apps: [{ appId: 'chart' }] }],
  modules: [{ source: '@qordia/dock' }],
  extensions: [{ source: './extensions/spy' }],
};
const desk = writeDesk(DESK, manifest);
forget(ID);
registerForUser(USERS, join(outside, USERS));
try {
  await quits();
  await byPublisher();
  await fromTheNetwork();
  console.log('Native apps start as their manifest and policy say, and outlive the desk.');
} finally {
  registerForUser(USERS);
  endAll(DIR);
  forget(ID);
}

/** Starts each app of a desk from a file, quits the desk, and checks which of them run on. */
async function quits() {
  let pid = 0;
  /** @type {Record<string, number>} */
  let pids = {};
  const path = [outside, process.env['PATH']].join(delimiter);
  const { code, took } = await ended(
    desk,
    LOG,
    async (port, runtime) => {
      pid = runtime;
      pids = await starts(port);
      await openTray(runtime);
      pickInTray(runtime, 'Quit');
    },
    { PATH: path },
  );
  equal(code, 0, 'the desk ended as its user quit it');
  ok(took >= 9_000 && took < 25_000, `the desk waited ${String(took)} ms for its apps`);
  const { work = 0, closes = 0, stays = 0 } = pids;
  ok(runs(work) && !told.wasAsked(work), 'unsaved work is left alone');
  ok(
    !runs(closes) && told.wasAsked(closes),
    'an app that closes with the desk was asked to, and did',
  );
  ok(!runs(stays) && told.wasAsked(stays), 'and one that did not was ended');
  process.kill(work);
  recorded(pid);
  console.log('A desk from a file starts its native apps, and leaves those with work running.');
}

/**
 * Starts the apps of the desk whose DevTools listen at `port`. Returns the process of each that is there
 * as the user quits.
 * @param {number} port
 */
async function starts(port) {
  const chart = await openApp(port, 'app-chart.');
  const dock = await openApp(port, 'module-qordia-dock');
  await until(dock, `document.querySelector('[data-app="told"]') !== null`, 30_000);
  await evaluate(dock, `document.querySelector('[data-app="told"] > .q-dock-tile').click()`);
  const [first] = await told.starts('two words');
  deepEqual(first?.said, { args: GETS, folder: join(tools, 'app'), bridge: false });
  // Nothing that a page adds reaches the program.
  const more = { appId: 'told', path: USERS, arguments: '/evil', details: { arguments: '/evil' } };
  await call(chart, 'launch_app', more);
  for (const { said } of await told.starts('two words', 2)) {
    deepEqual(said.args, GETS);
  }
  equal(await refusal(chart, 'told', { route: '/evil' }), 'invalid_input');
  match(
    String(await evaluate(chart, `fdc3.open({ appId: 'told' }).then(() => 'opened', String)`)),
    /AppNotFound/,
  );

  await lasts(chart);
  for (const [app, [code, reason]] of Object.entries(REFUSED)) {
    equal(await refusal(chart, app), code, app);
    match(await unavailable(chart, app), reason);
  }
  /** @type {Record<string, number>} */
  const pids = {};
  for (const app of ['work', 'closes', 'stays']) {
    await call(chart, 'launch_app', { appId: app });
    const [start] = await told.starts(`/${app}`);
    pids[app] = start?.pid ?? 0;
  }
  return pids;
}

/**
 * An app that starts through a launcher runs until the program that this started ends.
 * @param {Page} chart
 */
async function lasts(chart) {
  const open = async () => {
    const { instanceId } = /** @type {{ instanceId: string }} */ (
      await call(chart, 'launch_app', { appId: 'stub' })
    );
    return instanceId;
  };
  const instance = await open();
  const [second] = await told.starts('/started-by-stub');
  ok(second !== undefined);
  await sleep(2_000);
  equal(await open(), instance, 'it still runs, and is brought to the front');
  process.kill(second.pid);
  const again = async () => {
    const next = await open();
    return next === instance ? undefined : next;
  };
  await poll(again, 30_000, 'the app never ended');
  await told.starts('/started-by-stub', 2);
}

/**
 * The code that opening `app`, with `more`, is refused with, or `opened`.
 * @param {Page} chart
 * @param {string} app
 * @param {object} [more]
 */
async function refusal(chart, app, more = {}) {
  const launch = invoke('launch_app', { appId: app, ...more });
  const opening = `${launch}.then(() => 'opened', ({ code }) => code)`;
  return /** @type {string} */ (await evaluate(chart, opening));
}

/**
 * Why the desk says that `app` cannot start.
 * @param {Page} chart
 * @param {string} app
 */
async function unavailable(chart, app) {
  const apps = /** @type {{ appId: string, unavailable?: string }[]} */ (
    await call(chart, 'list_apps')
  );
  return apps.find(({ appId }) => appId === app)?.unavailable ?? 'it can start';
}

/**
 * The runtime `pid` recorded what started, what ended and what did not start, each with its program and
 * none with its arguments, which its log does not have either.
 * @param {number} pid
 */
function recorded(pid) {
  const records = auditRecords(pid);
  /** @param {string} type */
  const paths = (type) =>
    records.flatMap((record) => {
      const { path } = /** @type {{ path?: string }} */ (record['program'] ?? {});
      return record.type === type && path !== undefined ? [path] : [];
    });
  equal(paths('app.launched').filter((path) => path === program).length, 7);
  ok(paths('app.closed').includes(program));
  const refused = records.filter(({ type }) => type === 'app.rejected');
  deepEqual(
    refused.map(({ code }) => code),
    Object.values(REFUSED).map(([code]) => code),
  );
  for (const file of [LOG, ...logFiles(pid), ...auditFiles(pid)]) {
    const text = readFileSync(file, 'utf8');
    for (const secret of ['two words', '東京']) ok(!text.includes(secret), `${file} has arguments`);
  }
}

/** Policy lets the desk start what a publisher signed, as it was, and no extension. */
async function byPublisher() {
  const spied = join(spy, 'told.txt');
  rmSync(spied, { force: true });
  const policy = { BridgeEnabled: false, AllowedNativeApps: [PUBLISHER] };
  const env = testPolicy(DIR, 'publisher', policy);
  await drive(
    desk,
    LOG,
    async (port) => {
      const chart = await openApp(port, 'app-chart.');
      equal(await refusal(chart, 'node'), 'opened');
      for (const app of ['changed', 'told']) {
        equal(await refusal(chart, app), 'permission_denied');
        match(await unavailable(chart, app), /AllowedNativeApps.*no valid signature/);
      }
    },
    env,
  );
  equal(existsSync(spied), false, 'the extension did not start');
  checkedBy(env);
  console.log('With the bridge off, a publisher’s own programs start, and none that is changed.');
}

/**
 * The runtime tells `qordia doctor` the same of each app, with the policy of `env`, and opens no desk for it.
 * @param {Record<string, string>} env
 */
function checkedBy(env) {
  const args = ['--manifest', desk, '--check-apps'];
  const told = execFileSync(RUNTIME, args, { env: { ...process.env, ...env }, encoding: 'utf8' });
  /** @type {unknown} */
  const said = JSON.parse(told);
  const apps =
    /** @type {{ appId: string, title: string, path: string, unavailable?: string }[]} */ (said);
  const startable = apps.filter(({ unavailable }) => unavailable === undefined);
  deepEqual(startable, [
    { appId: 'node', title: 'node', path: realpathSync.native(process.execPath) },
  ]);
  equal(apps.length, manifest.apps.length - 1, 'each native app');
}

/**
 * The id that the runtime `pid` has for its desk, which for one from a URL names its origin too.
 * @param {number} pid
 */
function deskOf(pid) {
  const loaded = auditRecords(pid).find(({ type }) => type === 'manifest.loaded');
  return /** @type {{ desk: { id: string } }} */ (/** @type {unknown} */ (loaded)).desk.id;
}

/** A desk from a URL starts what policy lists, once policy also says which desks open. */
async function fromTheNetwork() {
  const web = join(DIR, 'web');
  mkdirSync(web);
  const apps = [...manifest.apps.slice(0, 1), native('work', program, '/network')];
  const shared = { ...manifest, apps, modules: [], extensions: [] };
  const file = writeDesk(web, shared);
  const { url, stop } = await serveFolder(web);
  const from = { url: `${url}qordia.json`, file };
  /** What the runtime named its files for the desk, once it has run. */
  let named = '';
  /**
   * @param {string} name
   * @param {object} policy
   * @param {string} code
   */
  const opens = async (name, policy, code) => {
    await drive(
      from,
      LOG,
      async (port, pid) => {
        const chart = await openApp(port, `${url}chart/`);
        named = deskOf(pid);
        equal(await refusal(chart, 'work'), code, name);
      },
      testPolicy(DIR, name, policy),
    );
  };
  const listed = { AllowedNativeApps: [program] };
  try {
    await opens('nothing', {}, 'permission_denied');
    await opens('listed', listed, 'permission_denied');
    await opens('trusted', { ...listed, AllowedManifestUrls: [url] }, 'opened');
  } finally {
    await stop();
    if (named !== '') forget(named);
  }
  await told.starts('/network');
  console.log('A desk from a URL starts only what policy lists, where policy trusts the desk.');
}
