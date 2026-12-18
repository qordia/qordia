import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';

import type { Command } from 'commander';

import { deskManifest } from '../desk';
import { findRuntime } from '../runtime/find';

/** How long the runtime has to write the diagnostics. */
const WAIT_MS = 5 * 60_000;

export function diagnosticsCommands(program: Command): void {
  program
    .command('diagnostics')
    .argument('[file]', 'the zip to write, qordia-diagnostics-<time>.zip unless given')
    .option('--manifest <file or url>', "the desk's manifest, as when it starts", 'qordia.json')
    .description(
      "Writes the desk's diagnostics with the runtime it names: a zip of its logs, crash dumps, " +
        'policy and manifest, with no secret in it, for those who support the desk. It opens no ' +
        "desk, so it works when the desk does not start, and prints the runtime's answer: where " +
        'the zip is, or why it could not write it.',
    )
    .action(async (file: string | undefined, options: { manifest: string }) => {
      const desk = deskManifest(options.manifest);
      const runtime = await findRuntime(desk.runtimeVersion);
      const time = new Date().toISOString().replace(/[:.]/g, '-');
      const zip = resolve(file ?? `qordia-diagnostics-${time}.zip`);
      const args = ['--diagnostics', zip, '--manifest', desk.manifest];
      // With stderr a pipe, the runtime, a windowed program on Windows, answers there, not in a
      // dialog.
      const ran = spawnSync(runtime.program, args, {
        encoding: 'utf8',
        stdio: ['ignore', 'ignore', 'pipe'],
        timeout: WAIT_MS,
      });
      if ((ran.error as NodeJS.ErrnoException | undefined)?.code === 'ETIMEDOUT') {
        throw new Error(`the runtime wrote no diagnostics in ${String(WAIT_MS / 60_000)} minutes`);
      }
      if (ran.error !== undefined) throw ran.error;
      process.stderr.write(ran.stderr);
      if (ran.signal !== null) throw new Error(`the runtime was ended by ${ran.signal}`);
      process.exitCode = ran.status ?? 1;
    });
}
