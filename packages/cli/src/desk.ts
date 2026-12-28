/** A desk's manifest, as the CLI finds it and gives it to the runtime. */
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

export interface DeskManifest {
  /** What the runtime opens: the file's absolute path, or its URL. */
  readonly manifest: string;
  /** The runtime's version it names, if it is a file that names one. */
  readonly runtimeVersion: string | undefined;
}

const URL_GIVEN = /^https?:\/\//;

/** The manifest `given`, a URL or a file's path. */
export function deskManifest(given: string): DeskManifest {
  if (URL_GIVEN.test(given)) return { manifest: given, runtimeVersion: undefined };
  const path = resolve(given);
  if (!existsSync(path)) {
    throw new Error(
      `there is no ${path}. Run this in a desk's folder, beside its qordia.json, or name the ` +
        'manifest with --manifest. npx create-qordia makes a desk',
    );
  }
  return { manifest: path, runtimeVersion: runtimeVersionIn(readFileSync(path, 'utf8')) };
}

/** The manifest `given`, a file's path, for a command that works in the desk's folder. */
export function deskFile(given: string): DeskManifest {
  if (URL_GIVEN.test(given)) {
    throw new Error(`${given} is a URL, and this works in a desk's folder: name its qordia.json`);
  }
  return deskManifest(given);
}

/** The version `runtime.version` names in the manifest `text`, which the runtime checks. */
export function runtimeVersionIn(text: string): string | undefined {
  try {
    const { runtime } = JSON.parse(text) as { runtime?: { version?: unknown } };
    return typeof runtime?.version === 'string' ? runtime.version : undefined;
  } catch {
    return undefined;
  }
}
