import { InvalidArgumentError, type Command } from 'commander';

import { packExtension, type Binary } from '../extension';

export function extensionCommands(program: Command): void {
  program
    .command('extension')
    .description('Package out-of-process extensions.')
    .command('pack')
    .argument('[folder]', 'the extension, by default this folder', '.')
    .requiredOption(
      '--bin <platform=file>',
      "a binary of the extension, for its platform, Node.js's name for it such as win32-x64. " +
        'Give one for each platform.',
      binaries,
    )
    .requiredOption('--out <folder>', 'where to write the packages')
    .description(
      'Writes the npm packages of the extension in folder whose program is a binary: one for each ' +
        "--bin, which npm installs only on its platform, then the extension's own, which lists them " +
        'as optional dependencies and names them in its qordia-module.json.',
    )
    .action(async (folder: string, options: { bin: Binary[]; out: string }) => {
      const written = await packExtension(folder, options.bin, options.out);
      console.log(`Wrote ${String(written.length)} packages. Publish them in this order:`);
      console.log(written.map((each) => `  npm publish ${each}`).join('\n'));
    });
}

/** Adds the binary that `value`, `<platform>=<file>`, names to those before it. */
function binaries(value: string, before: Binary[] | undefined): Binary[] {
  const at = value.indexOf('=');
  if (at <= 0)
    throw new InvalidArgumentError('give it as <platform>=<file>, such as win32-x64=pricer.exe');
  return [...(before ?? []), { platform: value.slice(0, at), file: value.slice(at + 1) }];
}
