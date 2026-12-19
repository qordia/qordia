// Opening desks through a launcher, and finding which runtime each runs on, for `pnpm
// test:launcher`. Windows only.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { openSync, readFileSync } from 'node:fs';

import { runtimeProcesses } from '../runtime/launch.mjs';
import { powershell } from '../runtime/programs.mjs';

/** How long a launcher may take to open a desk, fetching its runtime first. */
const OPENS_IN = 5 * 60_000;

/**
 * Runs the launcher `program` with `args` and `env`, until it ends, writing what it says to `log`,
 * and gives that. Fails unless it ends well.
 * @param {string} program
 * @param {string[]} args
 * @param {NodeJS.ProcessEnv} env
 * @param {string} log
 */
export async function launched(program, args, env, log) {
  const out = openSync(log, 'w');
  const child = spawn(program, args, { env, stdio: ['ignore', out, out], timeout: OPENS_IN });
  /** @type {unknown[]} */
  const exit = await once(child, 'exit');
  const [code] = exit;
  const written = readFileSync(log, 'utf8');
  if (code !== 0) throw new Error(`${program} ended with ${String(code)}:\n${written}`);
  return written;
}

/**
 * The processes of the runtime that `manifest` runs on, started by a launcher, with the folder whose
 * `runtimes` holds each, the user's or the installer's, and its version.
 * @param {string} manifest
 */
export function running(manifest) {
  const processes = runtimeProcesses('', `*--manifest*${manifest}*--from-launcher*`);
  const found = powershell(
    `${processes} | ForEach-Object { "$($_.ProcessId) $($_.ExecutablePath)" }`,
  );
  return found
    .split(/\r?\n/)
    .filter((line) => line !== '')
    .map((line) => {
      const [pid = '', ...path] = line.split(' ');
      const [, keptIn = '', version = ''] =
        /^(.*)\\runtimes\\([^\\]+)\\/i.exec(path.join(' ')) ?? [];
      return { pid: Number(pid), keptIn, version };
    });
}

/**
 * The one version of the runtime that `manifest` runs on, and the folder whose `runtimes` holds it.
 * @param {string} manifest
 */
export function runsOn(manifest) {
  const runs = running(manifest);
  const [first] = runs;
  const same = runs.every((run) => run.keptIn === first?.keptIn && run.version === first.version);
  if (first === undefined || !same) throw new Error(`${manifest} runs on ${JSON.stringify(runs)}`);
  return { keptIn: first.keptIn, version: first.version };
}
