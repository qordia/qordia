// `node tools/create/run.mjs <folder>`: M8's acceptance, on a computer with Node.js and no Rust, from
// what `tools/release/pack.mjs` packed into <folder> (CI's build job packs it, and `pnpm test:create`
// packs it here first). It works outside this repository, so that nothing of it is found, with npm's
// cache, the runtime's and a registry of its own:
// 1. Rust is not on the PATH: the folders that hold cargo are taken off it, and cargo must not run.
// 2. `npx create-qordia@latest` makes a desk, and `qordia dev` opens its two apps, linked: on Windows
//    a click in one shows in the other. Timed, from the first command. Desks in Vue and Svelte
//    build too.
// 3. `qordia add extension --node` adds an extension that the desk starts, with nothing compiled,
//    beside an app and a module `qordia add` makes. `qordia validate` and `qordia doctor` pass, and
//    `qordia diagnostics` writes its zip.
// 4. `qordia package` writes the desk for a web server, and the runtime opens it from there.
// 5. `qordia package --installer` writes an installer, which installs a desk that opens.
// 6. Without the runtime's optional package, the CLI downloads the runtime from the mirror.
// 7. A runtime changed after it was signed is refused, and the CLI says why.
// The registry and the mirror are servers in this process, so every program it runs is awaited, and
// never run synchronously.
import { match, ok } from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, extname, join, resolve } from 'node:path';

import { evaluate, page, poll, until } from '../runtime/devtools.mjs';
import { debuggable } from '../runtime/launch.mjs';
import { serveFolder, stopAll, tar, untar } from '../runtime/programs.mjs';
import { serveRegistry } from './registry.mjs';

const [from] = process.argv.slice(2);
if (from === undefined) {
  console.error('Usage: node tools/create/run.mjs <folder packed by tools/release/pack.mjs>');
  process.exit(2);
}
const PACKED = resolve(from);
const WINDOWS = process.platform === 'win32';
/** The two apps a new desk has, by their ids and titles. */
const APPS = ['watchlist', 'details'];
const TITLES = ['Watchlist', 'Details'];
const FIVE_MINUTES = 5 * 60_000;

const work = mkdtempSync(join(process.env['RUNNER_TEMP'] ?? tmpdir(), 'qordia-create-'));
const registry = await serveRegistry(join(PACKED, 'packages'));
const mirror = await serveFolder(join(PACKED, 'mirror'));
const env = cleanEnvironment(registry.url);
/** @type {(() => Promise<unknown>)[]} */
const stops = [registry.stop, mirror.stop];
try {
  noRust();
  const desk = await createAndRun();
  // A desk on a web server has no extensions, so another desk gets one.
  await addExtension(await othersBuild());
  await shared(desk);
  await installer(desk);
  await tampered(await downloaded());
  console.log('Every check of M8 passed, with no Rust on the PATH.');
} finally {
  await stopAll(stops);
}

/**
 * The environment of a computer that has only Node.js: no folder with cargo on the PATH, npm's cache
 * and the runtime's in the work folder, and npm's registry at `registry`.
 * @param {string} registry
 */
function cleanEnvironment(registry) {
  const pathName = Object.keys(process.env).find((name) => name.toLowerCase() === 'path') ?? 'PATH';
  const folders = (process.env[pathName] ?? '').split(delimiter);
  const rust = (/** @type {string} */ folder) =>
    folder !== '' && ['cargo', 'rustc'].some((tool) => existsSync(join(folder, program(tool))));
  return {
    ...process.env,
    [pathName]: folders.filter((folder) => !rust(folder)).join(delimiter),
    npm_config_registry: registry,
    npm_config_cache: join(work, 'npm-cache'),
    npm_config_audit: 'false',
    npm_config_fund: 'false',
    npm_config_update_notifier: 'false',
    QORDIA_CACHE_DIR: join(work, 'qordia-cache'),
    QORDIA_RUNTIME_MIRROR: '',
    QORDIA_LOG: 'info',
  };
}

