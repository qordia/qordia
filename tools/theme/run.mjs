// `pnpm test:theme`: runs one desk on the real runtime, first in Qordia's default theme, then with
// a brand theme named in its manifest, with nothing rebuilt between. It checks that every module
// page, app page and title bar takes the theme's colours, and the splash its product name and
// image, and that axe finds no problem in the desk's own pages. It checks that the user's mode
// reaches every page live, with none reloaded, and that an app with `theme.inject` `off` renders
// exactly as before, its page captured and compared pixel for pixel, even on a desk in the other
// mode, and that a theme that holds code is left out. Each run starts with the desk forgotten, so no
// user's choice carries over. Windows only. See docs/theming.md.
import { deepEqual, equal, ok } from 'node:assert/strict';
import { copyFileSync, cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { problems } from '../accessibility/axe.mjs';
import { call, closed, command, evaluate, openApp, page, until } from '../runtime/devtools.mjs';
import { build, drive, forget, testApp } from '../runtime/launch.mjs';
import { windowShows } from '../runtime/window.mjs';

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
  startedDark: window.__startedDark,
})`;

/** What the splash shows: its title, and its image's name and file. */
const SPLASH = `(({ alt, src }) => [document.title, alt, new URL(src).pathname])(document.images[0])`;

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
  deepEqual(forced.plain, before.plain, "the page with `inject` `off` left the system's scheme");
  equal(forced.shot, before.shot);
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
    await closed(port, '/splash', 10_000);
    const opening = MODULES.map((id) => page(port, `module-qordia-${id}.localhost`, 60_000));
    const modules = await Promise.all(opening);
    const desk = { pid, targets: [themed, ...modules] };
    const state = /** @type {{ mode: string }} */ (await call(themed, 'get_theme'));
    ok(state.mode === 'light' || state.mode === 'dark', `the desk shows ${state.mode}`);
    const mode = /** @type {Mode} */ (state.mode);
    await shows(desk, expected(mode));
    for (const target of modules) {
      equal(await problems(target, target.url), 0);
    }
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
  await windowShows(pid, 'themed', 10, colours.titleBar);
}

/**
 * Switches the user's mode to the other one, then back to the system's, from the themed app's
 * page. Each time every page and the title bar take the brand's colours of the new mode, with no
 * page loaded again, and the plain app's page stays as it was.
 * @param {{ pid: number, targets: Page[], mode: Mode, themed: Page, plain: Page }} desk
 */
async function checkLive(desk) {
  const { mode, themed, targets, plain } = desk;
  const all = [...targets, plain];
  const before = await evaluate(plain, PLAIN);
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
  deepEqual(await evaluate(plain, PLAIN), before, 'the plain app follows the desk');
}

/**
 * What the plain app's page shows, and an image of it.
 * @param {Page} plain
 */
async function plainPage(plain) {
  const state = await evaluate(plain, PLAIN);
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
 * Checks that the brand desk's splash shows the theme's image, named for it. The runtime keeps the
 * splash up for this, as a quick computer opens the desk before the splash has loaded.
 */
async function splash() {
  forget(ID);
  writeManifest({ source: './brand' });
  const read = async (/** @type {number} */ port) => {
    const target = await page(port, '/splash', 60_000);
    await until(target, 'document.images[0]?.naturalWidth > 0', 10_000);
    deepEqual(await evaluate(target, SPLASH), ['Acme Desk', 'Acme Desk', '/logo.png']);
    equal(await problems(target, 'The splash'), 0);
  };
  const env = { QORDIA_TEST_SPLASH: 'keep' };
  await drive(join(DIR, 'qordia.json'), join(DIR, 'splash.log'), read, env);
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
    const html = `<!doctype html><title>${appId}</title><style>${style}</style><p>${appId} app</p>
      <script>window.__startedDark = matchMedia('(prefers-color-scheme: dark)').matches</script>`;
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
