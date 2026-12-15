// The third part of `pnpm test:state`: what a user changes just before they sign out of the desk, or log
// off from Windows, reaches the state service before their session ends. The desk opens as it was when
// they logged off, and a service that does not answer holds neither up for long.
import { deepEqual, equal, ok } from 'node:assert/strict';

import { MemoryProvider } from '@qordia/storage-provider-kit';

import { call, closed, evaluate, info, invoke, openApp, page } from '../runtime/devtools.mjs';
import {
  build,
  drive,
  ended,
  forget,
  holdsSecrets,
  signedInDesk,
  writeDesk,
} from '../runtime/launch.mjs';
import { stopAll } from '../runtime/programs.mjs';
import { logOff } from '../runtime/window.mjs';
import { SIGN_IN_PAGE, clickSignIn, serveSignIn } from '../sign-in/serve.mjs';
import { signIn } from '../sign-in/user.mjs';
import { serveState } from './service.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

const ID = 'leaving-test';
const DIR = `target/${ID}`;
const LOG = `${DIR}/runtime.log`;
const POSITION = { x: 333, y: 222 };
/** How long Windows lets a program take to end when the user logs off, in ms. */
const LOG_OFF = 5_000;

build();
forget(ID);
const signing = await serveSignIn((url) => signIn(url, 'alice'));
const service = await serveState(new MemoryProvider(), signing.issuer);
try {
  const desk = writeDesk(DIR, manifest());
  await drive(desk, LOG, signsOut, signing.env);
  await logsOff(desk, async (port) => {
    const chart = await signedIn(port);
    const { instanceId } = await info(chart);
    await call(chart, 'move_window', { instanceId, position: POSITION });
    await change(chart, 'logged off');
  });
  ok(await service.has('"logged off"'), 'the desk ended before what its user changed had synced');
  // Without a key, it keeps no layout on disk.
  if (holdsSecrets()) {
    await logsOff(desk, async (port) => {
      const chart = await openApp(port, 'app-chart');
      deepEqual((await info(chart)).position, POSITION);
      await change(chart, 'never synced', false);
      // The longest way out.
      await evaluate(chart, `void ${invoke('sign_out')}`);
    });
  }
  console.log('Leaving: all checks passed.');
} finally {
  await stopAll([
    () => {
      service.close();
    },
    signing.close,
    () => {
      forget(ID);
    },
  ]);
}

/**
 * Signs out right after a change, once with the state service there, and once while it does not answer.
 * @param {number} port
 */
async function signsOut(port) {
  const chart = await signedIn(port);
  await change(chart, 'signed out');
  await call(chart, 'sign_out');
  await page(port, SIGN_IN_PAGE, 10_000);
  ok(await service.has('"signed out"'), 'the user was signed out before their change had synced');
  await closed(port, '//app-', 10_000);
  const again = await signedIn(port);
  await change(again, 'never synced', false);
  await call(again, 'sign_out');
  await page(port, SIGN_IN_PAGE, 10_000);
  service.before = undefined;
}

/**
 * Logs the user of `desk` off right after they did `last`, and checks that it ends in time.
 * @param {string} desk
 * @param {(port: number) => Promise<void>} last
 */
async function logsOff(desk, last) {
  const leave = (/** @type {number} */ port, /** @type {number} */ pid) =>
    logOff(pid, () => last(port));
  const { code, took } = await ended(desk, LOG, leave, signing.env);
  equal(code, 0);
  ok(took < LOG_OFF, `the desk took ${String(took)} ms to end`);
  console.log(`The desk ended ${String(took)} ms after its user logged off.`);
}

/**
 * Changes a value right after another has synced, so the desk would wait before it syncs this one. From
 * then on, the state service may no longer answer.
 * @param {Page} chart
 * @param {string} value
 * @param {boolean} [answers]
 */
async function change(chart, value, answers = true) {
  await call(chart, 'set_state', { key: 'note', value: `before ${value}` });
  await service.arrives(`"before ${value}"`);
  if (!answers) service.before = () => new Promise(() => undefined);
  await call(chart, 'set_state', { key: 'note', value });
}

/**
 * Signs in, and returns the chart's page.
 * @param {number} port
 */
async function signedIn(port) {
  await clickSignIn(await page(port, SIGN_IN_PAGE, 60_000));
  return openApp(port, 'app-chart');
}

/** A desk of one app, whose user signs in, and which saves its windows only when it ends. */
function manifest() {
  const desk = signedInDesk(ID, 'Leaving test', signing.issuer, service.url);
  return { ...desk, state: { ...desk.state, local: { autosaveSeconds: 3600 } } };
}