/** @param {string} name */
function program(name) {
  return WINDOWS ? `${name}.exe` : name;
}

function noRust() {
  const cargo = spawnSync('cargo', ['--version'], { env, stdio: 'ignore' });
  const error = /** @type {NodeJS.ErrnoException | undefined} */ (cargo.error);
  ok(error?.code === 'ENOENT', 'cargo is still on the PATH');
  console.log('1. cargo is not on the PATH.');
}

/** Makes a desk with `npx create-qordia@latest`, and opens its linked apps with `qordia dev`. */
async function createAndRun() {
  const started = Date.now();
  await exec('npx', ['--yes', 'create-qordia@latest', 'my-desk', '--template', 'react'], work);
  const desk = join(work, 'my-desk');
  const { port, env: debugging } = await debuggable();
  await whileRunning(qordia(['dev'], desk, debugging), async (output) => {
    await launched(output);
    if (WINDOWS) await linked(port);
  });
  const took = Date.now() - started;
  console.log(`2. Created, and two linked apps ran, in ${String(Math.round(took / 1000))} s.`);
  ok(took < FIVE_MINUTES, 'it took more than five minutes');
  return desk;
}

/**
 * Clicks an instrument in the first app over DevTools on `port`, and waits for the second to show it.
 * @param {number} port
 */
async function linked(port) {
  // On dev servers, the pages' URLs do not name the apps, so their titles find them.
  const [first, second] = await Promise.all(TITLES.map((title) => page(port, title, 60_000)));
  ok(first !== undefined && second !== undefined);
  // An app enables its buttons once it has joined the channel and listens on it.
  const linkedUp = `document.querySelector('button[data-ticker="MSFT"]')?.disabled === false`;
  await Promise.all([first, second].map((app) => until(app, linkedUp, 60_000)));
  await evaluate(first, `document.querySelector('button[data-ticker="MSFT"]').click()`);
  await until(second, `document.querySelector('output')?.textContent.includes('MSFT')`, 30_000);
}

/** Makes a desk in each framework the test does not run, and builds its apps. Returns the last. */
async function othersBuild() {
  let desk = '';
  for (const framework of ['vue', 'svelte']) {
    const name = `${framework}-desk`;
    desk = join(work, name);
    await exec('npx', ['create-qordia@latest', name, '--template', framework], work);
    await exec('npm', ['run', 'build'], desk);
  }
  console.log('   Desks in Vue and Svelte built.');
  return desk;
}

/**
 * Adds an extension, an app and a module to `desk`, checks it and the computer, and runs it with
 * them: on Windows, the module's page shows it activated.
 * @param {string} desk
 */
async function addExtension(desk) {
  // The last installs the desk's packages for all three.
  const later = '--no-install';
  await exec('npx', ['qordia', 'add', 'extension', 'pricer', '--node', later], desk);
  await exec('npx', ['qordia', 'add', 'app', 'blotter', '--template', 'vanilla', later], desk);
  await exec('npx', ['qordia', 'add', 'module', 'channel-log'], desk);
  await exec('npx', ['qordia', 'validate'], desk);
  await exec('npx', ['qordia', 'doctor'], desk);
  const { port, env: debugging } = await debuggable();
  await whileRunning(qordia(['dev'], desk, debugging), async (output) => {
    await waitFor(output, /extension joined[^\n]*pricer/);
    if (WINDOWS) await activated(port, 'channel-log');
  });
  console.log('3. The Node.js extension, app and module `qordia add` made ran on the desk.');
  const zip = join(work, 'diagnostics.zip');
  await exec('npx', ['qordia', 'diagnostics', zip], desk);
  ok(statSync(zip).size > 0, 'qordia diagnostics wrote no zip');
  console.log('   `qordia doctor` passed, and `qordia diagnostics` wrote its zip.');
}

