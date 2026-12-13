// `pnpm test:theme`: runs one desk on the real runtime, first in Qordia's default theme, then with
// a brand theme named in its manifest, with nothing rebuilt between. It checks that every module
// page, app page and title bar takes the theme's colours, and the splash its product name and
// image. It checks that the user's mode reaches every page live, with none reloaded, and that an
// app with `theme.inject` `off` renders exactly as before, its page captured and compared pixel for
// pixel, and that a theme that holds code is left out. Each run starts with the desk forgotten, so
// no user's choice carries over. Windows only. See docs/theming.md.
import { AssertionError, deepEqual, equal, ok } from 'node:assert/strict';
import { copyFileSync, cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import {
  call,
  command,
  evaluate,
  openApp,
  page,
  pages,
  poll,
  until,
} from '../runtime/devtools.mjs';
import { build, drive, forget, testApp } from '../runtime/launch.mjs';
import { titleBarColour } from './window.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {'light' | 'dark'} Mode */
/** @typedef {{ surface: string, titleBar: string }} Colours */

const DIR = 'target/theme';
const ID = 'theme-test';
const DEFAULT = 'crates/qordia-theme/default';
/** Qordia's own modules, which a desk that lists none runs, but for the inspector. */
const MODULES = ['dock', 'launcher', 'notification-center', 'intent-resolver', 'settings'];
const SURFACE = "getComputedStyle(document.documentElement).getPropertyValue('--q-color-surface')";
/** What the page of the app with `theme.inject` `off` shows, and whether any theme reached it. */
const PLAIN = `({
  variables: [...getComputedStyle(document.documentElement)].filter((n) => n.startsWith('--q-')),
  sheets: document.adoptedStyleSheets.length,
  background: getComputedStyle(document.body).backgroundColor,
  scheme: matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light',
})`;

/**
 * What the splash shows, once its image has loaded: its title, and its image's name and file.
 * The page waits for it, as the splash closes once a window of the desk opens, within a second.
 */
const SPLASH = `new Promise((shown) => {
  const read = () => {
    const image = document.querySelector('img');
    if (image?.complete && image.naturalWidth > 0) {
      shown([document.title, image.alt, new URL(image.src).pathname]);
    } else {
      setTimeout(read, 10);
    }
  };
  read();
})`;

/** The brand theme's colours in each mode, as `#rrggbb`. */
const BRAND = {
  light: { surface: '#ede3f7', titleBar: '#6b1c99' },
  dark: { surface: '#4a148c', titleBar: '#330d66' },
};

build();
rmSync(DIR, { recursive: true, force: true });
writeApps();
writeBrand();
cpSync(join(DIR, 'brand'), join(DIR, 'code'), { recursive: true });
writeFileSync(join(DIR, 'code', 'extra.js'), 'alert(1)');
try {
  const before = await look('default', {}, defaultColours);
  const { mode } = before;
  const branded = await look('brand', { source: './brand' }, brandColours, true);
  equal(branded.mode, mode);
  deepEqual(branded.plain, before.plain, 'the page with `inject` `off` changed');
  equal(branded.shot, before.shot, 'the page with `inject` `off` looks different');
  const other = opposite(mode);
  const forced = await look('forced', { source: './brand', mode: other }, brandColours);
  equal(forced.mode, other);
  const shared = 'pages take the scheme the desk shows, until E6 gives each app a profile';
  deepEqual(forced.plain, { ...before.plain, scheme: other }, shared);
  const refused = await look('code', { source: './code' }, defaultColours);
  equal(refused.mode, mode);
  ok(readFileSync(join(DIR, 'code.log'), 'utf8').includes('extra.js'), 'the log says why');
  await splash();
  console.log(
    `The theme reached every window, in ${mode} and ${other}, and left the plain app as it was.`,
  );
} finally {
  forget(ID);
}

/**
 * Runs the desk with `theme` in its manifest, waits until every module and app page and a title
 * bar show the colours `expected` gives for the mode the desk shows, and gives that mode and what
 * the plain app shows. With `live`, also switches the user's mode and back, as `checkLive` does.
 * @param {string} name
 * @param {object} theme
 * @param {(mode: Mode) => Colours} expected
 * @param {boolean} [live]
 */
async function look(name, theme, expected, live = false) {
  forget(ID);
  writeManifest(theme);
  return drive(join(DIR, 'qordia.json'), join(DIR, `${name}.log`), async (port, pid) => {
    const themed = await openApp(port, 'app-themed.localhost');
    const plain = await openApp(port, 'app-plain.localhost');
    const modules = MODULES.map((id) => page(port, `module-qordia-${id}.localhost`, 60_000));
    const desk = { pid, targets: [themed, ...(await Promise.all(modules))] };
    const state = /** @type {{ mode: string }} */ (await call(themed, 'get_theme'));
    ok(state.mode === 'light' || state.mode === 'dark', `the desk shows ${state.mode}`);
    const mode = /** @type {Mode} */ (state.mode);
    await shows(desk, expected(mode));
    const shown = { mode, ...(await plainPage(plain)) };
    if (live) {
      await checkLive({ ...desk, mode, themed, plain });
    }
    return shown;
  });
}

/**
 * Waits until every page in `targets` and the themed app's title bar show `colours`.
 * @param {{ pid: number, targets: Page[] }} desk
 * @param {Colours} colours
 */
async function shows({ pid, targets }, colours) {
  for (const target of targets) {
    await until(target, `${SURFACE} === '${colours.surface}'`, 10_000);
  }
  const bar = () =>
    Promise.resolve(titleBarColour(pid, 'themed') === colours.titleBar || undefined);
  // Each read starts PowerShell, which may take seconds on a busy computer.
  await poll(bar, 30_000, `the title bar did not turn ${colours.titleBar}`);
}

/**
 * Switches the user's mode to the other one, then back to the system's, from the themed app's
 * page. Each time every page and the title bar take the brand's colours of the new mode, with no
 * page loaded again, and the plain app gets no variable.
 * @param {{ pid: number, targets: Page[], mode: Mode, themed: Page, plain: Page }} desk
 */
async function checkLive(desk) {
  const { mode, themed, targets, plain } = desk;
  const all = [...targets, plain];
  await Promise.all(all.map((target) => evaluate(target, 'window.__kept = 7')));
  const other = opposite(mode);
  /** @type {[string, Mode][]} */
  const steps = [
    [other, other],
    ['system', mode],
  ];
  for (const [choice, shown] of steps) {
    await call(themed, 'set_theme_mode', { mode: choice });
    await shows(desk, BRAND[shown]);
  }
  for (const target of all) {
    equal(await evaluate(target, 'window.__kept'), 7, `${target.url} loaded again`);
  }
  const { variables } = /** @type {{ variables: string[] }} */ (await evaluate(plain, PLAIN));
  deepEqual(variables, []);
}

/**
 * What the plain app's page shows, and an image of it.
 * @param {Page} plain
 */
async function plainPage(plain) {
  const state = /** @type {{ variables: string[], scheme: string }} */ (
    await evaluate(plain, PLAIN)
  );
  const { result } = await command(plain, 'Page.captureScreenshot', { format: 'png' }, 30_000);
  const shot = String(/** @type {{ data?: string }} */ (result ?? {}).data);
  ok(shot.length > 1000, 'the capture of the plain page is empty');
  return { plain: state, shot };
}

/**
 * The other mode.
 * @param {Mode} mode
 * @returns {Mode}
 */
function opposite(mode) {
  return mode === 'dark' ? 'light' : 'dark';
}

/**
 * The brand theme's colours in `mode`.
 * @param {Mode} mode
 * @returns {Colours}
 */
function brandColours(mode) {
  return BRAND[mode];
}

/**
 * The default theme's colours in `mode`.
 * @param {Mode} mode
 * @returns {Colours}
 */
function defaultColours(mode) {
  /** @type {unknown} */
  const parsed = JSON.parse(readFileSync(join(DEFAULT, 'tokens', `${mode}.tokens.json`), 'utf8'));
  const { color, chrome } =
    /** @type {{ color: { surface: Hex }, chrome: { titleBar: { background: Hex } } }} */ (parsed);
  return { surface: color.surface.$value.hex, titleBar: chrome.titleBar.background.$value.hex };
}
/** @typedef {{ $value: { hex: string } }} Hex */

/**
 * Runs the brand desk until it reads its splash, and checks that the splash shows the theme's
 * image, named for it. The splash shows only until the first window of the desk opens, about half
 * a second here, so a run that misses it is tried again, twice at most.
 */
async function splash() {
  for (let tries = 1; ; tries += 1) {
    try {
      await readSplash();
      return;
    } catch (error) {
      if (tries === 3 || error instanceof AssertionError) {
        throw error;
      }
      console.warn(`The splash went before it was read, so the desk runs again: ${String(error)}`);
    }
  }
}

/** Runs the brand desk, and checks what its splash shows. */
async function readSplash() {
  forget(ID);
  writeManifest({ source: './brand' });
  await drive(join(DIR, 'qordia.json'), join(DIR, 'splash.log'), async (port) => {
    // Listed with its address before its page replaces `about:blank`.
    const loaded = (/** @type {Page} */ { url, title }) =>
      url.endsWith('/splash') && title !== 'about:blank';
    const shown = async () => (await pages(port)).find(loaded);
    const target = await poll(shown, 10_000, 'no splash', 10);
    deepEqual(await evaluate(target, SPLASH, 10_000), ['Acme Desk', 'Acme Desk', '/logo.png']);
  });
}

/**
 * Writes the desk's manifest, with `theme`.
 * @param {object} theme
 */
function writeManifest(theme) {
  const manifest = {
    platform: { id: ID, name: 'Theme test', startWorkspace: 'one' },
    apps: [{ ...testApp('plain'), theme: { inject: 'off' } }, testApp('themed')],
    workspaces: [{ id: 'one', title: 'One', apps: [{ appId: 'plain' }, { appId: 'themed' }] }],
    theme,
  };
  writeFileSync(join(DIR, 'qordia.json'), JSON.stringify(manifest));
}

/**
 * Writes the two apps' pages, each titled with its app's id. The plain one would show any theme
 * that reached it: through a variable, a style sheet, or the colour scheme its text takes.
 */
function writeApps() {
  const plain = `:root { color-scheme: light dark } body { margin: 0; font: 16px system-ui;
    background: var(--q-color-surface, rgb(10, 120, 60)); color: var(--q-color-text, CanvasText) }`;
  const themed =
    'body { margin: 0; background: var(--q-color-surface); color: var(--q-color-text) }';
  for (const [appId, style] of /** @type {const} */ ([
    ['plain', plain],
    ['themed', themed],
  ])) {
    mkdirSync(join(DIR, appId), { recursive: true });
    const html = `<!doctype html><title>${appId}</title><style>${style}</style><p>${appId} app</p>`;
    writeFileSync(join(DIR, appId, 'index.html'), html);
  }
}

/**
 * Writes the brand theme: Qordia's default theme with its own id, product name and colours, and
 * an image for its logo, splash, app and tray icons.
 */
function writeBrand() {
  const folder = join(DIR, 'brand');
  cpSync(DEFAULT, folder, { recursive: true });
  const image = 'logo.png';
  copyFileSync('examples/branding/acme.png', join(folder, image));
  /** @type {unknown} */
  const manifest = JSON.parse(readFileSync(join(folder, 'qordia-theme.json'), 'utf8'));
  const assets = { logo: image, splash: image, appIcon: image, trayIcon: image };
  const brand = { id: 'acme.brand', name: 'Acme', productName: 'Acme Desk', assets };
  writeFileSync(
    join(folder, 'qordia-theme.json'),
    JSON.stringify({ .../** @type {object} */ (manifest), ...brand }),
  );
  for (const mode of /** @type {const} */ (['light', 'dark'])) {
    const file = join(folder, 'tokens', `${mode}.tokens.json`);
    /** @type {unknown} */
    const parsed = JSON.parse(readFileSync(file, 'utf8'));
    const tokens = /** @type {{ color: Tokens, chrome: { titleBar: Tokens } }} */ (parsed);
    tokens.color['surface'] = colour(BRAND[mode].surface);
    tokens.chrome.titleBar['background'] = colour(BRAND[mode].titleBar);
    writeFileSync(file, JSON.stringify(tokens));
  }
}

/** @typedef {Record<string, unknown>} Tokens */

/**
 * The token of the colour `hex`.
 * @param {string} hex `#rrggbb`
 */
function colour(hex) {
  const channels = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);
  return { $value: { colorSpace: 'srgb', components: channels, hex } };
}
