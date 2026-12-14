// `pnpm test:clipboard`: runs a desk on the real runtime with four apps, whose copies go anywhere, as
// far as the desk, as far as the app, and nowhere. The user copies in each with Ctrl+C and pastes in
// the others with Ctrl+V, and the system's clipboard holds only what may leave the desk. Windows only.
// It uses the user's own clipboard, and gives it back. See docs/data-protection.md.
import { equal } from 'node:assert/strict';
import { mkdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';

import { borrowClipboard, clipboardText, setClipboard } from '../runtime/clipboard.mjs';
import { command, evaluate, info, invoke, openApp, poll, until } from '../runtime/devtools.mjs';
import { build, drive, forget, notRun, testApp, writeDesk } from '../runtime/launch.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

const DIR = 'target/clipboard';
const ID = 'clipboard-test';
/** What is in every copy of the test: the desk's name, which its notice has too. */
const MARK = 'Clipboard test';
const NOTICE = `What you copied in ${MARK} cannot be pasted here.`;
const BEFORE = `${MARK}, before`;
/** The key that, with Ctrl, runs each of the browser's edits. */
const KEYS = { copy: 'c', cut: 'x', paste: 'v' };

const give = await borrowClipboard(MARK);
if (give === undefined) {
  notRun('Clipboard', 'The clipboard holds more than text, which the test could not give back.');
  process.exit(0);
}
try {
  build();
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  const reaches = { open: 'allow', desk: 'desk', own: 'app', shut: 'block' };
  const apps = Object.entries(reaches).map(([appId, clipboard]) => ({
    ...testApp(appId),
    protection: { clipboard },
  }));
  const manifest = {
    platform: { id: ID, name: MARK, startWorkspace: 'all' },
    apps,
    workspaces: [{ id: 'all', title: 'All', apps: apps.map(({ appId }) => ({ appId })) }],
    modules: [],
  };
  const page =
    '<!doctype html><title>Test</title><p></p><textarea></textarea><input type="number" value="42">';
  forget(ID);
  await drive(writeDesk(DIR, manifest, page), join(DIR, 'desk.log'), check);
  console.log('Copies went only as far as the manifest allows.');
} finally {
  forget(ID);
  await give();
}

/** @param {number} devTools */
async function check(devTools) {
  const app = (/** @type {string} */ id) => openApp(devTools, `app-${id}.`);
  const open = await app('open');
  const desk = await app('desk');
  const own = await app('own');
  const shut = await app('shut');

  const anywhere = await copies(open, 'open');
  await pastes(desk, anywhere);

  const inDesk = await copies(desk, 'desk', NOTICE);
  for (const to of [open, desk, own, shut]) await pastes(to, inDesk);

  // A field for numbers does not tell its page what is selected in it.
  await goTo(desk);
  await evaluate(desk, "document.querySelector('input').select()");
  await leaves(desk, 'copy', NOTICE);
  await pastes(open, '42');

  const inApp = await copies(own, 'own', NOTICE);
  await pastes(own, inApp);
  await evaluate(own, "document.querySelector('textarea').select()");
  await leaves(own, 'cut', NOTICE);
  await until(own, "document.querySelector('textarea').value === ''", 10_000);
  await pastes(own, inApp);
  for (const to of [open, desk]) await pastes(to, NOTICE);

  await copies(shut, 'shut', BEFORE);
  await pastes(open, BEFORE);
}

/**
 * The user copies a text in `target`, which leaves `left` on the clipboard, or the text if not given.
 * Returns the text.
 * @param {Page} target
 * @param {string} app
 * @param {string} [left]
 */
async function copies(target, app, left) {
  const text = `${MARK}, from ${app}`;
  await goTo(target);
  await evaluate(
    target,
    `document.querySelector('p').textContent = '${text}';
    getSelection().selectAllChildren(document.querySelector('p'))`,
  );
  await leaves(target, 'copy', left ?? text);
  return text;
}

/**
 * The user does `edit` in `target`, which leaves `left` on the clipboard.
 * @param {Page} target
 * @param {'copy' | 'cut'} edit
 * @param {string} left
 */
async function leaves(target, edit, left) {
  setClipboard(BEFORE);
  await press(target, edit);
  const holds = () => Promise.resolve(clipboardText() === left || undefined);
  await poll(
    holds,
    10_000,
    `the clipboard did not hold \`${left}\` after a ${edit} in ${target.url}`,
  );
}

/**
 * The user pastes in `target`, and gets `text`.
 * @param {Page} target
 * @param {string} text
 */
async function pastes(target, text) {
  await goTo(target);
  const field = `document.querySelector('textarea')`;
  await evaluate(target, `${field}.value = ''; ${field}.focus()`);
  await press(target, 'paste');
  await until(target, `${field}.value !== ''`, 10_000);
  equal(await evaluate(target, `${field}.value`), text, `the paste in ${target.url}`);
}

/**
 * The user goes to the window of `target`, again if another that is still opening takes the keyboard.
 * The runtime hears of it a moment later.
 * @param {Page} target
 */
async function goTo(target) {
  const { instanceId } = await info(target);
  const focused = `${invoke('focus_window', { instanceId })}
    .then(() => ${invoke('current_window')})
    .then((me) => me.focused && document.hasFocus())`;
  await until(target, focused, 10_000);
}

/**
 * The user presses the keys of `edit` in `target`.
 * @param {Page} target
 * @param {keyof typeof KEYS} edit
 */
async function press(target, edit) {
  const key = KEYS[edit];
  const code = key.toUpperCase();
  const keys = { modifiers: 2, key, code: `Key${code}`, windowsVirtualKeyCode: code.charCodeAt(0) };
  const down = { type: 'rawKeyDown', commands: [edit], ...keys };
  await command(target, 'Input.dispatchKeyEvent', down, 10_000);
  await command(target, 'Input.dispatchKeyEvent', { type: 'keyUp', ...keys }, 10_000);
}
