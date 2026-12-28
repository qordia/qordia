// `pnpm test:accessibility`: checks every page of Qordia's own modules that `qordia theme preview`
// shows, and the copilot in the states it has, in light, dark and a contrast theme, in Microsoft Edge,
// whose engine WebView2 is. axe finds no problem in them, nor after each button that expands something
// is pressed; Tab reaches every control, and each shows that it has the keyboard. Windows only. See
// docs/accessibility.md.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { ask, evaluate, sendKey, until } from '../runtime/devtools.mjs';
import { CLI, freePort, serveFolder, serves } from '../runtime/programs.mjs';
import { problems } from './axe.mjs';
import { copilotPages } from './copilot.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

const PROFILE = resolve('target/accessibility');
const COPILOT = resolve('target/accessibility-copilot');
const EDGE = join(process.env['ProgramFiles(x86)'] ?? '', 'Microsoft/Edge/Application/msedge.exe');
/** Has Edge leave the user's account, their extensions and its own updates out of the test. */
const QUIET = [
  ...['--no-first-run', '--disable-extensions', '--disable-sync', '--disable-component-update'],
  ...['--disable-background-networking', '--disable-features=msImplicitSignin'],
];
/** Resolves to what the page says, once nothing on it has changed for half a second and it is not busy. */
const DRAWN = `new Promise((done) => {
  let timer;
  const wait = () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const drawn = document.body.querySelector('button') ?? document.body.innerText;
      if (drawn && document.body.ariaBusy !== 'true') {
        done(document.body.innerText);
      }
    }, 500);
  };
  new MutationObserver(wait).observe(document, { subtree: true, childList: true, attributes: true });
  wait();
})`;
/** What a control is called. */
const NAME = '(control) => control.ariaLabel ?? control.textContent';
/** The controls that hide something now. */
const HIDING = `[...document.querySelectorAll(
  '[aria-expanded="false"], [role="tab"][aria-selected="false"], details:not([open]) > summary',
)]`;
/** The names of the controls that Tab should reach. */
const CONTROLS = `[...document.querySelectorAll('button, input, select, summary, [tabindex="0"]')]
  .filter((control) => control.checkVisibility() && !control.disabled && control.tabIndex === 0)
  .map(${NAME})`;
/** The name of the control that has the keyboard, and whether it shows that. */
const FOCUSED = `(({ activeElement: at }) => ({
  name: (${NAME})(at),
  inside: at !== document.body,
  shows: getComputedStyle(at).outlineStyle !== 'none',
}))(document)`;

for (const folder of [PROFILE, COPILOT]) {
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
}
const shown = await freePort();
const gallery = `http://127.0.0.1:${String(shown)}/`;
const theme = ['crates/qordia-theme/default', '--no-open', '--port', String(shown)];
const preview = spawn(process.execPath, [CLI, 'theme', 'preview', ...theme], {
  stdio: ['ignore', 'ignore', 'inherit'],
});
const port = await freePort();
const devtools = `http://127.0.0.1:${String(port)}/json`;
const debugging = `--remote-debugging-port=${String(port)}`;
const edge = spawn(
  EDGE,
  [...QUIET, '--headless=new', debugging, `--user-data-dir=${PROFILE}`, 'about:blank'],
  { stdio: 'ignore' },
);
const copilot = await serveFolder(COPILOT);
try {
  await serves(preview, 'the preview', gallery, 'its error is above');
  await serves(edge, 'Edge', `${devtools}/version`, EDGE);
  const html = await (await fetch(gallery)).text();
  const frames = [...html.matchAll(/<iframe src="([^"]+)" title="([^"]+)"/g)];
  if (frames.length === 0) throw new Error('the gallery shows no page');
  const pages = frames.map(([, src = '', title = '']) => {
    return { url: new URL(src.replaceAll('&amp;', '&'), gallery).href, title };
  });
  const looks = await (await fetch(new URL('theme.json', gallery))).text();
  for (const { path, title } of await copilotPages(COPILOT, looks)) {
    pages.push({ url: new URL(path, copilot.url).href, title });
  }
  let found = 0;
  for (const { url, title } of pages) found += await check(url, title);
  if (found > 0) throw new Error(`${String(found)} problems in ${String(pages.length)} pages`);
  console.log(`Accessibility: no problem in ${String(pages.length)} pages.`);
} finally {
  preview.kill();
  await copilot.stop();
  if (edge.kill()) await once(edge, 'exit');
  rmSync(PROFILE, { recursive: true, force: true, maxRetries: 20, retryDelay: 500 });
}

/**
 * Checks the page at `url`, as it opens and after each control that expands something, and prints what
 * it finds. Answers how many problems that is.
 * @param {string} url
 * @param {string} title
 */
async function check(url, title) {
  const target = await open(url);
  const emulated = await emulate(target, url.includes('mode=high-contrast'));
  const says = String(await evaluate(target, DRAWN));
  if (says.startsWith('The preview failed')) throw new Error(`${title}: ${says}`);
  let found = (await problems(target, title)) + (await walk(target, title));
  const hiding = /** @type {string[]} */ (await evaluate(target, `${HIDING}.map(${NAME})`));
  for (const name of hiding) {
    const pressed = `${HIDING}.find((it) => (${NAME})(it) === ${JSON.stringify(name)}).click()`;
    await evaluate(target, pressed);
    found += await problems(target, `${title}, with "${name}" pressed`);
  }
  emulated.close();
  await fetch(`${devtools}/close/${target.id}`);
  return found;
}

/**
 * Presses Tab until every control had the keyboard, and prints those that did not or that do not show
 * it. Answers how many those are.
 * @param {Page} target
 * @param {string} title
 */
async function walk(target, title) {
  const missing = new Set(/** @type {string[]} */ (await evaluate(target, CONTROLS)));
  /** @type {Set<string>} */
  const blank = new Set();
  // Twice round at most, as the page may open with the keyboard on any of them.
  for (let left = 2 * missing.size + 2; left > 0 && missing.size > 0; left -= 1) {
    for (const type of ['keyDown', 'keyUp']) {
      await sendKey(target, { type, key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
    }
    const { name, inside, shows } =
      /** @type {{ name: string, inside: boolean, shows: boolean }} */ (
        await evaluate(target, FOCUSED)
      );
    missing.delete(name);
    if (inside && !shows) blank.add(name);
  }
  for (const name of missing) console.error(`${title}: Tab does not reach "${name}"`);
  for (const name of blank)
    console.error(`${title}: "${name}" does not show that it has the keyboard`);
  return missing.size + blank.size;
}

/**
 * Opens `url` in a tab of its own.
 * @param {string} url
 */
async function open(url) {
  const tab = `${devtools}/new?${encodeURIComponent(url)}`;
  const made = /** @type {Page} */ (await (await fetch(tab, { method: 'PUT' })).json());
  await until(made, "document.readyState === 'complete'", 30_000);
  return made;
}

/**
 * Has the page show as in a Windows contrast theme, if `contrast`, until the socket this answers closes.
 * @param {Page} target
 * @param {boolean} contrast
 */
async function emulate(target, contrast) {
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  const features = [{ name: 'forced-colors', value: contrast ? 'active' : 'none' }];
  const { error } = await ask(socket, 'Emulation.setEmulatedMedia', { features }, 10_000);
  if (error) throw new Error(error.message);
  return socket;
}
