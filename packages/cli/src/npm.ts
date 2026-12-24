/** Running npm, which knows what a package holds. */
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';

/**
 * Runs npm with `args` in the folder `cwd`, with `env` added to its environment, and gives what it
 * prints. Throws if it fails.
 */
export type Npm = (args: readonly string[], cwd: string, env?: Record<string, string>) => string;

const WINDOWS = process.platform === 'win32';
/** The characters npm's arguments may hold: none a shell reads more into. */
const PLAIN = /^[\w@./:=+~-]+$/;

/**
 * npm itself. On Windows it is a batch file, which only a shell runs, so it refuses an argument
 * with any other character than {@link PLAIN}'s, running nothing, and has the shell look for npm
 * only on the path, never in the folder it runs in, such as a theme's being checked.
 */
export const npm: Npm = (args, cwd, env) =>
  execFileSync(...command(args), {
    ...how(cwd, env),
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  });

/** Runs npm with `args` in `cwd`, showing what it prints, as a terminal would. Fails if it does. */
export async function npmShown(args: readonly string[], cwd: string): Promise<void> {
  const child = spawn(...command(args), { ...how(cwd), stdio: 'inherit' });
  const [code] = (await once(child, 'exit')) as [number | null];
  if (code !== 0) throw new Error(`npm ${args.join(' ')} failed in ${cwd}`);
}

/**
 * The program and arguments that run npm with `args`, if none has a character a shell reads more
 * into. For Windows' shell they are one line, as Node.js warns of arguments given beside a shell.
 */
function command(args: readonly string[]): [string, readonly string[]] {
  const unsafe = args.find((arg) => !PLAIN.test(arg));
  if (unsafe !== undefined) {
    throw new Error(
      `npm is not run with ${JSON.stringify(unsafe)}, which a shell may read more into`,
    );
  }
  return WINDOWS ? [['npm', ...args].join(' '), []] : ['npm', args];
}

function how(cwd: string, env?: Record<string, string>) {
  return {
    cwd,
    env: { ...process.env, ...env, NoDefaultCurrentDirectoryInExePath: '1' },
    shell: WINDOWS,
  };
}

/**
 * The files npm packs of the package in `folder`, by their paths with `/` between folders. npm 12
 * prints the package under its name, and npm before it prints a list.
 */
export function packedFiles(folder: string, run: Npm): string[] {
  const printed = run(['pack', '--dry-run', '--json', '--ignore-scripts'], folder);
  const each = JSON.parse(printed) as Record<string, { files: { path: string }[] }>;
  const [packed] = Object.values(each);
  return packed?.files.map((file) => file.path) ?? [];
}
