import type { Command } from 'commander';

import { addTheme } from '../add';
import { report } from './report';

export function addCommands(program: Command): void {
  program
    .command('add')
    .description('Add to a desk.')
    .command('theme')
    .argument('<package>', "a package's name, with a version or a tag if any")
    .option('--manifest <qordia.json>', "the desk's manifest", 'qordia.json')
    .description(
      "Checks the one version of the theme npm's registry lists as theme validate checks a folder, " +
        'then installs it where npm keeps the packages of the desk, with no install script run, and ' +
        "names it in the manifest's theme.source. A theme the runtime would refuse changes nothing, " +
        'and the command exits with 1.',
    )
    .action(async (spec: string, options: { manifest: string }) => {
      const { text, added } = await addTheme(spec, options.manifest);
      report(text, added);
    });
}