/**
 * Waits until the page of the module `name` shows what the template's writes once its `activate`
 * ran, over DevTools on `port`. A module's page is at `module-<its id, with - for .>.localhost`.
 * @param {number} port
 * @param {string} name
 */
async function activated(port, name) {
  const module = await page(port, `-${name}.localhost`, 60_000);
  const shows = `/Waiting for an instrument|Shared:/.test(document.body.textContent)`;
  await until(module, shows, 60_000);
}

/** @param {string} desk */
async function shared(desk) {
  const site = await serveFolder(join(desk, 'dist', 'web'));
  stops.push(site.stop);
  await exec('npm', ['run', 'package', '--', '--url', site.url], desk);
  const shortcut = readdirSync(join(desk, 'dist')).find((file) => extname(file) === '.url');
  match(readFileSync(join(desk, 'dist', shortcut ?? ''), 'utf8'), /qordia:\/\/launch\?manifest=/);
  await whileRunning(qordia(['run', '--manifest', `${site.url}qordia.json`], desk), launched);
  console.log('4. The desk ran from a web server, as `qordia package` wrote it.');
}

/** @param {string} desk */
async function installer(desk) {
  await exec('npm', ['run', 'package', '--', '--installer'], desk);
  const dist = join(desk, 'dist');
  const setup = readdirSync(dist).find((file) => /\.(exe|dmg)$/.test(file));
  ok(setup !== undefined, 'qordia package --installer wrote no installer');
  const into = join(work, 'installed');
  const installed = WINDOWS
    ? await installWindows(join(dist, setup), into)
    : await installMac(join(dist, setup), into);
  await whileRunning(running(installed, [], desk), launched);
  if (WINDOWS) await exec(join(into, 'uninstall.exe'), ['/S'], into);
  console.log(`5. ${setup} installed a desk that ran.`);
}

/**
 * Installs the desk with its setup program `setup` into `into`, for this user and without a word,
 * and returns the program it installed.
 * @param {string} setup
 * @param {string} into
 */
async function installWindows(setup, into) {
  // NSIS takes /D only as the last argument, unquoted.
  await exec(setup, ['/S', `/D=${into}`], work);
  const exe = readdirSync(into).find((file) => file.endsWith('.exe') && file !== 'uninstall.exe');
  ok(exe !== undefined, 'the installer installed no program');
  return join(into, exe);
}

/**
 * Copies the app out of the disk image `dmg` into `into`, as a user drags it, and returns its
 * program.
 * @param {string} dmg
 * @param {string} into
 */
async function installMac(dmg, into) {
  const mounted = join(work, 'mounted');
  await exec('hdiutil', ['attach', dmg, '-nobrowse', '-mountpoint', mounted], work);
  try {
    const app = readdirSync(mounted).find((file) => file.endsWith('.app'));
    ok(app !== undefined, 'the disk image holds no app');
    cpSync(join(mounted, app), join(into, app), { recursive: true });
    const macOS = join(into, app, 'Contents', 'MacOS');
    const [named] = readdirSync(macOS);
    return join(macOS, named ?? '');
  } finally {
    await exec('hdiutil', ['detach', mounted], work);
  }
}

/**
 * Installs the CLI without its optional packages, so it downloads the runtime from the mirror.
 * Returns the desk.
 */
async function downloaded() {
  const name = 'no-runtime-package';
  await exec('npx', ['create-qordia@latest', name, '--template', 'vanilla'], work);
  const desk = join(work, name);
  // As where npm left the runtime's optional package out. Not with `--omit=optional`, which leaves
  // out the native binding of Vite's bundler too, so that no desk's apps start.
  const ours = join(desk, 'node_modules', '@qordia');
  const runtimes = readdirSync(ours).filter((each) => each.startsWith('runtime-'));
  ok(runtimes.length === 1, `npm installed ${String(runtimes.length)} runtime packages, not 1`);
  for (const each of runtimes) rmSync(join(ours, each), { recursive: true });
  const fresh = { QORDIA_CACHE_DIR: join(work, 'downloaded'), QORDIA_RUNTIME_MIRROR: mirror.url };
  await whileRunning(qordia(['dev'], desk, fresh), launched);
  console.log('6. Without the optional package, the CLI downloaded the runtime from the mirror.');
  return desk;
}

