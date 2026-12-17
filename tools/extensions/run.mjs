// `pnpm test:extensions`: installs extensions with plain npm beside a desk's manifest, as their users
// would: the templates in Node.js, Rust and .NET, the last two as the binary npm takes for this
// computer from the packages `qordia extension pack` writes. Then it runs the desk on the real
// runtime, which starts each extension: its program joins the desk as the extension and handles an
// intent that a window raises. A program ended from outside the desk starts again as a new
// process, until it fails too often and stays stopped, as the audit records. No secret reaches the
// runtime's log, its audit or the bridge file, and once the runtime is killed, its programs end
// too. Windows only. See docs/manifest.md#extensions.
import { deepEqual, equal, ok } from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

import { auditFiles, auditRecords } from '../runtime/audit.mjs';
import { evaluate, openApp, poll } from '../runtime/devtools.mjs';
import { KEPT, build, drive, forget, testApp, unwatch, writeDesk } from '../runtime/launch.mjs';
import { powershell } from '../runtime/programs.mjs';
import { installExtensions } from './install.mjs';

const DIR = resolve('target/extensions');
const DESK = join(DIR, 'desk');
const PACKS = join(DIR, 'packs');
const ID = 'extensions-test';
/** The program of the extension that tells this test its secret. */
const SPY = join(DESK, 'extensions', 'spy', 'spy.mjs');
const INSTRUMENT = "{ type: 'fdc3.instrument', id: { ticker: 'MSFT' } }";

build();
rmSync(DIR, { recursive: true, force: true });
const installed = installExtensions(DESK, PACKS);
// A prebuilt binary, which npm installed.
const [, pricer] = installed;
const all = [SPY, ...installed.map(({ program }) => program)];
const manifest = {
  platform: { id: ID, name: 'Extensions test', startWorkspace: 'all' },
  apps: [testApp('chart')],
  workspaces: [{ id: 'all', title: 'All', apps: [{ appId: 'chart' }] }],
  modules: [],
  extensions: [...installed.map(({ source }) => ({ source })), { source: './extensions/spy' }],
};
const desk = writeDesk(DESK, manifest);
forget(ID);
try {
  await drive(desk, join(DIR, 'desk.log'), check);
  // The runtime was killed, with no chance to end the programs it started.
  const gone = () => Promise.resolve(programs(...all).length === 0 || undefined);
  await poll(gone, 30_000, 'a program outlived the desk');
  console.log(
    'Extensions installed with npm alone ran on the desk, started again as they failed, and ended with it.',
  );
} finally {
  for (const pid of programs(...all)) process.kill(pid);
  forget(ID);
}

/**
 * Checks the desk on the runtime `pid` whose DevTools listen at `port`.
 * @param {number} port
 * @param {number} pid
 */
async function check(port, pid) {
  const chart = await openApp(port, 'app-chart.');
  for (const { id } of installed) await priced(chart, id);
  await supervised(chart, pid);
  const told = await spied();
  for (const file of [join(DIR, 'desk.log'), ...kept(pid)]) {
    ok(!readFileSync(file, 'utf8').includes(told), `${file} holds a secret`);
  }
  equal(programs(...all).length, all.length - 1, "each program runs but the pricer's");
  // Otherwise it starts the runtime again once the test kills it.
  equal(unwatch(pid), 1, 'nothing watched the runtime');
}

/**
 * Raises `GetPrice` at the extension `id` from the window `chart` until it answers.
 * @param {import('../runtime/devtools.mjs').Page} chart
 * @param {string} id
 */
async function priced(chart, id) {
  const raise = `fdc3.raiseIntent('GetPrice', ${INSTRUMENT}, { appId: '${id}' })
    .then((resolved) => resolved.getResult()).catch((error) => String(error))`;
  const answered = async () => {
    const result = /** @type {{ value?: number }} */ (await evaluate(chart, raise));
    return result.value === 412 ? result : undefined;
  };
  deepEqual(await poll(answered, 60_000, `${id} never answered`), {
    type: 'acme.price',
    id: { ticker: 'MSFT' },
    value: 412,
  });
}

/**
 * Ends the program of the Rust template from outside the desk until the desk gives up on it: it
 * starts again as a new process each time but the last, and handles intents. The runtime `pid`
 * records each.
 * @param {import('../runtime/devtools.mjs').Page} chart
 * @param {number} pid
 */
async function supervised(chart, pid) {
  let [program] = programs(pricer.program);
  for (let tries = 0; tries < 3; tries += 1) {
    ok(program !== undefined, 'the pricer runs');
    process.kill(program);
    const next = () => Promise.resolve(programs(pricer.program).find((it) => it !== program));
    program = await poll(next, 30_000, 'the desk did not start the pricer again');
    await priced(chart, pricer.id);
  }
  ok(program !== undefined, 'the pricer runs');
  process.kill(program);
  const records = () => {
    const kept = auditRecords(pid);
    return Promise.resolve(
      kept.some(({ type }) => type === 'extension.stopped') ? kept : undefined,
    );
  };
  const audited = await poll(records, 30_000, 'the desk did not give up on the pricer');
  const failed = audited.filter((record) => record.type === 'extension.failed');
  equal(failed.length, 4, JSON.stringify(failed));
  await sleep(5_000);
  deepEqual(programs(pricer.program), [], 'it stays stopped');
}

/** The secret the spy was given, once it joined the desk. */
async function spied() {
  const told = join(DESK, 'extensions', 'spy', 'told.txt');
  const heard = () => Promise.resolve(existsSync(told) ? readFileSync(told, 'utf8') : undefined);
  const secret = await poll(heard, 60_000, 'the spy never joined the desk');
  equal(secret.length, 43, 'the desk gave the spy a secret');
  return secret;
}

/**
 * The files of the runtime `pid` that a secret must not reach: its log files, its audit files and
 * the bridge file.
 * @param {number} pid
 */
function kept(pid) {
  const logs = join(KEPT, 'logs');
  const named = readdirSync(logs).filter((file) => file.includes(`-${String(pid)}-`));
  const bridge = join(KEPT, 'bridge', `${ID}.json`);
  return [
    ...named.map((file) => join(logs, file)),
    ...auditFiles(pid),
    ...(existsSync(bridge) ? [bridge] : []),
  ];
}

/**
 * The processes that run any of the `files`, other than the PowerShell that looks for them.
 * @param {string[]} files
 * @returns {number[]}
 */
function programs(...files) {
  const like = files.map((file) => `$_.CommandLine -like '*${file.replaceAll("'", "''")}*'`);
  const found = `Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and (${like.join(' -or ')}) }`;
  const out = powershell(`${found} | ForEach-Object { $_.ProcessId }`);
  return out.split(/\s+/).filter(Boolean).map(Number);
}
