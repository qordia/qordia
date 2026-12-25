// The `qordia` command: commander parses it, and each group's module in `commands/` adds its own
// commands, which call the services beside it. Groups are made with `.command()`, which passes on
// the root's settings, and not with `addCommand()`, which does not.
import { Command, CommanderError } from 'commander';

import { addCommands } from './commands/add';
import { removeCommands } from './commands/agent';
import { auditCommands } from './commands/audit';
import { createCommands } from './commands/create';
import { devCommands } from './commands/dev';
import { diagnosticsCommands } from './commands/diagnostics';
import { doctorCommands } from './commands/doctor';
import { extensionCommands } from './commands/extension';
import { keyCommands } from './commands/key';
import { manifestCommands } from './commands/manifest';
import { mcpCommands } from './commands/mcp';
import { packageCommands } from './commands/package';
import { runCommands } from './commands/run';
import { storageCommands } from './commands/storage';
import { themeCommands } from './commands/theme';
import { validateCommands } from './commands/validate';
import { verifyCommands } from './commands/verify';

/**
 * Runs `qordia` with `args`. Exits with 2 if they are no command, as commander says, and with 1 if
 * the command fails, which it says on one line that names the command.
 */
export async function main(args: readonly string[]): Promise<void> {
  const root = new Command('qordia')
    .description('Make, run, check and package Qordia desks, with Node.js alone.')
    .showHelpAfterError('(Add --help to the command for how to use it.)')
    .exitOverride();
  createCommands(root);
  devCommands(root);
  runCommands(root);
  packageCommands(root);
  validateCommands(root);
  doctorCommands(root);
  diagnosticsCommands(root);
  manifestCommands(root);
  auditCommands(root);
  verifyCommands(root);
  themeCommands(root);
  storageCommands(root);
  addCommands(root);
  removeCommands(root);
  keyCommands(root);
  extensionCommands(root);
  mcpCommands(root);
  let running = root;
  root.hook('preAction', (_, action) => {
    running = action;
  });
  try {
    await root.parseAsync(args, { from: 'user' });
  } catch (error) {
    if (error instanceof CommanderError) {
      // A command that fails with commander's `error()` gives its own code. Help asked for is
      // not a mistake.
      const own = error.code === 'commander.error' || error.exitCode === 0;
      process.exitCode = own ? error.exitCode : 2;
      return;
    }
    console.error(`${fullName(running)}: ${(error as Error).message}`);
    process.exitCode = 1;
  }
}

/** The name of `command` as it is typed, such as `qordia manifest sign`. */
function fullName(command: Command): string {
  const names = [command.name()];
  for (let parent = command.parent; parent !== null; parent = parent.parent) {
    names.unshift(parent.name());
  }
  return names.join(' ');
}
