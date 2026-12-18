import type { Command } from 'commander';

import { deskFile } from '../desk';
import { serveApps, watchModules } from '../dev';
import { start, untilOneEnds } from '../process';
import { findRuntime } from '../runtime/find';

export function devCommands(program: Command): void {
  program
    .command('dev')
    .option('--manifest <file>', "the desk's manifest", 'qordia.json')
    .option('--runtime <program>', 'a runtime you built, unchecked, in place of the signed one')
    .description(
      'Opens the desk with each app on a dev server, which reloads it as you change it, and the ' +
        "runtime's inspector. Each module in a folder of the desk is built again as it changes, " +
        'and the desk reloads it. It writes qordia.dev.json beside the manifest, for those servers, ' +
        'and runs until the desk closes or Ctrl+C.',
    )
    .action(async (options: { manifest: string; runtime?: string }) => {
      const desk = deskFile(options.manifest);
      const program = options.runtime ?? (await findRuntime(desk.runtimeVersion)).program;
      const modules = await watchModules(desk.manifest);
      const { started, file } = await serveApps(desk.manifest).catch(async (error: unknown) => {
        await Promise.all(modules.map((module) => module.stop()));
        throw error;
      });
      const runtime = start(program, ['--dev', '--manifest', file]);
      process.exitCode = await untilOneEnds([runtime, ...modules, ...started]);
    });
}
