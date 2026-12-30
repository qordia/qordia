// Builds the runtime as CI does, and runs it for a test with its DevTools open. Windows only: the
// tests drive the webviews over WebView2's DevTools protocol.
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, openSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { setTimeout as sleep } from 'node:timers/promises';
import { join, resolve } from 'node:path';

import { DEBUG, buildRuntime, runtimeProgram } from '../release/build.mjs';
import { Unanswered, poll } from './devtools.mjs';
import { freePort, powershell, run } from './programs.mjs';
import { printStacks } from './stacks.mjs';

/** The Tauri identifier of the runtime, which each desk's own one starts with. */
export const IDENTIFIER = 'app.qordia.desktop';
/** Where the runtime keeps its logs, audit files and crash dumps, beside the desks' own folders. */
export const KEPT =
  process.platform === 'darwin'
    ? join(homedir(), 'Library', 'Application Support', IDENTIFIER)
    : join(process.env['LOCALAPPDATA'] ?? '', IDENTIFIER);
/** How long a desk with `autosaveSeconds` 5 takes to save itself, in ms: five seconds, and one for its pages. */
export const AUTOSAVE = 7_000;
/** The runtime that `build` makes: on macOS in its app. */
export const RUNTIME =
  process.platform === 'darwin'
    ? join(DEBUG.folder, 'bundle', 'macos', runtimeProgram('darwin'))
    : join(DEBUG.folder, runtimeProgram(process.platform));
const WEBVIEW2_POLICIES = 'HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2';

/** Builds the runtime CI uploads, so the tests run what ships, for a test that needs WebView2. */
export function build() {
  if (process.platform !== 'win32') {
    console.error('This needs WebView2, so it runs on Windows only for now.');
    process.exit(2);
  }
  buildRuntime();
}

/**
 * The folders where the runtime and WebView2 keep the files of the local desk `id`.
 * @param {string} id
 */
export function deskFolders(id) {
  const desk = `${IDENTIFIER}.${id}`;
  const roots = [process.env['LOCALAPPDATA'], process.env['APPDATA']];
  return roots.flatMap((root) =>
    root && readdirSync(root).includes(desk) ? [join(root, desk)] : [],
  );
}

/**
 * Deletes the files of the local desk `id`: its layouts, its state and what its pages stored, the key
 * of the first two, and its users' sessions, so it starts as on a new computer.
 * @param {string} id
 */
export function forget(id) {
  forgetKey(id);
  forgetSessions(id);
  for (const folder of deskFolders(id)) {
    rmSync(folder, { recursive: true, force: true, maxRetries: 5 });
  }
}

/**
 * Takes the key of the file of the local desk `id` from the user's Credential Manager, if it has one.
 * @param {string} id
 */
export function forgetKey(id) {
  spawnSync('cmdkey', [`/delete:store:${id}.Qordia`]);
}

/**
 * Takes the sessions kept for the local desk `id` from the user's Credential Manager. Each is named
 * after the desk, its sign-in provider and its client id there.
 * @param {string} id
 */
function forgetSessions(id) {
  const { stdout } = spawnSync('cmdkey', ['/list'], { encoding: 'utf8' });
  for (const [, named] of stdout.matchAll(/:target=(.+\.Qordia)\r?$/gm)) {
    if (named?.startsWith(`${id} `)) {
      // `cmdkey` takes a name with spaces only with the quotes inside its argument.
      spawnSync('cmdkey', [`/delete:"${named}"`], { windowsVerbatimArguments: true });
    }
  }
}

/** Whether the user's Credential Manager holds what it is given, which that of a batch logon may not. */
export function holdsSecrets() {
  const given = spawnSync('cmdkey', ['/generic:qordia-test', '/user:qordia-test', '/pass:test']);
  spawnSync('cmdkey', ['/delete:qordia-test']);
  return given.status === 0;
}

/**
 * Says that `checks` did not run and `why`, and in CI also where the run is summed up.
 * @param {string} checks
 * @param {string} why
 */
export function notRun(checks, why) {
  console.log(`${checks}: not all checks ran. ${why}`);
  if (process.env['GITHUB_ACTIONS']) {
    console.log(`::warning title=${checks} checks not run::${why}`);
  }
}

/**
 * A desk: the file of its manifest, or a URL and the file that is served there.
 * @typedef {string | { url: string, file: string }} Desk
 */

/**
 * Starts the runtime on `desk`, with its log in the file `log`, and `flags` such as `--headless`.
 * Returns the port of its DevTools.
 * @param {Desk} desk
 * @param {string} log
 * @param {Record<string, string>} [env]
 * @param {string[]} [flags]
 */
