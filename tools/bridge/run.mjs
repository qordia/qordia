// `pnpm test:bridge`: installs `@qordia/node` with plain npm in an empty folder, as the author of a
// program does, then runs a desk on the real runtime with a window and an app of `type` `other`. The
// program joins the desk, broadcasts an instrument that the window hears, handles an intent that the
// window raises, and is refused state that its app may not use. A program with a secret that the desk
// never made is refused. The desk writes its bridge file and removes it as it ends, and the program
// hears it go. Windows only. See docs/node.md.
import { deepEqual, equal, ok } from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';

import { evaluate, openApp, poll } from '../runtime/devtools.mjs';
import { KEPT, build, ended, forget, testApp, writeDesk } from '../runtime/launch.mjs';
import { run, started } from '../runtime/programs.mjs';
import { logOff } from '../runtime/window.mjs';

const DIR = resolve('target/bridge');
const ID = 'bridge-test';
const FILE = join(KEPT, 'bridge', `${ID}.json`);
/** `@qordia/node` and the packages of ours it needs, which npm would fetch once they are published. */
const PACKAGES = ['node', 'protocol', 'sdk-fdc3', 'platform'];
const PRICES = {
  appId: 'prices',
  title: 'Prices',
  type: 'other',
  details: {},
  interop: { intents: { listensFor: { GetPrice: { contexts: ['fdc3.instrument'] } } } },
};
const INSTRUMENT = "{ type: 'fdc3.instrument', id: { ticker: 'MSFT' } }";

build();
rmSync(DIR, { recursive: true, force: true });
const folder = install(join(DIR, 'program'));
const manifest = {
  platform: { id: ID, name: 'Bridge test', startWorkspace: 'all' },
  apps: [testApp('chart'), PRICES],
  workspaces: [{ id: 'all', title: 'All', apps: [{ appId: 'chart' }] }],
  modules: [],
};
const desk = writeDesk(DIR, manifest);
forget(ID);
/** @type {Program | undefined} */
let prices;
try {
  const { code } = await ended(desk, join(DIR, 'desk.log'), async (port, pid) => {
    prices = await check(port, pid);
    await logOff(pid, () => Promise.resolve());
  });
  equal(code, 0, 'the desk ended as its user logged off');
  equal(existsSync(FILE), false, 'the bridge file went with the desk');
  await prices?.said('connection reconnecting');
  console.log(
    'A program installed with npm alone joined the desk, and was refused what it may not do.',
  );
} finally {
  prices?.child.kill();
  forget(ID);
}

/**
 * Checks the desk on the runtime `pid` whose DevTools listen at `port`, and returns the program of
 * the app `prices`, which still runs.
 * @param {number} port
 * @param {number} pid
 */
async function check(port, pid) {
  // A file that a desk left as it was stopped stays until this desk replaces it.
  const written = () => {
    const text = existsSync(FILE) ? readFileSync(FILE, 'utf8') : '{}';
    /** @type {unknown} */
    const parsed = JSON.parse(text);
    const file = /** @type {{ pid?: number, url: string, apps: Record<string, string> }} */ (
      parsed
    );
    return Promise.resolve(file.pid === pid ? file : undefined);
  };
  const bridge = await poll(written, 60_000, 'the desk wrote no bridge file of its own');
  ok(bridge.url.startsWith('ws://127.0.0.1:'), `the bridge listens at ${bridge.url}`);
  deepEqual(Object.keys(bridge.apps), ['prices']);
  const chart = await openApp(port, 'app-chart.');
  const listen = `fdc3.addContextListener('fdc3.instrument', (context) => { window.heard = context; })`;
  await evaluate(
    chart,
    `fdc3.joinUserChannel('fdc3.channel.1').then(() => ${listen}).then(() => 1)`,
  );

  const program = start('prices.mjs', {});
  await program.said('ready');
  ok(
    program.lines.includes('state refused: QordiaError permission_denied'),
    program.lines.join('\n'),
  );
  program.child.stdin?.write('MSFT\n');
  const heard = async () =>
    (await evaluate(chart, 'window.heard?.id?.ticker')) === 'MSFT' || undefined;
  await poll(heard, 30_000, 'the window heard no instrument from the program');
  const raised = `fdc3.raiseIntent('GetPrice', ${INSTRUMENT}).then((resolved) => resolved.getResult())`;
  deepEqual(await evaluate(chart, raised), {
    type: 'qordia.price',
    id: { ticker: 'MSFT' },
    value: 412,
  });

  const forged = {
    QORDIA_BRIDGE_URL: bridge.url,
    QORDIA_BRIDGE_SECRET: 'not a secret of the desk',
  };
  const intruder = start('intruder.mjs', forged);
  await once(intruder.child, 'close');
  deepEqual(intruder.lines, ['refused: QordiaError unauthenticated']);
  return program;
}

/**
 * @typedef {{ child: import('node:child_process').ChildProcess, lines: string[],
 *   said(line: string): Promise<true> }} Program
 */

/**
 * Starts the program `script` in the folder where npm installed `@qordia/node`, with `env`.
 * @param {string} script
 * @param {Record<string, string>} env
 * @returns {Program}
 */
function start(script, env) {
  const child = spawn(process.execPath, [script], {
    cwd: folder,
    env: { ...process.env, ...env },
    stdio: ['pipe', 'pipe', 'inherit'],
  });
  /** @type {string[]} */
  const lines = [];
  createInterface({ input: child.stdout }).on('line', (line) => lines.push(line));
  const heard = (/** @type {string} */ line) => () =>
    poll(
      () => Promise.resolve(lines.includes(line) || undefined),
      60_000,
      `${script} said no "${line}"`,
    );
  const said = async (/** @type {string} */ line) => {
    await started(child, script, heard(line), () => lines.join('\n'));
    return /** @type {const} */ (true);
  };
  return { child, lines, said };
}

/**
 * Packs `@qordia/node` and the packages it needs, and installs it with npm in `program`, with the
 * programs this test runs. Returns `program`.
 * @param {string} program
 */
function install(program) {
  run('pnpm', ['--filter', '@qordia/node...', 'build'], '.');
  const packs = join(DIR, 'packs');
  mkdirSync(packs, { recursive: true });
  mkdirSync(program, { recursive: true });
  run('pnpm', ['--filter', '@qordia/node...', 'pack', '--pack-destination', packs], '.');

  const tarball = (/** @type {string} */ name) =>
    `../packs/${readdirSync(packs).find((file) => file.startsWith(`qordia-${name}-`)) ?? name}`;
  // `overrides` stands in for the registry, so the program depends on `@qordia/node` alone.
  const ours = PACKAGES.slice(1).map(
    (name) => /** @type {[string, string]} */ ([`@qordia/${name}`, `file:${tarball(name)}`]),
  );
  const overrides = Object.fromEntries(ours);
  const project = { name: 'bridge-program', private: true, type: 'module', overrides };
  writeFileSync(join(program, 'package.json'), JSON.stringify(project, null, 2));
  run('npm', ['install', '--no-audit', '--no-fund', tarball('node')], program);
  for (const script of ['prices.mjs', 'intruder.mjs']) {
    copyFileSync(join('tools/bridge', script), join(program, script));
  }
  return program;
}
