// The other programs the tests of the runtime start and stop: the CLI, servers, PowerShell and Python.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { join, resolve } from 'node:path';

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
export function powershellEnv() {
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

/** A port that was free a moment ago. */
export async function freePort() {
  const server = createServer();
  const port = await listen(server);
  server.close();
  return port;
}