export async function launch(desk, log, env, flags = []) {
  const { port, env: debugging } = await debuggable();
  const out = openSync(log, 'w');
  const child = spawn(
    RUNTIME,
    ['--manifest', typeof desk === 'string' ? desk : desk.url, ...flags],
    { env: { ...process.env, ...debugging, ...env }, stdio: ['ignore', out, out] },
  );
  /** @type {Promise<number | null>} */
  const ended = new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('exit', resolve);
  });
  const exited = ended.then((code) => {
    // The runtime is single-instance: a second one hands its arguments over and quits.
    throw new Error(`the runtime quit (${String(code)}); is another one running? See ${log}`);
  });
  exited.catch(() => undefined);
  return {
    port,
    pid: child.pid ?? 0,
    /** Ends with its exit code once it ends. */
    ended,
    /** Fails once it ends. */
    exited,
    stop: async () => {
      child.removeAllListeners('exit');
      if (child.kill()) {
        // Until then, it has its files open.
        await once(child, 'exit');
      }
      await webViewQuit(desk);
    },
  };
}

/** A free port for the DevTools of the runtime's pages, and the environment that opens them there. */
export async function debuggable() {
  const port = await freePort();
  const args = `--remote-debugging-port=${String(port)}`;
  webview2Policy('AdditionalBrowserArguments', args);
  return { port, env: { WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: args } };
}

/**
 * Sets WebView2's policy `name` for the runtime to `value`, or takes it away, on CI's runner alone:
 * it is an administrator, for whom WebView2 ignores its variables, such as
 * `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, but not its policies.
 * @param {string} name
 * @param {string} [value]
 */
export function webview2Policy(name, value) {
  if (!process.env['GITHUB_ACTIONS'] || process.platform !== 'win32') return;
  const key = [`${WEBVIEW2_POLICIES}\\${name}`, '/v', 'qordia-shell.exe', '/f'];
  run('reg', value === undefined ? ['delete', ...key] : ['add', ...key, '/d', value], '.');
}

/**
 * Ends the process that watches the runtime `pid`, which it starts as the desk opens, so that the
 * runtime does not start again after it crashes. Returns how many it ended.
 * @param {number} pid
 */
export function unwatch(pid) {
  // The one that writes the crash dump is started with no argument.
  return stopRuntimes(` AND ParentProcessId=${String(pid)}`, '*--manifest*').length;
}

/**
 * Ends every process of the runtime on `desk`, such as one that was started again, and returns their
 * ids.
 * @param {string} desk
 */
export function stopDesk(desk) {
  return stopRuntimes('', `*--manifest*${desk}*`);
}

/**
 * Ends the runtime's processes that `filter`, more of a WMI filter, and `like`, a pattern of their
 * command line, find, and returns their ids.
 * @param {string} filter
 * @param {string} like
 */
function stopRuntimes(filter, like) {
  const ids = powershell(
    `${runtimeProcesses(filter, like)} | ForEach-Object { Stop-Process -Force -ErrorAction SilentlyContinue $_.ProcessId; $_.ProcessId }`,
  );
  return ids.split(/\s+/).filter((id) => id !== '');
}

/**
 * The PowerShell that lists the runtime's processes that WMI's `filter`, beside the program's name,
 * and the command line `like` find.
 * @param {string} filter
 * @param {string} like
 */
export function runtimeProcesses(filter, like) {
  return `Get-CimInstance Win32_Process -Filter "Name='qordia-shell.exe'${filter}" | Where-Object { $_.CommandLine -like '${like}' }`;
}

/** What tells WebView2's browser process among those that `webViewProcesses` lists. */
export const BROWSER = "$_.CommandLine -notlike '*--type=*'";

/**
 * The PowerShell that lists WebView2's processes of the desk `id`. Each has the folder of the desk's
 * profile in its command line.
 * @param {string} id
 */
export function webViewProcesses(id) {
  const profile = `\\${IDENTIFIER}.${id}\\EBWebView`;
  return `Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like '*${profile}*' }`;
}

/**
 * Waits until WebView2 has quit after the runtime on `desk`: until then, it has the desk's files
 * open, and changes some of them. It quits a while after its DevTools do: up to half a minute
 * after a runtime that ended at once, as when its user logs off.
 * @param {Desk} desk
 */
export async function webViewQuit(desk) {
  /** @type {unknown} */
  const manifest = JSON.parse(readFileSync(typeof desk === 'string' ? desk : desk.file, 'utf8'));
  const { id } = /** @type {{ platform: { id: string } }} */ (manifest).platform;
  // A desk from a URL is named after its origin too.
  const named = typeof desk === 'string' ? id : `${id}.*`;
  const running = `@(${webViewProcesses(named)}).Count`;
  const quit = () => Promise.resolve(powershell(running).trim() === '0' || undefined);
  await poll(quit, 45_000, 'WebView2 did not quit');
}

