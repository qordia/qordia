/** Running npm, which knows what a package holds. */
import { execFileSync } from 'node:child_process';

/** Runs npm with `args` in the folder `cwd` and gives what it prints. Throws if it fails. */
export type Npm = (args: readonly string[], cwd: string) => string;

/**
 * npm itself. On Windows it is a batch file, which only a shell runs, so no argument may hold text
 * a shell reads as more than one word.
 */
export const npm: Npm = (args, cwd) =>
  execFileSync('npm', args, {
    cwd,
    encoding: 'utf8',
    shell: process.platform === 'win32',
    stdio: ['ignore', 'pipe', 'pipe'],
  });

/** The files npm packs of the package in `folder`, by their paths with `/` between folders. */
export function packedFiles(folder: string, run: Npm): string[] {
  const printed = run(['pack', '--dry-run', '--json', '--ignore-scripts'], folder);
  const [packed] = JSON.parse(printed) as { files: { path: string }[] }[];
  return packed?.files.map((file) => file.path) ?? [];
}
