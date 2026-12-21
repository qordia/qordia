/**
 * What a release of the runtime publishes, as its pipeline writes it: the statement of every file of
 * the runtime for each platform, and its signature. Each platform's npm package holds both, as
 * `qordia-runtime.json` and `qordia-runtime.json.jws`, beside the runtime's folder `runtime/`.
 */
import { createHash } from 'node:crypto';
import { readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

import type { PlatformRuntime, RuntimeFile, RuntimeRelease } from '@qordia/protocol';

import { filesBelow } from '../files';
import { signDetached, type Signer } from '../sign';
import type { RuntimePlatform } from './platform';

/** The protected header parameter that names the version a statement is of. */
export const RELEASE_HEADER = 'qordia.runtime';

/** The statement of a runtime's npm package, and its signature, beside its folder `runtime/`. */
export const STATEMENT = 'qordia-runtime.json';
export const SIGNATURE = `${STATEMENT}.jws`;
/** The folder of a runtime's files, beside its statement. */
export const RUNTIME_FOLDER = 'runtime';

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

/**
 * The statement of the runtime `version`, built for each platform in `built`, each of at most
 * `most` files.
 */
export function runtimeStatement(
  version: string,
  built: Partial<Record<RuntimePlatform, BuiltRuntime>>,
  most: number,
): RuntimeRelease {
  const platforms: RuntimeRelease['platforms'] = {};
  for (const [platform, { program, folder }] of Object.entries(built)) {
    const runtime: PlatformRuntime = { program, files: listFiles(folder, program, most) };
    if (!runtime.files.some((file) => file.path === program)) {
      throw new Error(`${folder} holds no ${program}`);
    }
    platforms[platform as RuntimePlatform] = runtime;
  }
  return { version, platforms };
}

/** The signature of the statement `bytes` of the runtime `version` by `signer`. */
export function signRuntime(signer: Signer, version: string, bytes: Uint8Array): string {
  return signDetached(signer, RELEASE_HEADER, version, bytes);
}

/**
 * Every file below `folder`, by its path from it, in order, if it holds at most `most` files and as
 * many folders. `program` is executable, and so is any file the system says is.
 */
export function listFiles(folder: string, program: string, most: number): RuntimeFile[] {
  return filesBelow(folder, most).map((path) => fileOf(folder, path, program));
}

/** Every file below `folder`, by its path from it, with its size, as {@link listFiles} finds them. */
export function measureFiles(folder: string, most: number): Pick<RuntimeFile, 'path' | 'bytes'>[] {
  return filesBelow(folder, most).map((path) => ({
    path,
    bytes: statSync(join(folder, path)).size,
  }));
}

function fileOf(folder: string, path: string, program: string): RuntimeFile {
  const bytes = readFileSync(join(folder, path));
  // The bits of a file's mode that let anyone run it.
  const runnable = path === program || (statSync(join(folder, path)).mode & 0o111) !== 0;
  const sha256 = createHash('sha256').update(bytes).digest('hex');
  return { path, bytes: bytes.length, sha256, ...(runnable ? { executable: true } : {}) };
}