/**
 * Runs `test` against the runtime on `desk`, started with `flags`, with the port of its DevTools and
 * its process id. Then ends the runtime, as a power cut would.
 * @template T
 * @param {Desk} desk
 * @param {string} log
 * @param {(port: number, pid: number) => Promise<T>} test
 * @param {Record<string, string>} [env]
 * @param {string[]} [flags]
 * @returns {Promise<T>}
 */
export async function drive(desk, log, test, env, flags) {
  const runtime = await launch(desk, log, env, flags);
  let failed = false;
  try {
    return await Promise.race([test(runtime.port, runtime.pid), runtime.exited]);
  } catch (error) {
    failed = true;
    printEnd(log);
    if (error instanceof Unanswered) printStacks(runtime.pid);
    throw error;
  } finally {
    // Once the test has failed, why is what matters.
    await runtime.stop().catch((/** @type {unknown} */ error) => {
      if (!failed) throw error;
      console.error(error);
    });
  }
}

/**
 * Runs `before` against the runtime on `desk`, as `drive` does, then waits up to a minute for the
 * runtime to end by itself, as after a crash or when the user logs off. Returns its exit code, and
 * how many ms it took after `before`.
 * @param {string} desk
 * @param {string} log
 * @param {(port: number, pid: number) => Promise<unknown>} before
 * @param {Record<string, string>} [env]
 * @param {string[]} [flags]
 * @returns {Promise<{ code: number | null, took: number }>}
 */
export async function ended(desk, log, before, env, flags) {
  const runtime = await launch(desk, log, env, flags);
  try {
    await Promise.race([before(runtime.port, runtime.pid), runtime.exited]);
    const since = Date.now();
    // Not a reason to wait, once the runtime has ended.
    const late = sleep(60_000, undefined, { ref: false }).then(() => {
      throw new Error('the runtime did not end');
    });
    const code = await Promise.race([runtime.ended, late]);
    const took = Date.now() - since;
    await webViewQuit(desk);
    return { code, took };
  } catch (error) {
    printEnd(log);
    await runtime.stop();
    throw error;
  }
}

/**
 * Writes `policy` into `dir` as the machine policy of the run `name`, and returns what the
 * runtime's environment needs to read it.
 * @param {string} dir
 * @param {string} name
 * @param {object} policy
 */
export function testPolicy(dir, name, policy) {
  const file = resolve(dir, `${name}-policy.json`);
  writeFileSync(file, JSON.stringify(policy));
  return { QORDIA_TEST_POLICY: file };
}

/**
 * The manifest entry of an app whose page `writeDesk` writes.
 * @param {string} appId
 */
export function testApp(appId) {
  return { appId, title: appId, type: 'web', details: { url: `${appId}/index.html` } };
}

/**
 * The manifest of the desk `id`, named `name`, that opens the apps `appIds` as it starts, each with
 * the page `writeDesk` writes.
 * @param {string} id
 * @param {string} name
 * @param {string[]} appIds
 */
export function startingDesk(id, name, appIds) {
  return {
    platform: { id, name, startWorkspace: 'one' },
    apps: appIds.map(testApp),
    workspaces: [{ id: 'one', title: 'One', apps: appIds.map((appId) => ({ appId })) }],
  };
}

/**
 * The manifest of the desk `id`, named `name`, of one app, which may sign its user out, whose user
 * signs in at `issuer`, and whose state service is at `url`.
 * @param {string} id
 * @param {string} name
 * @param {string} issuer
 * @param {string} url
 */
export function signedInDesk(id, name, issuer, url) {
  return {
    platform: { id, name, startWorkspace: 'all' },
    auth: { issuer, clientId: 'desk', scopes: ['profile', 'state'] },
    apps: [{ ...testApp('chart'), permissions: ['auth.signOut'] }],
    workspaces: [{ id: 'all', title: 'All', apps: [{ appId: 'chart' }] }],
    state: { remote: { url, scopes: ['state'] } },
  };
}

/**
 * Writes `manifest` to the folder `dir`, with `page` for each app, and returns its path.
 * @param {string} dir
 * @param {{ apps: { appId: string }[] }} manifest
 * @param {string} [page]
 */
export function writeDesk(dir, manifest, page = '<!doctype html><title>Test</title>') {
  for (const { appId } of manifest.apps) {
    mkdirSync(`${dir}/${appId}`, { recursive: true });
    writeFileSync(`${dir}/${appId}/index.html`, page);
  }
  writeFileSync(`${dir}/qordia.json`, JSON.stringify(manifest));
  return `${dir}/qordia.json`;
}

/**
 * Prints the end of `log`, which in CI goes with the runner and says why a window did not open.
 * @param {string} log
 */
function printEnd(log) {
  const lines = readFileSync(log, 'utf8').trimEnd().split('\n').slice(-40);
  console.error(`The end of the runtime's log, ${log}:\n${lines.join('\n')}`);
}
