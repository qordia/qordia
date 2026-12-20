import type { Command } from 'commander';

import { validation } from '../validate';
import { report } from './report';

export function validateCommands(program: Command): void {
  program
    .command('validate')
    .option('--manifest <file>', "the desk's manifest", 'qordia.json')
    .option('--policy <file>', 'a file of machine policy to check instead, such as policy.json')
    .description(
      "Checks the desk's manifest, and the manifests of the modules in its folders, as the " +
        'runtime does, and tells each problem by file, line and column, with its fix and its ' +
        'docs. With --policy, it checks a file of machine policy, and says what each of its ' +
        'settings does. It exits with 1 on a problem.',
    )
    .action(async (options: { manifest: string; policy?: string }) => {
      const { text, ok } = await validation(options);
      report(text, ok);
    });
}