/**
 * A runtime with one file changed after it was signed, and one with its statement changed, each
 * refused when the desk `desk` starts.
 * @param {string} desk
 */
async function tampered(desk) {
  await refused(desk, 'a file', tamperFile);
  await refused(desk, 'its statement', tamperStatement);
  console.log('7. A runtime changed after it was signed was refused, with why.');
}

/**
 * Checks that `qordia run` in `desk` refuses the runtime of a mirror that `change` changed.
 * @param {string} desk
 * @param {string} what
 * @param {(release: string) => void} change
 */
async function refused(desk, what, change) {
  const copy = mkdtempSync(join(work, 'tampered-'));
  cpSync(join(PACKED, 'mirror'), copy, { recursive: true });
  const [tag = ''] = readdirSync(copy);
  change(join(copy, tag));
  const served = await serveFolder(copy);
  const failed = qordia(['run'], desk, {
    QORDIA_CACHE_DIR: join(copy, 'cache'),
    QORDIA_RUNTIME_MIRROR: served.url,
  });
  // A runtime wrongly trusted runs until stopped, and stopping it on Windows ends it with 1 too.
  const trusted = { ran: false };
  const timeout = setTimeout(() => {
    trusted.ran = true;
    void failed.stop();
  }, 120_000);
  const code = await failed.ended;
  clearTimeout(timeout);
  await served.stop();
  ok(!trusted.ran && code === 1, `a runtime with ${what} changed was not refused`);
  const [why] = /[^\n]*failed verification[^\n]*/.exec(failed.output.text) ?? [];
  ok(why !== undefined, `the CLI did not say why it refused a runtime with ${what} changed`);
  console.log(`   With ${what} changed: ${why.trim()}`);
}

/**
 * Changes one byte of the program in the runtime's package in the release folder `release`.
 * @param {string} release
 */
function tamperFile(release) {
  const { platforms } = statementIn(release);
  const [runtime] = Object.values(platforms);
  const tarball = readdirSync(release).find((file) => file.endsWith('.tgz'));
  ok(tarball !== undefined && runtime !== undefined);
  const unpacked = join(release, 'unpacked');
  mkdirSync(unpacked);
  untar(join(release, tarball), unpacked);
  const changed = join(unpacked, 'package', 'runtime', runtime.program);
  writeFileSync(changed, Buffer.concat([readFileSync(changed), Buffer.from([0])]));
  tar(unpacked, 'package', join(release, tarball));
}

/**
 * Changes a hash in the statement in the release folder `release`, leaving its signature as it was.
 * @param {string} release
 */
