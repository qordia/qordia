import type { Command } from 'commander';

import { deskManifest } from '../desk';
import { start, untilOneEnds } from '../process';
import { findRuntime } from '../runtime/find';

export function runCommands(program: Command): void {
  program
    .command('run')
    .option('--manifest <file or url>', "the desk's manifest", 'qordia.json')
    .option('--headless', "with no windows: the desk's apps and extensions run, unseen")
    .description(
      'Opens the desk with the runtime, as its users see it: with no dev servers and no ' +
        'inspector. It runs until the desk closes or Ctrl+C, and exits as the runtime does.',
    )
    .action(async (options: { manifest: string; headless?: boolean }) => {
      const desk = deskManifest(options.manifest);
      const runtime = await findRuntime(desk.runtimeVersion);
      const args = [
        '--manifest',
        desk.manifest,
        ...(options.headless === true ? ['--headless'] : []),
      ];
      process.exitCode = await untilOneEnds([start(runtime.program, args)]);
    });
}
