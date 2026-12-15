// The third part of `pnpm test:resilience`: the runtime crashes, then stops responding, and each time
// starts again by itself, as docs/resilience.md says, with its windows where they were. Once the user
// logs off, it does not. Windows only for now.
import { deepEqual, equal, ok } from 'node:assert/strict';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

import { auditRecords } from '../runtime/audit.mjs';
import { call, info, openApp, page } from '../runtime/devtools.mjs';
import {
  BROWSER,
  build,
  forget,
  holdsSecrets,
  launch,
  stopDesk,
  testApp,
  webViewProcesses,
  writeDesk,
} from '../runtime/launch.mjs';
import { powershell } from '../runtime/programs.mjs';
import { logOff } from '../runtime/window.mjs';

const ID = 'restart-test';
const DIR = `target/${ID}`;
const LOG = `${DIR}/runtime.log`;
const CHART = 'app-chart';
const POSITION = { x: 333, y: 222 };
/** The file whose making crashes a debug runtime. */
const CRASH_NOW = resolve(DIR, 'crash-now');
/** How long the desk takes to save its windows, in ms: five seconds, and one for its pages. */
const AUTOSAVE = 7_000;

build();
forget(ID);
mkdirSync(DIR, { recursive: true });
rmSync(CRASH_NOW, { force: true });
const manifest = {
  platform: { id: ID, name: 'Restart test', startWorkspace: 'one' },
  apps: [testApp('chart')],
  workspaces: [{ id: 'one', title: 'One', apps: [{ appId: 'chart' }] }],
  state: { local: { autosaveSeconds: 5 } },
};
const desk = writeDesk(DIR, manifest);
const runtime = await launch(desk, LOG, { QORDIA_TEST_CRASH: CRASH_NOW });
try {
  const chart = await openApp(runtime.port, CHART);
  const { instanceId } = await info(chart);
  await call(chart, 'move_window', { instanceId, position: POSITION });
  await sleep(AUTOSAVE);
  writeFileSync(CRASH_NOW, '');
  const second = await startsAgain(chart.id, runtime.pid, 'the runtime crashed');
  suspend(second.pid);
  const why = 'the runtime did not respond for a minute';
  const third = await startsAgain(second.page, second.pid, why);
  await logOff(third.pid, () => Promise.resolve());
  await sleep(AUTOSAVE);
  deepEqual(stopDesk(desk), [], 'a desk whose user logged off started again');
} finally {
  stopDesk(desk);
  await runtime.stop();
  forget(ID);
}
console.log('Restart: all checks passed.');

/**
 * Waits until the desk is there again after the runtime that was process `old`, with the page `gone`,
 * failed, and checks the chart's window and the audit record. Returns its page and its process.
 * @param {string} gone
 * @param {number} old
 * @param {string} why
 */
async function startsAgain(gone, old, why) {
  const { port } = runtime;
  await page(port, CHART, 120_000, new Set([gone]));
  const chart = await openApp(port, CHART, new Set([gone]));
  const pid = runtimeProcess();
  ok(pid !== old, 'the same process runs');
  // Without a key, it keeps no layout on disk.
  if (holdsSecrets()) deepEqual((await info(chart)).position, POSITION);
  const restarted = auditRecords(pid).find(({ type }) => type === 'runtime.restarted');
  ok(JSON.stringify(restarted).includes(why), JSON.stringify(restarted));
  console.log(`The desk started again, as ${why}.`);
  return { page: chart.id, pid };
}

/** The process of the runtime whose webviews run: the one that started WebView2's browser process. */
function runtimeProcess() {
  const found = powershell(
    `(${webViewProcesses(ID)} | Where-Object { ${BROWSER} }).ParentProcessId`,
  ).trim();
  const pid = Number(found);
  equal(String(pid), found, 'the desk has more than one browser process');
  return pid;
}

/**
 * Suspends every thread of the process `pid`, so it no longer responds.
 * @param {number} pid
 */
function suspend(pid) {
  const native =
    '[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr process);';
  powershell(`
    Add-Type -Namespace Qordia -Name Native -MemberDefinition '${native}'
    [Qordia.Native]::NtSuspendProcess((Get-Process -Id ${String(pid)}).Handle)`);
}