function tamperStatement(release) {
  const file = join(release, statementFile(release));
  const text = readFileSync(file, 'utf8');
  const flip = (/** @type {string} */ _, /** @type {string} */ digit) =>
    `"sha256": "${digit === '0' ? '1' : '0'}`;
  const changed = text.replace(/"sha256": "(.)/, flip);
  ok(changed !== text);
  writeFileSync(file, changed);
}

/** @param {string} release */
function statementFile(release) {
  const file = readdirSync(release).find((each) => each.endsWith('.json'));
  ok(file !== undefined, `${release} holds no statement`);
  return file;
}

/**
 * The statement in the release folder `release`.
 * @param {string} release
 */
function statementIn(release) {
  /** @type {unknown} */
  const parsed = JSON.parse(readFileSync(join(release, statementFile(release)), 'utf8'));
  return /** @type {{ platforms: Record<string, { program: string }> }} */ (parsed);
}

/** @typedef {{ text: string }} Output */
/** @typedef {{ output: Output, ended: Promise<number | null>, stop: () => Promise<void> }} Running */

/**
 * Calls `test` with what `run` prints while it runs, fails if it ends first, and stops it after.
 * @param {Running} run
 * @param {(output: Output) => Promise<unknown>} test
 */
async function whileRunning(run, test) {
  const quit = run.ended.then((code) => {
    throw new Error(`it quit (${String(code)}):\n${run.output.text}`);
  });
  quit.catch(() => undefined);
  try {
    await Promise.race([test(run.output), quit]);
  } finally {
    await run.stop();
  }
}

/**
 * Waits until `output` shows that both apps opened.
 * @param {Output} output
 */
async function launched(output) {
  for (const app of APPS) {
    await waitFor(output, new RegExp(`app\\.launched app="${app}"`));
  }
}

/**
 * @param {Output} output
 * @param {RegExp} pattern
 */
async function waitFor(output, pattern) {
  const seen = () => Promise.resolve(pattern.test(output.text) || undefined);
  try {
    await poll(seen, 120_000, String(pattern));
  } catch {
    throw new Error(`never saw ${String(pattern)} within 120 s, in:\n${output.text}`);
  }
}

/**
 * Starts `npx qordia <args>` in `cwd`, with `extra` in its environment.
 * @param {string[]} args
 * @param {string} cwd
 * @param {Record<string, string>} [extra]
 */
function qordia(args, cwd, extra) {
  return running('npx', ['qordia', ...args], cwd, extra);
}

/**
 * Starts `command` with `args` in `cwd`, keeping what it prints. Its `stop` ends it with every
 * process it started, which Ctrl+C in its terminal would, and ending it alone does not on Windows.
 * @param {string} command
 * @param {string[]} args
 * @param {string} cwd
 * @param {Record<string, string>} [extra]
 * @returns {Running}
 */
function running(command, args, cwd, extra = {}) {
  const child = spawnIn(command, args, cwd, extra, 'pipe');
  const output = { text: '' };
  for (const stream of [child.stdout, child.stderr]) {
    stream?.on('data', (chunk) => {
      output.text += String(chunk);
    });
  }
  /** @type {Promise<number | null>} */
  const ended = new Promise((done) => child.once('exit', done));
  const stop = async () => {
    if (child.exitCode !== null || child.pid === undefined) return;
    if (WINDOWS) {
      spawnSync('taskkill', ['/T', '/F', '/PID', String(child.pid)], { stdio: 'ignore' });
    } else {
      process.kill(-child.pid, 'SIGTERM');
    }
    await ended;
  };
  return { output, ended, stop };
}

/**
 * Runs `command` with `args` in `cwd`, as a person would in a terminal, and fails if it does.
 * @param {string} command
 * @param {string[]} args
 * @param {string} cwd
 */
async function exec(command, args, cwd) {
  const child = spawnIn(command, args, cwd, {}, 'inherit');
  /** @type {unknown[]} */
  const exited = await once(child, 'exit');
  const [code] = exited;
  ok(code === 0, `${command} ${args.join(' ')} failed (${String(code)})`);
}

/**
 * Starts `command`: npm's own through a shell on Windows, where they are batch files, and elsewhere
 * in a process group of its own, which `running` ends as a whole.
 * @param {string} command
 * @param {string[]} args
 * @param {string} cwd
 * @param {Record<string, string>} extra
 * @param {'pipe' | 'inherit'} stdio
 */
function spawnIn(command, args, cwd, extra, stdio) {
  return spawn(command, args, {
    cwd,
    env: { ...env, ...extra },
    stdio: ['ignore', stdio, stdio],
    shell: WINDOWS && ['npm', 'npx'].includes(command),
    // NSIS's setup reads /D=… as it is, so it is not quoted.
    windowsVerbatimArguments: WINDOWS && args.some((arg) => arg.startsWith('/D=')),
    detached: !WINDOWS,
  });
}
