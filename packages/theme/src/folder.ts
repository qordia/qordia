/** A theme's folder, read with Node's file system as the runtime reads one. */
import {
  closeSync,
  fstatSync,
  lstatSync,
  openSync,
  opendirSync,
  readSync,
  realpathSync,
} from 'node:fs';
import { isAbsolute, join, relative, sep } from 'node:path';

/** A theme's folder, as the engine reads it. */
export interface Folder {
  /**
   * JSON: `[{ "path", "bytes" }]` of every file below the folder, links as files, `null` past `max`
   * files and folders, or why a folder cannot be listed, as a string.
   */
  list(max: number): string;
  /**
   * Up to `max + 1` bytes of the file at `path`, or `undefined` unless it is a regular file that
   * links do not lead out of the folder.
   */
  read(path: string, max: number): Uint8Array | undefined;
}

/**
 * The theme's folder at `path`, or only the files `only` names of it, such as those npm packs.
 * Throws when there is no folder.
 */
export function nodeFolder(path: string, only?: readonly string[]): Folder {
  const root = realpathSync(path);
  const named = only === undefined ? undefined : new Set(only);
  return {
    list: (max) => {
      try {
        return JSON.stringify(only === undefined ? list(root, max) : listOnly(root, only, max));
      } catch (error) {
        return JSON.stringify((error as Error).message);
      }
    },
    read: (file, max) => (named?.has(file) === false ? undefined : read(root, file, max)),
  };
}

/** The files `only` names below `root`, or `null` when they and their folders are over `max`. */
function listOnly(root: string, only: readonly string[], max: number): Listed[] | null {
  const folders = new Set(only.flatMap(foldersOf));
  if (only.length + folders.size > max) {
    return null;
  }
  return only.map((path) => ({ path, bytes: lstatSync(join(root, path)).size }));
}

/** The folders the file at `path` is in, such as `a` and `a/b` for `a/b/c.json`. */
function foldersOf(path: string): string[] {
  const names = path.split('/').slice(0, -1);
  return names.map((_, n) => names.slice(0, n + 1).join('/'));
}

/** A file, by its path with `/` between folders, and its size in bytes. */
interface Listed {
  path: string;
  bytes: number;
}

/** Every file below the folder `root`, or `null` past `max` files and folders. */
function list(root: string, max: number): Listed[] | null {
  const files: Listed[] = [];
  const folders = [''];
  let left = max;
  for (let next = folders.pop(); next !== undefined; next = folders.pop()) {
    const folder = opendirSync(join(root, next));
    try {
      for (let entry = folder.readSync(); entry !== null; entry = folder.readSync()) {
        left -= 1;
        if (left < 0) {
          return null;
        }
        const path = next === '' ? entry.name : `${next}/${entry.name}`;
        if (entry.isDirectory()) {
          folders.push(path);
        } else {
          files.push({ path, bytes: lstatSync(join(root, path)).size });
        }
      }
    } finally {
      folder.closeSync();
    }
  }
  return files;
}

function read(root: string, path: string, max: number): Uint8Array | undefined {
  try {
    const real = realpathSync(join(root, path));
    if (!inside(root, real) || !lstatSync(real).isFile()) {
      return undefined;
    }
    const file = openSync(real, 'r');
    try {
      const bytes = Buffer.alloc(Math.min(fstatSync(file).size, max + 1));
      return bytes.subarray(0, readSync(file, bytes, 0, bytes.length, 0));
    } finally {
      closeSync(file);
    }
  } catch {
    return undefined;
  }
}

/** Whether the path `real` is below the folder `root`. */
function inside(root: string, real: string): boolean {
  const below = relative(root, real);
  return below !== '' && below !== '..' && !below.startsWith(`..${sep}`) && !isAbsolute(below);
}
