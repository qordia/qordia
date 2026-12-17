import type { Command } from 'commander';

import { deskFile } from '../desk';
import { serveApps } from '../dev';
import { start, untilOneEnds } from '../process';
import { findRuntime } from '../runtime/find';

export function devCommands(program: Command): void {
  program
    .command('dev')
    .option('--manifest <file>', "the desk's manifest", 'qordia.json')
    .option('--runtime <program>', 'a runtime you built, unchecked, in place of the signed one')
    .description(
      'Opens the desk with each app on a dev server, which reloads it as you change it, and the ' +
        "runtime's inspector. It writes qordia.dev.json beside the manifest, for those servers, " +
        'and runs until the desk closes or Ctrl+C.',
    )
    .action(async (options: { manifest: string; runtime?: string }) => {
      const desk = deskFile(options.manifest);
      const program = options.runtime ?? (await findRuntime(desk.runtimeVersion)).program;
      const { started, file } = await serveApps(desk.manifest);
      const runtime = start(program, ['--dev', '--manifest', file]);
      process.exitCode = await untilOneEnds([runtime, ...started]);
    });
}
