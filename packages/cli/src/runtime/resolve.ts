/**
 * Finding the runtime of a version for this computer: in the CLI's cache, else in the npm package of
 * its platform, else downloaded from a release. What is not in the cache is checked before it is
 * kept: its statement's signature by a key the CLI trusts, for that version and platform, then each
 * file against the statement, and nothing more. Only then is it moved into the cache, whole.
 */
import { chmodSync, cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import type { PlatformRuntime } from '@qordia/protocol';

import { engine, runtimeLimits } from '../engine';
import { intoFolder } from '../files';
import { DOCS } from '../issues';
import { download } from './fetch';
import type { RuntimePlatform } from './platform';
import {
  RUNTIME_FOLDER,
  SIGNATURE,
  STATEMENT,
  listFiles,
  measureFiles,
  statementName,
} from './release';

/** Qordia's repository on GitHub, which builds and publishes its releases. */
export const REPOSITORY = 'qordia/qordia';
/** Where a release's files are, unless `QORDIA_RUNTIME_MIRROR` names a mirror. */
export const RELEASES = `https://github.com/${REPOSITORY}/releases/download/`;
const RUNTIME_DOCS = `${DOCS}cli#the-runtime`;

/** What finding a runtime needs. */
export interface Wanted {
  readonly version: string;
  readonly platform: RuntimePlatform;
  /** The CLI's cache folder. */
  readonly cache: string;
  /** The keys the CLI trusts, as a JSON Web Key Set. */
  readonly keys: string;
  /** Where releases are, ending in `/`. */
  readonly mirror: string;
  /** The folder of the platform's npm package, if npm installed it. */
  readonly installed: string | undefined;
  /** Whether each file of a runtime in the cache is hashed, not only measured. */
  readonly hashes?: boolean;
  /** Tells the user what is happening. */
  readonly say: (line: string) => void;
}

/** A runtime, checked. */
export interface Runtime {
  readonly version: string;
  /** The folder of its files, as its release lists them. */
  readonly folder: string;
  /** The program to start. */
  readonly program: string;
}

/** Where a runtime comes from: its statement, its signature, and how to put its files in a folder. */
interface Source {
  readonly statement: Buffer;
  readonly signature: Buffer;
  readonly copy: (into: string) => Promise<void>;
}

/** The runtime `wanted`, from the cache, or else checked and put there. */
export async function resolveRuntime(wanted: Wanted): Promise<Runtime> {
  if (!(await engine()).isExactVersion(wanted.version)) {
    throw new Error(
      `the runtime's version ${wanted.version} is not one version, exactly. Give it as \`qordia ` +
        "--version` prints it, such as 0.4.2, in the desk's runtime.version",
    );
  }
  const kept = join(wanted.cache, 'runtimes', wanted.version, wanted.platform);
  const listed = await keptListing(kept, wanted);
  if (listed !== undefined) return runtimeIn(kept, listed, wanted.version);
  const source = fromPackage(wanted) ?? (await fromRelease(wanted));
  const checked = await verified(source.statement, source.signature, wanted);
  await intoFolder(kept, async (staging) => {
    const runtime = join(staging, RUNTIME_FOLDER);
    mkdirSync(runtime);
    await source.copy(runtime);
    await checkFiles(runtime, checked, wanted, true);
    for (const file of checked.files) {
      if (file.executable === true) chmodSync(join(runtime, file.path), 0o755);
    }
    writeFileSync(join(staging, STATEMENT), source.statement);
    writeFileSync(join(staging, SIGNATURE), source.signature);
  });
  return runtimeIn(kept, checked, wanted.version);
}

/**
 * The listing of the runtime in the cache at `kept`, if its signature holds and it has only its
 * files, each at its size, and, if `wanted` says so, with its hash. Anything else, such as a key this
 * CLI no longer trusts, has the runtime fetched and checked again, in its place.
 */
async function keptListing(kept: string, wanted: Wanted): Promise<PlatformRuntime | undefined> {
  let listed: PlatformRuntime;
  try {
    const statement = readFileSync(join(kept, STATEMENT));
    listed = await verified(statement, readFileSync(join(kept, SIGNATURE)), wanted);
  } catch {
    return undefined;
  }
  const hashed = wanted.hashes === true;
  try {
    await checkFiles(join(kept, RUNTIME_FOLDER), listed, wanted, hashed);
  } catch {
    if (hashed) {
      wanted.say(`The runtime ${wanted.version} in the cache is not as its release signed it.`);
    }
    return undefined;
  }
  return listed;
}

/** The runtime in the platform's npm package, if npm installed it at the version wanted. */
function fromPackage(wanted: Wanted): Source | undefined {
  const folder = wanted.installed;
  if (folder === undefined || !existsSync(join(folder, SIGNATURE))) return undefined;
  const { version } = JSON.parse(readFileSync(join(folder, 'package.json'), 'utf8')) as {
    version: string;
  };
  if (version !== wanted.version) return undefined;
  return {
    statement: readFileSync(join(folder, STATEMENT)),
    signature: readFileSync(join(folder, SIGNATURE)),
    copy: (into) => {
      cpSync(join(folder, RUNTIME_FOLDER), into, { recursive: true });
      return Promise.resolve();
    },
  };
}

/** The runtime from its release, on GitHub or a mirror. */
async function fromRelease(wanted: Wanted): Promise<Source> {
  const { version, platform } = wanted;
  const at = new URL(`v${version}/`, wanted.mirror);
  wanted.say(`Downloading the Qordia runtime ${version} for ${platform} from ${at.href}`);
  const limits = await runtimeLimits();
  const name = statementName(version);
  const [statement, signature] = await Promise.all([
    download(new URL(name, at), limits.statementBytes),
    download(new URL(`${name}.jws`, at), limits.signatureBytes),
  ]);
  const tarball = new URL(`qordia-runtime-${platform}-${version}.tgz`, at);
  return { statement, signature, copy: (into) => unpack(tarball, limits.bytes, into) };
}

/** Writes the files of the runtime in the package at `tarball` into `into`. */
async function unpack(tarball: URL, most: number, into: string): Promise<void> {
  const packed = (await engine()).readRuntimeTarball(await download(tarball, most));
  try {
    const inside = `${RUNTIME_FOLDER}/`;
    for (let at = 0; at < packed.count(); at += 1) {
      const path = packed.path(at) ?? '';
      if (!path.startsWith(inside)) continue;
      const file = join(into, path.slice(inside.length));
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, packed.bytes(at) ?? new Uint8Array());
    }
  } finally {
    packed.free();
  }
}

