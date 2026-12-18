import type { Command } from 'commander';

import { start, untilOneEnds } from '../process';
import { packageProgram } from '../storage';

export function storageCommands(program: Command): void {
  const storage = program
    .command('storage')
    .description('Run a storage service for a desk, and check any service against the protocol.');
  storage
    .command('serve')
    .requiredOption(
      '--provider <package>',
      'the provider package, such as @qordia/storage-postgres, or memory to keep nothing',
    )
    .option('--listen <host:port>', 'where it listens, 127.0.0.1:8787 unless QORDIA_LISTEN says')
    .description(
      'Starts @qordia/storage-server, which the desk installs, with the documents in the database ' +
        "of the provider's package, until Ctrl+C. It takes its other settings from the " +
        "environment: QORDIA_ISSUER and QORDIA_AUDIENCE, and the provider's own.",
    )
    .action(async (options: { provider: string; listen?: string }) => {
      const env: NodeJS.ProcessEnv = { ...process.env, QORDIA_STORAGE_PROVIDER: options.provider };
      if (options.listen !== undefined) env['QORDIA_LISTEN'] = options.listen;
      process.exitCode = await runPackage(
        '@qordia/storage-server',
        'qordia-storage-server',
        [],
        env,
      );
    });
  storage
    .command('test')
    .argument('<url>', "the service's URL")
    .argument('[options...]', 'more options for the tests, such as --bad-token <token>')
    .allowUnknownOption()
    .description(
      'Runs the Storage Protocol v1 tests of @qordia/storage-conformance, which the desk ' +
        'installs, against the service at <url>, with the access tokens of two users from ' +
        'QORDIA_TOKEN and QORDIA_OTHER_TOKEN. It says how each test went, and exits with 1 if ' +
        'one failed.',
    )
    .action(async (url: string, more: string[]) => {
      const args = ['--url', url, ...more];
      process.exitCode = await runPackage(
        '@qordia/storage-conformance',
        'storage-conformance',
        args,
      );
    });
}

/**
 * Runs the program `bin` of the package `name` installed here, with `args` and `env`, until it ends
 * or Ctrl+C, and gives its exit code.
 */
function runPackage(
  name: string,
  bin: string,
  args: readonly string[],
  env: NodeJS.ProcessEnv = process.env,
): Promise<number> {
  const program = packageProgram(process.cwd(), name, bin);
  return untilOneEnds([start(process.execPath, [program, ...args], { env })]);
}
