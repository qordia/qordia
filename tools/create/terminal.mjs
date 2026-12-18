// Programs run as a person runs them in a terminal, for `run.mjs`: npm, npx and the CLI, in the
// environment of the computer it stands for.
import { ok } from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';

import { poll } from '../runtime/devtools.mjs';

export const WINDOWS = process.platform === 'win32';

/** @typedef {{ text: string }} Output */
/** @typedef {{ output: Output, ended: Promise<number | null>, stop: () => Promise<void> }} Running */

/**
 * The programs of a terminal whose environment is `env`.
 * @param {NodeJS.ProcessEnv} env
 */
export function terminal(env) {
  /**
   * Starts `command`: npm's own through a shell on Windows, where they are batch files, and
   * elsewhere in a process group of its own, which `running` ends as a whole.
   * @param {string} command
   * @param {string[]} args
   * @param {string} cwd
   * @param {Record<string, string>} extra
   * @param {'pipe' | 'inherit'} stdio
   */
  const spawnIn = (command, args, cwd, extra, stdio) =>
    spawn(command, args, {
      cwd,
      env: { ...env, ...extra },
      stdio: ['ignore', stdio, stdio],
      shell: WINDOWS && ['npm', 'npx'].includes(command),
      // NSIS's setup reads /D=… as it is, so it is not quoted.
      windowsVerbatimArguments: WINDOWS && args.some((arg) => arg.startsWith('/D=')),
      detached: !WINDOWS,
    });

  /**
   * Starts `command` with `args` in `cwd`, keeping what it prints. Its `stop` ends it with every
   * process it started, which Ctrl+C in its terminal would, and ending it alone does not on
   * Windows.
   * @param {string} command
   * @param {string[]} args
   * @param {string} cwd
   * @param {Record<string, string>} [extra]
   * @returns {Running}
   */
  const running = (command, args, cwd, extra = {}) => {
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
  };

  return {
    running,
    /**
     * Starts `npx qordia <args>` in `cwd`, with `extra` in its environment.
     * @param {string[]} args
     * @param {string} cwd
     * @param {Record<string, string>} [extra]
     */
    qordia: (args, cwd, extra) => running('npx', ['qordia', ...args], cwd, extra),
    /**
     * Runs `command` with `args` in `cwd`, as a person would in a terminal, and fails if it does.
     * @param {string} command
     * @param {string[]} args
     * @param {string} cwd
     */
    exec: async (command, args, cwd) => {
      const child = spawnIn(command, args, cwd, {}, 'inherit');
      /** @type {unknown[]} */
      const exited = await once(child, 'exit');
      const [code] = exited;
      ok(code === 0, `${command} ${args.join(' ')} failed (${String(code)})`);
    },
  };
}

/**
 * Calls `test` with what `run` prints while it runs, fails if it ends first, and stops it after.
 * @param {Running} run
 * @param {(output: Output) => Promise<unknown>} test
 */
export async function whileRunning(run, test) {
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
 * Waits until `output` shows `pattern`, for up to two minutes.
 * @param {Output} output
 * @param {RegExp} pattern
 */
export async function waitFor(output, pattern) {
  const seen = () => Promise.resolve(pattern.test(output.text) || undefined);
  try {
    await poll(seen, 120_000, String(pattern));
  } catch {
    throw new Error(`never saw ${String(pattern)} within 120 s, in:\n${output.text}`);
  }
}
