// The last part of `pnpm test:resilience`: an app's window goes to each monitor and comes back there, at
// its size, though they scale differently, and the desk goes on after the computer slept. Windows only
// for now.
import { deepEqual, equal } from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { setTimeout as sleep } from 'node:timers/promises';
import { isDeepStrictEqual } from 'node:util';

import { auditRecords } from '../runtime/audit.mjs';
import { call, evaluate, info, openApp, poll, until } from '../runtime/devtools.mjs';
import {
  AUTOSAVE,
  build,
  drive,
  forget,
  holdsSecrets,
  notRun,
  startingDesk,
  webViewProcesses,
  writeDesk,
} from '../runtime/launch.mjs';
import { powershell, suspend } from '../runtime/programs.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {{ x: number, y: number, dpi: number }} Monitor a monitor's corner and scale, in pixels */
/** @typedef {{ x: number, y: number }} Point */
/** @typedef {{ width: number, height: number }} Size */

const ID = 'screens-test';
const DIR = `target/${ID}`;
const LOG = `${DIR}/runtime.log`;
/** Where the window goes on each monitor, from its corner, in logical pixels. */
const OFFSET = { x: 80, y: 60 };
/**
 * How far a window may be from where it went, in logical pixels: its place goes to the runtime in
 * whole logical pixels, which at 150% may be half a physical pixel off.
 */
const SLACK = 1;
/** How long the computer sleeps, in ms: longer than a desk may hang. */
const ASLEEP = 75_000;
/** How long the desk is given before and after it sleeps, in ms: more than the runtime's beat. */
const SETTLE = 7_000;
/** The PowerShell that lists the monitors, in their own pixels. */
const MONITORS = `
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

public static class QordiaMonitors {
  public struct Rect { public int Left, Top, Right, Bottom; }
  public class Monitor { public int x, y; public uint dpi; }
  delegate bool Each(IntPtr monitor, IntPtr dc, ref Rect area, IntPtr data);
  [DllImport("user32.dll")] static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr clip, Each each, IntPtr data);
  [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
  [DllImport("shcore.dll")] static extern int GetDpiForMonitor(IntPtr monitor, int kind, out uint x, out uint y);

  public static List<Monitor> All() {
    // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, or Windows gives scaled pixels.
    SetThreadDpiAwarenessContext(new IntPtr(-4));
    var all = new List<Monitor>();
    EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (IntPtr monitor, IntPtr dc, ref Rect area, IntPtr data) => {
      uint x, y;
      GetDpiForMonitor(monitor, 0, out x, out y);
      all.Add(new Monitor { x = area.Left, y = area.Top, dpi = x });
      return true;
    }, IntPtr.Zero);
    return all;
  }
}
'@
ConvertTo-Json -Compress @([QordiaMonitors]::All())`;

build();
forget(ID);
mkdirSync(DIR, { recursive: true });
const manifest = {
  ...startingDesk(ID, 'Screens test', ['chart']),
  state: { local: { autosaveSeconds: 5 } },
};
const desk = writeDesk(DIR, manifest);
try {
  await monitors();
  await drive(desk, LOG, sleeps);
} finally {
  forget(ID);
}
console.log('Screens: all checks passed.');

/** The window goes to each monitor, is there at the next start, and keeps its size. */
async function monitors() {
  /** @type {unknown} */
  const listed = JSON.parse(powershell(MONITORS));
  const all = /** @type {Monitor[]} */ (listed);
  if (new Set(all.map(({ dpi }) => dpi)).size < 2) {
    notRun('Screens', 'They need two monitors that scale differently.');
    return;
  }
  if (!holdsSecrets()) {
    notRun('Screens', 'The desk cannot keep its layout on disk here.');
    return;
  }
  // Each start checks first where the last one left the window.
  /** @type {{ monitor: Monitor, size: Size } | undefined} */
  let left;
  for (const monitor of [...all, ...all.slice(0, 1)]) {
    const before = left;
    left = await drive(desk, LOG, async (port) => {
      const chart = await openApp(port, 'app-chart');
      if (before) await cameBack(chart, before);
      const { size } = before ?? /** @type {{ size: Size }} */ (await info(chart));
      await moveTo(chart, monitor);
      await isOn(chart, monitor, size);
      await sleep(AUTOSAVE);
      return { monitor, size };
    });
  }
  const last = left;
  if (last)
    await drive(desk, LOG, async (port) => cameBack(await openApp(port, 'app-chart'), last));
}

/**
 * Checks that the window of `chart` is where the desk left it.
 * @param {Page} chart
 * @param {{ monitor: Monitor, size: Size }} left
 */
async function cameBack(chart, { monitor, size }) {
  await isOn(chart, monitor, size);
  console.log(`A window came back on the monitor at ${String(monitor.x)}, ${String(monitor.y)}.`);
}

/**
 * Moves the window of `chart` to `monitor`.
 * @param {Page} chart
 * @param {Monitor} monitor
 */
async function moveTo(chart, monitor) {
  const { instanceId } = await info(chart);
  const scale = Number(await evaluate(chart, 'devicePixelRatio'));
  // In logical pixels of the monitor that the window is on now.
  const along = (/** @type {number} */ corner, /** @type {number} */ offset) =>
    Math.round((corner + (offset * monitor.dpi) / 96) / scale);
  const position = { x: along(monitor.x, OFFSET.x), y: along(monitor.y, OFFSET.y) };
  await call(chart, 'move_window', { instanceId, position });
}

/**
 * Checks that the window of `chart` is on `monitor`, scales as it does, and is `size` large.
 * @param {Page} chart
 * @param {Monitor} monitor
 * @param {Size} size
 */
async function isOn(chart, monitor, size) {
  const scale = monitor.dpi / 96;
  await until(chart, `devicePixelRatio === ${String(scale)}`, 10_000);
  const corner = (/** @type {number} */ start) => Math.round(start / scale);
  const where = async () => {
    const { position, size: now } = /** @type {{ position: Point, size: Size }} */ (
      await info(chart)
    );
    return {
      offset: { x: position.x - corner(monitor.x), y: position.y - corner(monitor.y) },
      size: now,
    };
  };
  const near = (/** @type {number} */ at, /** @type {number} */ wanted) =>
    Math.abs(at - wanted) <= SLACK;
  // The desk hears of a move once the window system has made it.
  const there = async () => {
    const { offset, size: now } = await where();
    return (
      (near(offset.x, OFFSET.x) && near(offset.y, OFFSET.y) && isDeepStrictEqual(now, size)) ||
      undefined
    );
  };
  const found = await poll(there, 10_000, 'the window did not get there').catch(() => undefined);
  if (!found)
    deepEqual(
      await where(),
      { offset: OFFSET, size },
      'the window is elsewhere, or of another size',
    );
}

/**
 * The desk's processes stop for longer than a hang may last, as when the computer sleeps. Nothing of it
 * counts as a failure.
 * @param {number} port
 * @param {number} pid
 */
async function sleeps(port, pid) {
  const chart = await openApp(port, 'app-chart');
  const before = await info(chart);
  await sleep(SETTLE);
  const children = `(Get-CimInstance Win32_Process -Filter 'ParentProcessId=${String(pid)} AND Name="qordia-shell.exe"').ProcessId`;
  suspend(`@(${String(pid)}) + ${children} + (${webViewProcesses(ID)}).ProcessId`, ASLEEP);
  await sleep(SETTLE);
  deepEqual(await info(chart), before);
  const failed = auditRecords(pid).filter(({ outcome }) => outcome === 'failure');
  equal(failed.length, 0, JSON.stringify(failed));
  console.log('The desk went on after a sleep.');
}
