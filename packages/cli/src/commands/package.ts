import { Option, type Command } from 'commander';

import { deskFile } from '../desk';
import { packageInstaller } from '../installer';
import { packageShared } from '../package';
import { findRuntime } from '../runtime/find';
import { report } from './report';

interface PackageOptions {
  manifest: string;
  out?: string;
  url?: string;
  key?: string;
  installer?: boolean;
  sign?: string;
}

export function packageCommands(program: Command): void {
  program
    .command('package')
    .option('--manifest <file>', "the desk's manifest", 'qordia.json')
    .option('--out <folder>', 'the folder to write, dist/web beside the manifest unless given')
    .option('--url <url>', 'where the folder will be published, for the link that opens it')
    .option('--key <file>', 'a private key from `qordia manifest keygen`, to sign it for --url')
    .addOption(
      new Option('--installer', 'write an installer of the desk and its runtime instead').conflicts(
        ['out', 'url', 'key'],
      ),
    )
    .option('--sign <command>', 'with --installer, the command that signs a file: {file}')
    .description(
      "Writes the desk for a web server: its manifest as it is, and each of the desk's files " +
        'it names, such as the built apps. Users with the Qordia runtime open it from there with ' +
        'the qordia:// link it prints, or the shortcuts it writes beside the folder. With ' +
        '--installer, it writes a setup program on Windows, or a disk image on macOS, that ' +
        "installs the desk with its runtime, in the desk's name.",
    )
    .action(async (options: PackageOptions) => {
      const desk = deskFile(options.manifest);
      if (options.installer !== true) {
        if (options.sign !== undefined)
          throw new Error('--sign signs an installer: give --installer');
        report((await packageShared(desk.manifest, options)).join('\n'), true);
        return;
      }
      // Each of the runtime's files hashed again, as an installer gives them to others.
      const find = () => findRuntime(desk.runtimeVersion, { hashes: true });
      report((await packageInstaller(desk.manifest, find, options.sign)).join('\n'), true);
    });
}
