import { resolve } from 'node:path';

import type { Command } from 'commander';

import { deskManifest } from '../desk';
import { ask } from '../runtime/ask';
import { findRuntime } from '../runtime/find';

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
      ask(runtime.program, args, { minutes: 5 });
    });
}
