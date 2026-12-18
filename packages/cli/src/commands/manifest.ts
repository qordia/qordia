import type { Command } from 'commander';

import { signDesk, writeKey } from '../sign';

export function manifestCommands(program: Command): void {
  const manifest = program
    .command('manifest')
    .description('Make the keys and signatures of signed desks.');
  manifest
    .command('keygen')
    .argument('<key.pem>')
    .description(
      'Writes a new signing key to key.pem, which must not exist yet, and prints its public part: ' +
        'the line to add to the ManifestSigningKeys policy. Keep key.pem secret, out of any repository.',
    )
    .action((key: string) => {
      console.log(writeKey(key));
    });
  manifest
    .command('sign')
    .argument('<qordia.json>')
    .requiredOption('--key <key.pem>', 'the key `qordia manifest keygen` wrote')
    .requiredOption(
      '--for <url>',
      'where the desk loads from: the folder it is in, ending in /, or its own URL. A desk on this ' +
        'computer is a file URL of its real path, such as file:///C:/Desks/trading/.',
    )
    .description(
      'Writes qordia.json.jws, the signature of qordia.json for a desk that loads from <url>.',
    )
    .action((file: string, options: { key: string; for: string }) => {
      console.log(`Wrote ${signDesk(options.key, options.for, file)}`);
    });
}
