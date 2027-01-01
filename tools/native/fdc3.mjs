// `pnpm test:native`, its second part: the example blotter's `ViewChart` starts two programs that the user
// picks in the intent resolver, on the real runtime. One joins the desk with `@qordia/node`, gets the
// instrument with its metadata and returns a result. It loses its connection and is the same instance
// again, and once it ended, nobody joins with its secret. The other knows nothing of Qordia and starts with
// the ticker as an argument. A ticker that would be an option starts nothing. Windows only. See
// docs/native-apps.md.
import { deepEqual, equal, ok, rejects } from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { cpSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { auditFiles, logFiles, noneHas } from '../runtime/audit.mjs';
import { evaluate, openApp, page, poll, until } from '../runtime/devtools.mjs';
import { build, drive, forget, writeDesk } from '../runtime/launch.mjs';
import { installNode } from '../runtime/node.mjs';
import { Told, compile, endAll, native } from './programs.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/**
 * What `chart.mjs` says of a raise.
 * @typedef {{ id: { ticker: string }, from: string, timed: boolean, pid: number, joined: number,
 *   url: string, secret: string }} Charted
 */

const DIR = resolve('target/native-fdc3');
const DESK = join(DIR, 'desk');
const LOG = join(DIR, 'runtime.log');
const ID = 'native-fdc3-test';
const INSTRUMENT = 'fdc3.instrument';
const interop = { intents: { listensFor: { ViewChart: { contexts: [INSTRUMENT] } } } };

build();
rmSync(DIR, { recursive: true, force: true });
const program = installNode(join(DIR, 'program'), [
  'tools/native/chart.mjs',
  'tools/bridge/intruder.mjs',
]);
const tools = join(DESK, 'tools');
compile(join(tools, 'app.exe'));
const told = new Told(tools);
const contexts = { [INSTRUMENT]: ['/symbol', '{id.ticker}'] };
const manifest = {
  platform: { id: ID, name: 'Native FDC3 test', startWorkspace: 'all' },
  apps: [
    { appId: 'blotter', title: 'Blotter', type: 'web', details: { url: 'blotter/index.html' } },
    {
      ...native('chart', process.execPath, `"${join(program, 'chart.mjs')}"`, { fdc3: true }),
      interop,
    },
    { ...native('terminal', './tools/app.exe', '', { contexts }), interop },
  ],
  workspaces: [{ id: 'all', title: 'All', apps: [{ appId: 'blotter' }] }],
  modules: [{ source: '@qordia/dock' }, { source: '@qordia/intent-resolver' }],
};
const desk = writeDesk(DESK, manifest);
cpSync('examples/blotter', join(DESK, 'blotter'), { recursive: true });
forget(ID);
let pid = 0;
try {
  const secret = await drive(desk, LOG, async (port, runtime) => {
    pid = runtime;
    return check(port);
  });
  noneHas([LOG, ...logFiles(pid), ...auditFiles(pid)], secret, '/symbol', '/admin');
  console.log('The example blotter charts an instrument in programs on the computer.');
} finally {
  endAll(DIR);
  forget(ID);
}

/**
 * Charts from the blotter of the desk whose DevTools listen at `port`. Returns the chart's secret.
 * @param {number} port
 */
async function check(port) {
  const blotter = await openApp(port, 'app-blotter.');
  const resolver = await page(port, 'module-qordia-intent-resolver', 60_000);
  await until(blotter, `document.querySelector('#trades button') !== null`, 30_000);

  await pick(blotter, resolver, 'terminal');
  const [start] = await told.starts('/symbol');
  deepEqual(start?.said, { args: ['/symbol', 'AAPL'], folder: tools, bridge: false });
  await rejects(charted(blotter, '/admin', { appId: 'terminal' }), /IntentDeliveryFailed/);
  equal((await told.starts('/symbol')).length, 1, 'no program started for a ticker like an option');

  await pick(blotter, resolver, 'chart');
  const dock = await openApp(port, 'module-qordia-dock');
  await until(
    dock,
    `document.querySelector('[data-app="chart"] [aria-label="chart, open"]') !== null`,
    30_000,
  );
  return rejoins(blotter);
}

/**
 * The chart that runs is the same instance after its connection dropped, and its secret, which this
 * returns, ends with it.
 * @param {Page} blotter
 */
async function rejoins(blotter) {
  const [instance, ...others] = await charts(blotter);
  ok(instance, 'no chart runs');
  equal(others.length, 0);
  const { pid, url, secret, ...heard } = await charted(blotter, 'AAPL', instance);
  const first = { type: 'qordia.charted', id: { ticker: 'AAPL' }, from: 'blotter', timed: true };
  deepEqual(heard, { ...first, joined: 1 });
  await charted(blotter, 'DROP', instance);
  const again = async () => {
    const answer = await charted(blotter, 'MSFT', instance).catch(() => undefined);
    return answer?.joined === 2 ? answer : undefined;
  };
  const back = await poll(again, 30_000, 'the instance never came back');
  equal(back.pid, pid, 'the same program joined again');

  process.kill(pid);
  const gone = async () => (await charts(blotter)).length === 0 || undefined;
  await poll(gone, 30_000, 'the chart never ended');
  const env = { ...process.env, QORDIA_BRIDGE_URL: url, QORDIA_BRIDGE_SECRET: secret };
  const intruder = execFileSync(process.execPath, ['intruder.mjs'], { cwd: program, env });
  equal(intruder.toString().trim(), 'refused: QordiaError unauthenticated');
  return secret;
}

/**
 * Clicks the first trade's Chart button, as the user does, and picks `app` in the resolver.
 * @param {Page} blotter
 * @param {Page} resolver
 * @param {string} app
 */
async function pick(blotter, resolver, app) {
  await evaluate(blotter, `document.querySelector('#trades button').click()`);
  const choice = `[...document.querySelectorAll('.q-pick-list button')]
    .find(({ textContent }) => textContent.includes('${app}'))`;
  await until(resolver, `${choice} !== undefined`, 30_000);
  await evaluate(resolver, `${choice}.click()`);
  const status = `document.querySelector('#status').textContent === 'AAPL charted by ${app}'`;
  await until(blotter, status, 60_000);
}

/**
 * The instances of the chart on the desk.
 * @param {Page} blotter
 */
async function charts(blotter) {
  const found = await evaluate(blotter, `fdc3.findInstances({ appId: 'chart' })`);
  return /** @type {{ appId: string, instanceId: string }[]} */ (found);
}

/**
 * What `app` returns for `ViewChart` of `ticker`.
 * @param {Page} blotter
 * @param {string} ticker
 * @param {{ appId: string, instanceId?: string }} app
 */
async function charted(blotter, ticker, app) {
  const context = JSON.stringify({ type: INSTRUMENT, id: { ticker } });
  const raise = `fdc3.raiseIntent('ViewChart', ${context}, ${JSON.stringify(app)})
    .then((resolution) => resolution.getResult())`;
  return /** @type {Charted} */ (await evaluate(blotter, raise));
}
