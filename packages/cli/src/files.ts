import { randomUUID } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, renameSync, rmSync, statSync } from 'node:fs';
import { dirname, isAbsolute, join, relative, sep } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

import { applyEdits, modify } from 'jsonc-parser';

/** Whether `path` is the folder `folder` or inside it. */
export function isInside(folder: string, path: string): boolean {
  const from = relative(folder, path);
  return from !== '..' && !from.startsWith(`..${sep}`) && !isAbsolute(from);
}

/** `folder` and the folders above it, though not the root of a drive, as the runtime walks. */
export function above(folder: string): string[] {
  const folders = [];
  for (let at = folder; dirname(at) !== at; at = dirname(at)) {
    folders.push(at);
  }
  return folders;
}

/**
 * The folder of the npm package `name` in the nearest `node_modules` at or above `folder`, as
 * Node.js and the runtime find it, if any.
 */
export function installedFolder(folder: string, name: string): string | undefined {
  return above(folder)
    .map((at) => join(at, 'node_modules', name))
    .find(isFolder);
}

function isFolder(path: string): boolean {
  return statSync(path, { throwIfNoEntry: false })?.isDirectory() === true;
}

/** The system's own tar: on Windows the one in System32, which reads a zip and `C:` as a drive. */
export function systemTar(): string {
  return process.platform === 'win32'
    ? join(process.env['SystemRoot'] ?? 'C:\\Windows', 'System32', 'tar.exe')
    : 'tar';
}

/**
 * Every file below `folder`, by its path from it with `/` between folders, in order, leaving out
 * each file and folder whose name `skip` gives. Fails on anything else that is neither a file nor a
 * folder, such as a link, and past `most` files or folders.
 */
export function filesBelow(
  folder: string,
  most: number,
  skip: (name: string) => boolean = () => false,
): string[] {
  const files: string[] = [];
  const folders = [''];
  for (let next = folders.pop(); next !== undefined; next = folders.pop()) {
    for (const entry of readdirSync(join(folder, next), { withFileTypes: true })) {
      const path = next === '' ? entry.name : `${next}/${entry.name}`;
      if (skip(entry.name)) continue;
      if (entry.isDirectory()) {
        folders.push(path);
      } else if (entry.isFile()) {
        files.push(path);
      } else {
        throw new Error(`${join(folder, path)} is neither a file nor a folder`);
      }
      if (files.length > most || folders.length > most) {
        throw new Error(`${folder} holds more than ${String(most)} files`);
      }
    }
  }
  return files.sort();
}

/** Whether `value`, from JSON, is an object. */
export function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/**
 * `text`, a JSON file, with `value` at `path`, the rest kept as it is written. With `insert`, the
 * last of `path` is an index of an array, `-1` for its end, to insert `value` at.
 */
export function editedJson(
  text: string,
  path: readonly (string | number)[],
  value: unknown,
  insert = false,
): string {
  const formattingOptions = { insertSpaces: true, tabSize: 2, eol: '\n' };
  const options = { formattingOptions, isArrayInsertion: insert };
  return applyEdits(text, modify(text, [...path], value, options));
}

/** How often, and how far apart, a move is tried again: ten seconds in all. */
const MOVE_TRIES = 50;
const MOVE_WAIT_MS = 200;
/** What Windows answers while a virus scanner still reads a program just written. */
const BUSY = new Set(['EPERM', 'EACCES', 'EBUSY']);

/**
 * Moves the folder `from` to `to`, in place of the folder there, which is removed only once `from`
 * is in its place, and is put back if `from` cannot move.
 */
export async function moveFolder(from: string, to: string): Promise<void> {
  const old = `${to}.${randomUUID()}`;
  const had = existsSync(to);
  if (had) await renamed(to, old);
  try {
    await renamed(from, to);
  } catch (error) {
    if (had) renameSync(old, to);
    throw error;
  }
  removeFolder(old);
}

/**
 * Renames `from` to `to`. On Windows a scanner reads a program just written for a while, and until
 * it is done neither the program's folder nor a folder above it can move, so it is tried again for
 * a while.
 */
async function renamed(from: string, to: string): Promise<void> {
  for (let tried = 1; tried <= MOVE_TRIES; tried += 1) {
    try {
      renameSync(from, to);
      return;
    } catch (error) {
      const busy = BUSY.has((error as NodeJS.ErrnoException).code ?? '');
      if (!busy || tried === MOVE_TRIES) throw error;
      await sleep(MOVE_WAIT_MS);
    }
  }
}

/**
 * Has `fill` write a new folder beside `folder`, then moves it in place of `folder`, so `folder` is
 * as it was or whole, never half written. The new folder goes if `fill` fails.
 */
export async function intoFolder(
  folder: string,
  fill: (staging: string) => void | Promise<void>,
): Promise<void> {
  const staging = `${folder}.${randomUUID()}`;
  try {
    mkdirSync(staging, { recursive: true });
    await fill(staging);
    await moveFolder(staging, folder);
  } finally {
    removeFolder(staging);
  }
}

/** Removes `folder`, if it is there, trying again for a while as {@link moveFolder} does. */
export function removeFolder(folder: string): void {
  rmSync(folder, {
    recursive: true,
    force: true,
    maxRetries: MOVE_TRIES,
    retryDelay: MOVE_WAIT_MS,
  });
}
