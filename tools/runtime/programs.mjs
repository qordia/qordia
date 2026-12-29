// The other programs the tests of the runtime start and stop: the CLI, servers, PowerShell and Python.
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { once } from 'node:events';
import { createReadStream, existsSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { createServer as createHttpServer } from 'node:http';
import { createServer } from 'node:net';
import { extname, join, resolve, sep } from 'node:path';

import { poll } from './devtools.mjs';

/** The CLI, as `pnpm --filter @qordia/cli build` makes it. */
export const CLI = 'packages/cli/dist/cli.js';

/**
 * Runs `qordia` with `args`, and returns what it prints. Throws if it fails.
 * @param {string[]} args
 */
export function qordia(...args) {
  return execFileSync(process.execPath, [CLI, ...args], { encoding: 'utf8' });
}

/**
 * Waits until something answers at `url`, which `child`, named `name`, serves. If `child` quits
 * first, fails at once, and points to `log`.
 * @param {import('node:child_process').ChildProcess} child
 * @param {string} name
 * @param {string} url
 * @param {string} log
 */
export async function serves(child, name, url, log) {
  const answered = () =>
    fetch(url).then(
      (answer) => answer.ok || undefined,
      () => undefined,
    );
  await started(
    child,
    name,
    () => poll(answered, 30_000, `${name} did not start`),
    () => log,
  );
}

/**
 * Waits for `ready` while `child`, named `name`, runs: if it exits first, fails at once, saying
 * `why`, rather than when `ready` gives up. Stops it when it fails.
 * @param {import('node:child_process').ChildProcess} child
 * @param {string} name
 * @param {() => Promise<unknown>} ready
 * @param {() => string} why
 */
export async function started(child, name, ready, why) {
  /** @type {Promise<never>} */
  const exited = new Promise((_, fail) => {
    child.once('error', fail);
    child.once('exit', (code) => {
      fail(new Error(`${name} quit (${String(code)}):\n${why()}`));
    });
  });
  exited.catch(() => undefined);
  try {
    await Promise.race([ready(), exited]);
  } catch (error) {
    child.kill();
    throw error;
  }
}

/**
 * The environment of Windows PowerShell, without `PSModulePath`: under PowerShell 7, as in CI, that
 * names 7's modules, which Windows PowerShell would load in place of its own, and then it has no
 * `Cert:` drive.
 */
function powershellEnv() {
  return Object.fromEntries(
    Object.entries(process.env).filter(([name]) => name.toLowerCase() !== 'psmodulepath'),
  );
}

/**
 * Runs the PowerShell `script` in Windows PowerShell, and returns what it prints.
 * @param {string} script
 */
export function powershell(script) {
  const args = ['-NoProfile', '-NonInteractive', '-Command', script];
  return execFileSync('powershell', args, { encoding: 'utf8', env: powershellEnv() });
}

/**
 * Suspends every thread of the processes `ids`, a PowerShell list of their ids, so they no longer
 * respond: for `ms` ms if given, else for good.
 * @param {string} ids
 * @param {number} [ms]
 */
export function suspend(ids, ms) {
  const resume =
    ms === undefined
      ? ''
      : `try { Start-Sleep -Milliseconds ${String(ms)} }
         finally { foreach ($it in $all) { [void][Qordia.Native]::NtResumeProcess($it.Handle) } }`;
  powershell(`
    Add-Type -Namespace Qordia -Name Native -MemberDefinition '
      [DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr process);
      [DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr process);'
    $all = Get-Process -Id (@(${ids}) | Select-Object -Unique)
    foreach ($it in $all) { [void][Qordia.Native]::NtSuspendProcess($it.Handle) }
    ${resume}`);
}

/**
 * Starts the PowerShell `script` in Windows PowerShell, which reads what it is written and says what it
 * prints.
 * @param {string} script
 */
export function startPowershell(script) {
  return spawn('powershell', ['-NoProfile', '-Command', script], {
    stdio: ['pipe', 'pipe', 'inherit'],
    env: powershellEnv(),
  });
}

/**
 * Starts the PowerShell `script` in Windows PowerShell, and waits until it says something. It then has
 * to wait for a line. Returns what it said, and what gives it the line and waits until it ends.
 * @param {string} script
 */
export async function heldPowershell(script) {
  const child = startPowershell(script);
  let said = '';
  const says = async () => {
    const data = /** @type {unknown[]} */ (await once(child.stdout, 'data'));
    said = String(data[0]).trim();
  };
  await started(child, 'PowerShell', says, () => 'see above');
  const go = async () => {
    const gone = once(child, 'exit');
    child.stdin.end('\n');
    await gone;
  };
  return { said, go };
}

/**
 * Runs each of `stops` in turn as a test ends, even after one fails, and logs those that fail.
 * @param {(() => unknown)[]} stops
 */
export async function stopAll(stops) {
  for (const stop of stops) {
    try {
      await stop();
    } catch (error) {
      console.error('cannot stop what the test started:', error);
    }
  }
}

/**
 * Downloads `url`, which must be `what`, as its SHA-256 is `sha256` in hex.
 * @param {string} url
 * @param {string} sha256
 * @param {string} what
 */
export async function downloadChecked(url, sha256, what) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: ${String(response.status)}`);
  const bytes = Buffer.from(await response.arrayBuffer());
  const hash = createHash('sha256').update(bytes).digest('hex');
  if (hash !== sha256.toLowerCase()) {
    throw new Error(`${url} is not ${what}, as its SHA-256 is ${hash}`);
  }
  return bytes;
}

/**
 * @param {string} command
 * @param {string[]} args
 * @param {string} cwd
 */
export function run(command, args, cwd) {
  // npm and pnpm are batch files on Windows, which only a shell runs. The arguments are fixed.
  const shell = command !== 'git' && process.platform === 'win32';
  execFileSync(command, args, { cwd, stdio: 'inherit', shell });
}

/**
 * Unpacks the `.tgz` `file` into the folder `into`, all of it or only `members`.
 * @param {string} file
 * @param {string} into
 * @param {string[]} members
 */
export function untar(file, into, ...members) {
  execFileSync(systemTar(), ['-xzf', file, '-C', into, ...members]);
}

/**
 * Packs `member` of the folder `from` into the `.tgz` `file`.
 * @param {string} from
 * @param {string} member
 * @param {string} file
 */
export function tar(from, member, file) {
  execFileSync(systemTar(), ['-czf', file, '-C', from, member]);
}

/**
 * The system's own tar: on Windows the one in System32, which also unpacks a zip as people's
 * computers do, and not Git's GNU tar, which reads `C:` as the name of a host.
 */
export function systemTar() {
  const windows = `${process.env['SystemRoot'] ?? 'C:\\Windows'}\\System32\\tar.exe`;
  return process.platform === 'win32' ? windows : 'tar';
}

/**
 * Starts `server` on a free port of 127.0.0.1, and returns the port.
 * @param {import('node:net').Server} server
 * @returns {Promise<number>}
 */
export function listen(server) {
  return new Promise((ready, fail) => {
    server.once('error', fail);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      if (typeof address === 'object' && address) {
        ready(address.port);
      } else {
        fail(new Error('the server has no port'));
      }
    });
  });
}

/**
 * The Python of the virtual environment in `dir`, which it makes if need be, with the packages
 * that the file `requirements` names, installed again when that file changes.
 * @param {string} dir
 * @param {string} requirements
 */
export function venv(dir, requirements) {
  const windows = process.platform === 'win32';
  const python = resolve(dir, windows ? 'Scripts/python.exe' : 'bin/python');
  const wanted = readFileSync(requirements, 'utf8');
  const installed = join(dir, 'requirements.txt');
  if (!existsSync(python)) {
    // Clears what CI's cache keeps of `target`, which is part of an environment without its Python.
    const create = ['-m', 'venv', '--clear', dir];
    execFileSync(windows ? 'python' : 'python3', create, { stdio: 'inherit' });
  } else if (existsSync(installed) && readFileSync(installed, 'utf8') === wanted) {
    return python;
  }
  const pip = ['-m', 'pip', 'install', '--quiet', '--disable-pip-version-check'];
  execFileSync(python, [...pip, '-r', requirements], { stdio: 'inherit' });
  writeFileSync(installed, wanted);
  return python;
}

/** @type {Record<string, string>} */
const TYPES = {
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.json': 'application/json',
  '.map': 'application/json',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
};

/**
 * Serves the files of the folder `root` on a free port of 127.0.0.1, as a web server would. Returns
 * its URL, ending in /, a function that stops it, and the paths asked for so far, which a caller
 * may empty.
 * @param {string} root
 */
export async function serveFolder(root) {
  const folder = resolve(root);
  /** @type {string[]} */
  const asked = [];
  const server = createHttpServer((request, response) => {
    asked.push(request.url ?? '/');
    const path = within(folder, request.url ?? '/');
    if (path === undefined || !existsSync(path) || !statSync(path).isFile()) {
      response.writeHead(404).end();
      return;
    }
    const type = TYPES[extname(path)] ?? 'application/octet-stream';
    response.writeHead(200, { 'content-type': type, 'cache-control': 'no-store' });
    createReadStream(path).pipe(response);
  });
  const url = `http://127.0.0.1:${String(await listen(server))}/`;
  return { url, stop: () => stopServer(server), asked };
}

/**
 * The file under `root` that a request for `url` names, or nothing for a path outside it.
 * @param {string} root
 * @param {string} url
 */
function within(root, url) {
  try {
    const { pathname } = new URL(url, 'http://127.0.0.1');
    const path = resolve(root, `.${decodeURIComponent(pathname)}`);
    return path.startsWith(root + sep) ? path : undefined;
  } catch {
    // A malformed escape.
    return undefined;
  }
}

/**
 * Stops `server`, once what it is answering has ended.
 * @param {import('node:net').Server} server
 * @returns {Promise<void>}
 */
export function stopServer(server) {
  return new Promise((stopped) => {
    server.close(() => {
      stopped();
    });
  });
}

/** A port that was free a moment ago. */
export async function freePort() {
  const server = createServer();
  const port = await listen(server);
  server.close();
  return port;
}
