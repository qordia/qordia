// `pnpm test:protection`: runs a desk on the real runtime with an app that blocks nothing and one
// that blocks everything. A capture of the first window shows its page, so the check would see a
// leak, and one of the second is black. The first page saves a file and may be printed, and the
// second does neither. A window that the two share is black whichever is in front. Then it runs the desk
// with machine policy that blocks everything, and checks that the first app is protected too. Windows only. See docs/data-protection.md.
import { equal } from 'node:assert/strict';
import { mkdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';

import { call, command, evaluate, info, invoke, openApp, until } from '../runtime/devtools.mjs';
import { build, drive, forget, testApp, testPolicy, writeDesk } from '../runtime/launch.mjs';
import { windowShows } from '../runtime/window.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

const DIR = 'target/protection';
const ID = 'protection-test';
const RED = '#ff0000';
const BLACK = '#000000';
/** A name no other file has, as it goes to the user's downloads until the test deletes it. */
const SAVED = `qordia-protection-${String(process.pid)}.txt`;
const BLOCKED = { capture: 'block', print: 'block', download: 'block' };

build();
rmSync(DIR, { recursive: true, force: true });
mkdirSync(DIR, { recursive: true });
const manifest = {
  platform: { id: ID, name: 'Protection test', startWorkspace: 'all' },
  apps: [
    { ...testApp('open'), permissions: ['apps.launch', 'windows.manage'] },
    { ...testApp('shut'), protection: BLOCKED },
  ],
  workspaces: [{ id: 'all', title: 'All', apps: [{ appId: 'open' }, { appId: 'shut' }] }],
  modules: [],
};
const page = `<!doctype html><title>Test</title><body style="background: ${RED}">`;
const desk = writeDesk(DIR, manifest, page);
forget(ID);
try {
  await run('manifest', {}, { open: true, shut: false }, share);
  // With the windows as at first.
  forget(ID);
  const policy = {
    DataProtectionCapture: 'block',
    DataProtectionPrint: 'block',
    DataProtectionDownload: 'block',
  };
  await run('policy', testPolicy(DIR, 'policy', policy), { open: false });
  console.log('Users took out of the windows only what the manifest and policy allow.');
} finally {
  forget(ID);
}

/**
 * Runs the desk with `env`, and checks whether the user may take all or nothing out of the windows
 * of its `apps`.
 * @param {string} name
 * @param {Record<string, string>} env
 * @param {Record<string, boolean>} apps
 * @param {(devTools: number, pid: number) => Promise<void>} [then]
 */
async function run(name, env, apps, then) {
  const check = async (/** @type {number} */ devTools, /** @type {number} */ pid) => {
    for (const [app, allowed] of Object.entries(apps)) {
      const target = await openApp(devTools, `app-${app}.`);
      await windowShows(pid, app, 300, allowed ? RED : BLACK);
      const prints = "String(window.print).includes('[native code]')";
      equal(await evaluate(target, prints), allowed, `the print function of \`${app}\``);
      const { state, filePath } = await save(target);
      // Away from the user's downloads before anything else.
      if (filePath !== undefined) rmSync(filePath, { force: true });
      equal(state, allowed ? 'completed' : 'canceled', `the download of \`${app}\``);
    }
    await then?.(devTools, pid);
  };
  await drive(desk, join(DIR, `${name}.log`), check, env);
}

/**
 * The window that `open` and `shut` share stays out of captures whichever of them is in front, until `shut`
 * has left it.
 * @param {number} devTools
 * @param {number} pid
 */
async function share(devTools, pid) {
  const [open, shut] = [await openApp(devTools, 'app-open.'), await openApp(devTools, 'app-shut.')];
  const [ours, theirs] = [(await info(open)).instanceId, (await info(shut)).instanceId];
  await call(open, 'tab_window', { instanceId: theirs, onto: ours });
  await drawn(shut);
  await windowShows(pid, 'shut', 300, BLACK);
  await call(open, 'focus_window', { instanceId: ours });
  await drawn(open);
  await windowShows(pid, 'open', 300, BLACK);
  await call(open, 'untab_window', { instanceId: theirs });
  await drawn(shut);
  await windowShows(pid, 'open', 300, RED);
  await windowShows(pid, 'shut', 300, BLACK);
  // So is one that opens as a tab, and that goes from there to another window.
  await call(open, 'close_window', { instanceId: theirs });
  /** @param {{ appId: string, tabWith?: string }} how */
  const more = async (how) =>
    /** @type {import('../runtime/devtools.mjs').WindowInfo} */ (
      await call(open, 'launch_app', how)
    );
  await more({ appId: 'open', tabWith: ours });
  const { instanceId: fresh } = await more({ appId: 'shut', tabWith: ours });
  const opened = await openApp(devTools, 'app-shut.', new Set([shut.id]));
  await drawn(opened);
  await windowShows(pid, 'shut', 300, BLACK);
  const { instanceId: onto } = await more({ appId: 'open' });
  await call(open, 'tab_window', { instanceId: fresh, onto });
  await until(
    opened,
    `${invoke('list_windows')}.then((all) => all.every(({ tabs }) => tabs.length === 2))`,
    10_000,
  );
  await drawn(opened);
  await windowShows(pid, 'shut', 300, BLACK);
  await windowShows(pid, 'open', 300, RED);
}

/**
 * Waits until the user sees the page of `target`.
 * @param {Page} target
 */
async function drawn(target) {
  await until(target, "document.visibilityState === 'visible'", 10_000);
  await evaluate(
    target,
    'new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))',
  );
}

/**
 * Has `target` save a file, and gives how that ended, and where the file is if it has one.
 * @param {Page} target
 */
async function save(target) {
  const link = `Object.assign(document.createElement('a'),
    { href: URL.createObjectURL(new Blob(['saved'])), download: '${SAVED}' })`;
  await evaluate(target, `void setTimeout(() => { ${link}.click(); }, 500)`);
  const listen = { behavior: 'default', eventsEnabled: true };
  /** @typedef {{ state?: string, filePath?: string }} Progress */
  const ended = await command(target, 'Browser.setDownloadBehavior', listen, 20_000, (message) => {
    const { state } = /** @type {Progress} */ (message.params ?? {});
    return state === 'completed' || state === 'canceled';
  });
  return /** @type {Progress} */ (ended.params);
}
