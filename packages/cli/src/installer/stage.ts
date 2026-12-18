/**
 * What an installer holds before it is packed: the runtime's files, and the desk in the folder
 * among the runtime's resources where it looks for an installed desk's `qordia.json`.
 */
import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import type { CheckedDesk } from '../engine';
import { clearOut, copy, filesOf } from '../package';
import type { Runtime } from '../runtime/resolve';

/** The folder among the runtime's resources where it looks for an installed desk. */
const DESK = 'desk';
/** The name the runtime looks for there. */
const MANIFEST = 'qordia.json';
/** The variable that holds the path of the file a command signs. */
const SIGNED = 'QORDIA_SIGNED_FILE';

/** A desk to install, with the runtime it names. */
export interface Staged {
  /** Its manifest's path. */
  readonly manifest: string;
  /** Its manifest's bytes, which are installed as they are. */
  readonly bytes: Uint8Array;
  readonly desk: CheckedDesk;
  readonly runtime: Runtime;
  /** The folder the installer is written in. */
  readonly dist: string;
  /** Signs the file it is given, if the user gave a command that signs. */
  readonly sign: (file: string) => void;
}

/**
 * Empties the folder `installer` in `dist`, if it is empty or a package wrote it, and copies the
 * runtime's files into its folder `name`. Returns that folder.
 */
export function copyRuntime({ runtime, dist }: Staged, name: string): string {
  const stage = join(dist, 'installer');
  clearOut(stage);
  const folder = join(stage, name);
  cpSync(runtime.folder, folder, { recursive: true });
  return folder;
}

/**
 * Copies the desk into the folder `desk` of `resources`, the runtime's, with its manifest as
 * `qordia.json`. Apart from the runtime's own modules, the desk's never count as the runtime's.
 */
export function copyDesk(staged: Staged, resources: string): void {
  const folder = join(resources, DESK);
  mkdirSync(folder, { recursive: true });
  for (const [from, to] of filesOf(staged.manifest, staged.desk, folder)) copy(from, to);
  writeFileSync(join(folder, MANIFEST), staged.bytes);
}

/** The PNG of the desk's `platform.icon`, if it has one on this computer. */
export function iconOf({ desk }: Staged): string | undefined {
  const icon = desk.local.find(({ path }) => path === 'platform.icon');
  return icon === undefined ? undefined : fileURLToPath(icon.url);
}

/** `name` as a file's name on any system: without the characters some refuse. */
export function fileName(name: string): string {
  return (
    withoutControls(name, '-')
      .replace(/[\\/:*?"<>|]/g, '-')
      .trim() || 'Desk'
  );
}

/** `text` with `by` for each control character, such as a line break. */
export function withoutControls(text: string, by: string): string {
  return Array.from(text, (char) => (char < ' ' ? by : char)).join('');
}

/** Runs `program` with `args`, showing what it prints; fails unless it succeeds. */
export function run(program: string, args: readonly string[]): void {
  const done = spawnSync(program, args, { stdio: 'inherit' });
  if (done.error !== undefined) throw done.error;
  if (done.status !== 0) {
    throw new Error(`${program} ${args.join(' ')} failed with ${String(done.status)}`);
  }
}

/**
 * What signs a file: `command`, with `{file}` where the file's path goes, run in the system's
 * shell; with no command, nothing.
 */
export function signer(command: string | undefined): (file: string) => void {
  if (command === undefined) return () => undefined;
  if (!command.includes('{file}')) {
    throw new Error(
      `--sign "${command}" does not name the file it signs: put {file} where it goes`,
    );
  }
  // The path reaches the shell in a variable, as the shell reads more into a desk's name, such as
  // `$(…)` or `%…%`, but nothing into a variable's value in quotes.
  const path = process.platform === 'win32' ? `"%${SIGNED}%"` : `"$${SIGNED}"`;
  return (file) => {
    const done = spawnSync(command.replaceAll('{file}', path), {
      shell: true,
      stdio: 'inherit',
      env: { ...process.env, [SIGNED]: file },
    });
    if (done.status !== 0) throw new Error(`${command} failed on ${file}`);
  };
}
