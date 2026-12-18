import type { Command } from 'commander';

import { deskFile } from '../desk';
import { validateDesk, validatePolicy } from '../validate';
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
      if (options.policy !== undefined) {
        const { problems, settings } = await validatePolicy(options.policy);
        const set = settings.length === 0 ? ['It sets nothing Qordia knows.'] : settings;
        report([...problems, `${options.policy} sets:`, ...set].join('\n'), problems.length === 0);
        return;
      }
      const desk = deskFile(options.manifest);
      const problems = await validateDesk(desk.manifest);
      const ok = problems.length === 0;
      report(ok ? `${desk.manifest} has no problems.` : problems.join('\n'), ok);
    });
}
