// `pnpm test:bridge`: installs `@qordia/node` with plain npm in an empty folder, as the author of a
// program does, then runs a desk on the real runtime with a window and an app of `type` `other`. The
// program joins the desk, broadcasts an instrument that the window hears, handles an intent that the
// window raises, and is refused state that its app may not use. A program with a secret that the desk
// never made is refused. The desk writes its bridge file and removes it as it ends, and the program
// hears it go. Then a desk runs headless: it opens no window and starts no webview, and its programs
// and its extension broadcast to each other and price for each other, and are refused a window. A
// desk whose users sign in does not start headless. Windows only. See docs/node.md and
// docs/bridge.md.
import { deepEqual, equal, ok } from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';

import { evaluate, openApp, poll } from '../runtime/devtools.mjs';
import {
  KEPT,
  build,
  drive,
  ended,
  forget,
  testApp,
  webViewProcesses,
  writeDesk,
} from '../runtime/launch.mjs';
import { npmInstall, packNode } from '../runtime/node.mjs';
import { powershell, started } from '../runtime/programs.mjs';
import { logOff } from '../runtime/window.mjs';

const DIR = resolve('target/bridge');
const ID = 'bridge-test';
const FILE = join(KEPT, 'bridge', `${ID}.json`);
const HEADLESS = 'bridge-headless';
const QUOTES = { appId: 'quotes', title: 'Quotes', type: 'other', details: {} };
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
await runHeadless();
await refuseSignIn();
console.log('A desk without windows ran its programs and its extension, and opened no window.');

/**
 * Checks the desk on the runtime `pid` whose DevTools listen at `port`, and returns the program of
 * the app `prices`, which still runs.
 * @param {number} port
 * @param {number} pid
 */
async function check(port, pid) {
  const bridge = await bridgeFile(FILE, pid);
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
 * The bridge `file` of the runtime `pid`, once it has written it. A file that a desk left as it was
 * stopped stays until this desk replaces it.
 * @param {string} file
 * @param {number} pid
 */
function bridgeFile(file, pid) {
  const written = () => {
    const text = existsSync(file) ? readFileSync(file, 'utf8') : '{}';
    /** @type {unknown} */
    const parsed = JSON.parse(text);
    const bridge = /** @type {{ pid?: number, url: string, apps: Record<string, string> }} */ (
      parsed
    );
    return Promise.resolve(bridge.pid === pid ? bridge : undefined);
  };
  return poll(written, 60_000, 'the desk wrote no bridge file of its own');
}

/**
 * Runs a headless desk, in the folder where npm installed `@qordia/node`, with the programs of
 * `prices` and `quotes` and the extension of the Node.js template. Then ends it, as a script does.
 */
async function runHeadless() {
  const pricer = join(folder, 'pricer');
  mkdirSync(pricer, { recursive: true });
  for (const file of ['qordia-module.json', 'main.js']) {
    copyFileSync(join('templates/extension-node', file), join(pricer, file));
  }
  const manifest = {
    platform: { id: HEADLESS, name: 'Headless test' },
    apps: [testApp('chart'), PRICES, QUOTES],
    extensions: [{ source: './pricer' }],
    modules: [],
  };
  const desk = writeDesk(folder, manifest);
  forget(HEADLESS);
  /** @type {Program[]} */
  const programs = [];
  const check = (/** @type {number} */ _port, /** @type {number} */ pid) =>
    checkHeadless(pid, programs);
  try {
    await drive(desk, join(DIR, 'headless.log'), check, {}, ['--headless']);
  } finally {
    for (const program of programs) {
      program.child.kill();
    }
    forget(HEADLESS);
  }
}

/**
 * Checks the headless desk of the runtime `pid`, adding the programs it starts to `programs`.
 * @param {number} pid
 * @param {Program[]} programs
 */
async function checkHeadless(pid, programs) {
  await bridgeFile(join(KEPT, 'bridge', `${HEADLESS}.json`), pid);
  const prices = start('prices.mjs', {});
  programs.push(prices);
  await prices.said('ready');
  const quotes = start('quotes.mjs', {});
  programs.push(quotes);
  await quotes.said('ready');
  deepEqual(quotes.lines, [
    'prices: {"id":{"ticker":"MSFT"},"type":"qordia.price","value":412}',
    'acme.pricer: {"id":{"ticker":"MSFT"},"type":"acme.price","value":412}',
    'chart refused: ErrorOnLaunch',
    'ready',
  ]);
  prices.child.stdin?.write('MSFT\n');
  await quotes.said('heard MSFT');
  // Each window of a desk is a webview, its splash and sign-in page too.
  equal(powershell(`@(${webViewProcesses(HEADLESS)}).Count`).trim(), '0', 'no webview started');
}

/** Checks that a desk whose users sign in does not start headless, and says why. */
async function refuseSignIn() {
  const manifest = {
    platform: { id: `${HEADLESS}-sign-in`, name: 'Signing in' },
    auth: { issuer: 'https://login.acme.example', clientId: 'desk' },
    apps: [PRICES],
  };
  const desk = writeDesk(join(DIR, 'sign-in'), manifest);
  const log = join(DIR, 'sign-in.log');
  const { code } = await ended(desk, log, () => Promise.resolve(), {}, ['--headless']);
  equal(code, 1, 'the desk did not start');
  const said = 'qordia: this desk cannot run headless: its users sign in';
  ok(readFileSync(log, 'utf8').includes(said), `${log} says why`);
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
  // So the program depends on `@qordia/node` alone.
  const { '@qordia/node': node = '', ...ours } = packNode(join(DIR, 'packs'));
  npmInstall(program, [node], ours);
  for (const script of ['prices.mjs', 'intruder.mjs', 'quotes.mjs']) {
    copyFileSync(join('tools/bridge', script), join(program, script));
  }
  return program;
}
