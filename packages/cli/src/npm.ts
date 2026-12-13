/** Running npm, which knows what a package holds. */
import { execFileSync } from 'node:child_process';

/**
 * Runs npm with `args` in the folder `cwd`, with `env` added to its environment, and gives what it
 * prints. Throws if it fails.
 */
export type Npm = (args: readonly string[], cwd: string, env?: Record<string, string>) => string;

/** The characters npm's arguments may hold: none a shell reads more into. */
const PLAIN = /^[\w@./:=+~-]+$/;

/**
 * npm itself. On Windows it is a batch file, which only a shell runs, so it refuses an argument
 * with any other character than {@link PLAIN}'s, running nothing, and has the shell look for npm
 * only on the path, never in the folder it runs in, such as a theme's being checked.
 */
export const npm: Npm = (args, cwd, env) => {
  const unsafe = args.find((arg) => !PLAIN.test(arg));
  if (unsafe !== undefined) {
    throw new Error(
      `npm is not run with ${JSON.stringify(unsafe)}, which a shell may read more into`,
    );
  }
  return execFileSync('npm', args, {
    cwd,
    env: { ...process.env, ...env, NoDefaultCurrentDirectoryInExePath: '1' },
    encoding: 'utf8',
    shell: process.platform === 'win32',
    stdio: ['ignore', 'pipe', 'pipe'],
  });
};

/** The files npm packs of the package in `folder`, by their paths with `/` between folders. */
export function packedFiles(folder: string, run: Npm): string[] {
  const printed = run(['pack', '--dry-run', '--json', '--ignore-scripts'], folder);
  const [packed] = JSON.parse(printed) as { files: { path: string }[] }[];
  return packed?.files.map((file) => file.path) ?? [];
}
