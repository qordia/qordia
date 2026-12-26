// `pnpm test:resilience`: makes the pages of the real runtime fail, and checks that each comes back.
// A page that crashes loads again in its window, on its channel and with its state. So does every
// page once their processes are killed, and, in a window made again, once WebView2's browser process
// is, whose own menu still changes its channel. A page that fails a fourth time gives way to one that
// says so, whose link loads the app again. The runtime asks about an app that hangs, and loads it again
// if the user says so. Each failure is in the audit file. Windows only for now. See docs/resilience.md.
import { deepEqual, equal, notEqual, ok } from 'node:assert/strict';
import { mkdirSync } from 'node:fs';

import { problems } from '../accessibility/axe.mjs';
import { auditFiles, auditRecords } from '../runtime/audit.mjs';
import {
  call,
  crash,
  evaluate,
  info,
  openApp,
  page,
  pages,
  poll,
  until,
} from '../runtime/devtools.mjs';
import {
  BROWSER,
  build,
  drive,
  forget,
  startingDesk,
  webViewProcesses,
  writeDesk,
} from '../runtime/launch.mjs';
import { powershell } from '../runtime/programs.mjs';
import { answer, click, pickChannel, show, windowIs } from '../runtime/window.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

const DIR = 'target/resilience';
const ID = 'resilience-test';
const APPS = ['blotter', 'chart', 'news'];
const CHANNEL = 'fdc3.channel.1';
const BLOTTER = 'app-blotter.localhost';
const CHART = 'app-chart.localhost';
const NEWS = 'app-news.localhost';
/** A module of Qordia's own, which a desk that lists none runs. */
const DOCK = 'module-qordia-dock.localhost';
/** The process that runs WebView2's others has no type, and one that runs pages this one. */
const RENDERERS = "$_.CommandLine -like '*--type=renderer*'";

build();
forget(ID);
mkdirSync(DIR, { recursive: true });
const desk = writeDesk(DIR, startingDesk(ID, 'Resilience test', APPS));
try {
  await drive(desk, `${DIR}/runtime.log`, async (port, pid) => {
    const before = await setUp(port);
    await reload(port, before);
    await kill(port, RENDERERS, before);
    await remake(port, pid, before);
    await repick(port, pid);
    await stop(port);
    // It had its tries, so it stops at once.
    await stop(port);
    await hang(port, pid);
    audited(pid);
  });
} finally {
  forget(ID);
}
console.log('Resilience: all checks passed.');

/**
 * Puts the blotter on a channel, with state to keep, and returns what must not change.
 * @param {number} port
 */
async function setUp(port) {
  const opening = [BLOTTER, CHART, NEWS].map((part) => openApp(port, part));
  const [blotter] = /** @type {[Page]} */ (await Promise.all(opening));
  await page(port, DOCK, 60_000);
  await evaluate(blotter, `fdc3.joinUserChannel('${CHANNEL}')`);
  await call(blotter, 'save_app_state', { state: { row: 7 } });
  return info(blotter);
}

/**
 * The blotter's page crashes.
 * @param {number} port
 * @param {import('../runtime/devtools.mjs').WindowInfo} before
 */
async function reload(port, before) {
  const [blotter] = await mark(port, [BLOTTER]);
  await crash(/** @type {Page} */ (blotter));
  await asBefore(await back(port, BLOTTER), before);
  console.log('A page that crashed loaded again.');
}

/**
 * Kills the desk's WebView2 processes that `which` names: every page comes back.
 * @param {number} port
 * @param {string} which
 * @param {import('../runtime/devtools.mjs').WindowInfo} before
 */
async function kill(port, which, before) {
  const all = [BLOTTER, CHART, NEWS, DOCK];
  await mark(port, all);
  const killed = powershell(
    `${webViewProcesses(ID)} | Where-Object { ${which} } |
       ForEach-Object { Stop-Process -Force -Id $_.ProcessId; $_.ProcessId }`,
  );
  notEqual(killed.trim(), '', 'no process was there to kill');
  const [blotter] = await Promise.all(all.map((part) => back(port, part)));
  await asBefore(/** @type {Page} */ (blotter), before);
  console.log(`Every page came back after process ${killed.trim().replace(/\s+/g, ', ')} ended.`);
}

/**
 * The browser process ends with the chart maximised and another window minimised, and each is made
 * again so.
 * @param {number} port
 * @param {number} pid
 * @param {import('../runtime/devtools.mjs').WindowInfo} before
 */
