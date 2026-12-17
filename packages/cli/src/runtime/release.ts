/**
 * What a release of the runtime publishes, as its pipeline writes it: the statement of every file of
 * the runtime for each platform, and its signature. Each platform's npm package holds both, as
 * `qordia-runtime.json` and `qordia-runtime.json.jws`, beside the runtime's folder `runtime/`.
 */
import { createHash, type KeyObject } from 'node:crypto';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

import type { PlatformRuntime, RuntimeFile, RuntimeRelease } from '@qordia/protocol';

import { signDetached } from '../sign';
import type { RuntimePlatform } from './platform';

/** The protected header parameter that names the version a statement is of. */
export const RELEASE_HEADER = 'qordia.runtime';

/** The most files a runtime may have, which a check of one never reads past. */
export const MOST_FILES = 4096;

/** The name of the statement of the runtime `version`. Its signature's adds `.jws`. */
export function statementName(version: string): string {
  return `qordia-runtime-${version}.json`;
}

/** Where a platform's runtime is on the computer that builds the release, and its program in it. */
export interface BuiltRuntime {
  /** The program's path in `folder`, with `/` between folders. */
  readonly program: string;
  readonly folder: string;
}

/** The statement of the runtime `version`, built for each platform in `built`. */
export function runtimeStatement(
  version: string,
  built: Partial<Record<RuntimePlatform, BuiltRuntime>>,
): RuntimeRelease {
  const platforms: RuntimeRelease['platforms'] = {};
  for (const [platform, { program, folder }] of Object.entries(built)) {
    const runtime: PlatformRuntime = { program, files: filesOf(folder, program) };
    if (!runtime.files.some((file) => file.path === program)) {
      throw new Error(`${folder} holds no ${program}`);
    }
    platforms[platform as RuntimePlatform] = runtime;
  }
  return { version, platforms };
}

/** The signature of the statement `bytes` of the runtime `version` by `key`. */
export function signRuntime(key: KeyObject, version: string, bytes: Uint8Array): string {
  return signDetached(key, RELEASE_HEADER, version, bytes);
}

/**
 * Every file below `folder`, by its path from it, in order. `program` is executable, and so is any
 * file the system says is.
 */
function filesOf(folder: string, program: string): RuntimeFile[] {
  const files: RuntimeFile[] = [];
  const folders = [''];
  for (let next = folders.pop(); next !== undefined; next = folders.pop()) {
    for (const entry of readdirSync(join(folder, next), { withFileTypes: true })) {
      const path = next === '' ? entry.name : `${next}/${entry.name}`;
      if (entry.isDirectory()) {
        folders.push(path);
      } else if (entry.isFile()) {
        files.push(fileOf(folder, path, program));
      } else {
        throw new Error(`${join(folder, path)} is neither a file nor a folder`);
      }
      if (files.length + folders.length > MOST_FILES) {
        throw new Error(`${folder} holds more than ${String(MOST_FILES)} files`);
      }
    }
  }
  return files.sort((a, b) => (a.path < b.path ? -1 : 1));
}

function fileOf(folder: string, path: string, program: string): RuntimeFile {
  const bytes = readFileSync(join(folder, path));
  // The bits of a file's mode that let anyone run it.
  const runnable = path === program || (statSync(join(folder, path)).mode & 0o111) !== 0;
  const sha256 = createHash('sha256').update(bytes).digest('hex');
  return { path, bytes: bytes.length, sha256, ...(runnable ? { executable: true } : {}) };
}