/** The files of `wanted`'s platform, if `signature` is a trusted key's of `statement` for its version. */
async function verified(
  statement: Buffer,
  signature: Buffer,
  wanted: Wanted,
): Promise<PlatformRuntime> {
  const { version, platform } = wanted;
  const { keys = [] } = JSON.parse(wanted.keys) as { keys?: unknown[] };
  if (keys.length === 0) {
    throw new Error(
      'this qordia CLI trusts no key that signs runtimes, as its runtime-keys.json holds none. ' +
        'Install @qordia/cli from npm, or start a runtime you built: ' +
        `qordia dev --runtime <program>. See ${RUNTIME_DOCS}`,
    );
  }
  const wasm = await engine();
  try {
    return JSON.parse(
      wasm.verifyRelease(statement, signature, wanted.keys, version, platform),
    ) as PlatformRuntime;
  } catch (error) {
    throw refused(wanted, String(error));
  }
}

/**
 * Fails unless `folder` holds exactly the files `listed` names, each of its size and, if `hashed`,
 * as to keep it, of its hash, by the runtime's own rule. It hashes only once the sizes pass.
 */
async function checkFiles(
  folder: string,
  listed: PlatformRuntime,
  wanted: Wanted,
  hashed: boolean,
): Promise<void> {
  const rule = await engine();
  const { files: most } = await runtimeLimits();
  const runtime = JSON.stringify(listed);
  try {
    rule.checkRuntimeFiles(runtime, JSON.stringify(measureFiles(folder, most)), false);
    if (hashed) {
      const found = listFiles(folder, listed.program, most);
      rule.checkRuntimeFiles(runtime, JSON.stringify(found), true);
    }
  } catch (error) {
    throw refused(wanted, error instanceof Error ? error.message : String(error));
  }
}

function refused({ version, platform }: Wanted, why: string): Error {
  return new Error(
    `the Qordia runtime ${version} for ${platform} failed verification: ${why}. It was changed ` +
      'after its release signed it, or it is not from a Qordia release, so nothing of it was kept ' +
      'or run. Install @qordia/cli again, or check the mirror QORDIA_RUNTIME_MIRROR names. ' +
      `See ${RUNTIME_DOCS}`,
  );
}

function runtimeIn(kept: string, listed: PlatformRuntime, version: string): Runtime {
  const folder = join(kept, RUNTIME_FOLDER);
  return { version, folder, program: join(folder, listed.program) };
}