async function remake(port, pid, before) {
  await show(pid, 'chart', 'maximised');
  await show(pid, 'news', 'minimised');
  await kill(port, BROWSER, before);
  await windowIs(pid, 'chart', 'maximised');
  await windowIs(pid, 'news', 'minimised');
}

/**
 * The user puts the blotter, whose window was made again, on another channel in the window's own menu,
 * and back.
 * @param {number} port
 * @param {number} pid
 */
async function repick(port, pid) {
  const blotter = await page(port, BLOTTER, 30_000);
  const isOn = (/** @type {string} */ id) =>
    `fdc3.getCurrentChannel().then((it) => it?.id === '${id}')`;
  await pickChannel(pid, 'blotter', 'Channel 2');
  await until(blotter, isOn('fdc3.channel.2'), 10_000);
  await pickChannel(pid, 'blotter', 'Channel 1');
  await until(blotter, isOn(CHANNEL), 10_000);
  console.log('The menu of a window made again changed its channel.');
}

/**
 * The blotter's page crashes once it has had its tries, and its window says that the app stopped, until
 * the user loads it again.
 * @param {number} port
 */
async function stop(port) {
  const [blotter] = await mark(port, [BLOTTER]);
  await crash(/** @type {Page} */ (blotter));
  const stopped = await page(port, '/stopped/', 30_000);
  await until(stopped, "document.readyState === 'complete'", 10_000);
  const said = "[document.title, document.querySelector('p').textContent.length > 0]";
  deepEqual(await evaluate(stopped, said), ['blotter stopped working', true]);
  equal(await evaluate(stopped, 'typeof __QORDIA__'), 'undefined', 'it cannot call the desk');
  equal(await problems(stopped, 'The page of an app that stopped'), 0);
  ok(!(await pages(port)).some(({ url }) => url.includes(BLOTTER)), 'the app is not loaded again');
  // After the answer, which the page would not outlast.
  await evaluate(stopped, "void setTimeout(() => document.querySelector('a').click(), 100)");
  await back(port, BLOTTER);
  console.log('A page that failed too often said so, and its link loaded the app again.');
}

/**
 * The chart hangs, and the user has it loaded again.
 * @param {number} port
 * @param {number} pid
 */
async function hang(port, pid) {
  const [chart] = /** @type {[Page]} */ (await mark(port, [CHART]));
  await evaluate(chart, 'void setTimeout(() => { for (;;); }, 100)');
  // WebView2 tells of no page that hangs while DevTools are connected to it, so not through them.
  click(pid, 'chart');
  await answer(pid, 'chart is not responding', 'Load again');
  await back(port, CHART);
  console.log('A page that hung loaded again once the user said so.');
}

/** @param {number} pid */
function audited(pid) {
  const failed = auditRecords(pid).filter(({ type }) => type === 'page.failed');
  /** @param {string} app */
  const of = (app) => failed.filter((record) => JSON.stringify(record).includes(`"${app}"`)).length;
  ok(of('blotter') >= 4, `the blotter's failures are in ${auditFiles(pid).join(', ')}`);
  ok(of('chart') >= 3, "so are the chart's");
}

/**
 * The pages at `parts`, each marked, so that one loaded again is told from them.
 * @param {number} port
 * @param {string[]} parts
 */
function mark(port, parts) {
  const marked = parts.map(async (part) => {
    const target = await page(port, part, 10_000);
    await evaluate(target, 'void (window.__old = true)');
    return target;
  });
  return Promise.all(marked);
}

/**
 * The page at `part`, once it has loaded again and can call the desk.
 * @param {number} port
 * @param {string} part
 * @returns {Promise<Page>}
 */
function back(port, part) {
  const fresh = "window.__old === undefined && typeof __QORDIA__ === 'object'";
  const find = async () => {
    const there = (await pages(port)).filter(({ url }) => url.includes(part));
    for (const target of there) {
      // One that has crashed does not answer, or goes away.
      if (await evaluate(target, fresh, 2_000).catch(() => false)) return target;
    }
    return undefined;
  };
  return poll(find, 60_000, `the page at ${part} did not come back`);
}

/**
 * The blotter is the same window, where it was, on its channel and with its state.
 * @param {Page} blotter
 * @param {import('../runtime/devtools.mjs').WindowInfo} before
 */
async function asBefore(blotter, before) {
  await until(blotter, "typeof fdc3 === 'object'", 30_000);
  // Which window has the keyboard is the user's.
  deepEqual({ ...(await info(blotter)), focused: false }, { ...before, focused: false });
  equal(await evaluate(blotter, 'fdc3.getCurrentChannel().then((it) => it?.id)'), CHANNEL);
  deepEqual(await call(blotter, 'get_saved_state'), { row: 7 });
}
