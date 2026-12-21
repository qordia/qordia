import { execFileSync } from 'node:child_process';
import { generateKeyPairSync } from 'node:crypto';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { afterAll, describe, expect, it } from 'vitest';

import { systemTar } from '../files';
import { keySigner, publicJwk } from '../sign';
import { SIGNATURE, STATEMENT, runtimeStatement, signRuntime, statementName } from './release';
import { resolveRuntime, type Wanted } from './resolve';

const VERSION = '1.2.3';
const PROGRAM = 'qordia-shell.exe';
const key = generateKeyPairSync('ec', { namedCurve: 'P-256' }).privateKey;
const KEYS = JSON.stringify({ keys: [publicJwk(key)] });
const root = mkdtempSync(join(tmpdir(), 'qordia-resolve-'));
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

let made = 0;
/** A new folder in the test's. */
function folder(name: string): string {
  made += 1;
  const path = join(root, `${String(made)}-${name}`);
  mkdirSync(path, { recursive: true });
  return path;
}

/**
 * The npm package of the runtime `version`, as a release packs it: its files in `runtime/`, and its
 * statement and signature beside them. `change` runs once it is signed.
 */
function runtimePackage(version = VERSION, change?: (folder: string) => void): string {
  const at = folder('package');
  const files = join(at, 'runtime');
  mkdirSync(join(files, 'modules'), { recursive: true });
  writeFileSync(join(files, PROGRAM), 'MZ program');
  writeFileSync(join(files, 'modules', 'dock.js'), 'dock');
  writeFileSync(join(at, 'package.json'), JSON.stringify({ version }));
  const built = { 'win32-x64': { program: PROGRAM, folder: files } };
  const statement = Buffer.from(JSON.stringify(runtimeStatement(version, built, 16)));
  writeFileSync(join(at, STATEMENT), statement);
  writeFileSync(join(at, SIGNATURE), signRuntime(keySigner(key), version, statement));
  change?.(at);
  return at;
}

function wanted(installed: string | undefined, more: Partial<Wanted> = {}): Wanted {
  return {
    version: VERSION,
    platform: 'win32-x64',
    cache: folder('cache'),
    keys: KEYS,
    mirror: 'https://mirror.invalid/',
    installed,
    say: () => undefined,
    ...more,
  };
}

describe('the runtime from its npm package', () => {
  it('is checked, kept in the cache, and found there after', async () => {
    const asked = wanted(runtimePackage());
    const runtime = await resolveRuntime(asked);
    expect(runtime.program).toBe(
      join(asked.cache, 'runtimes', VERSION, 'win32-x64', 'runtime', PROGRAM),
    );
    expect(readFileSync(runtime.program, 'utf8')).toBe('MZ program');
    const again = await resolveRuntime({ ...asked, installed: undefined });
    expect(again).toEqual(runtime);
  });

  it('is refused, and nothing kept, if a file changed, was added, is missing or another', async () => {
    const changes = {
      changed: (at: string) => {
        writeFileSync(join(at, 'runtime', PROGRAM), 'MZ evil');
      },
      added: (at: string) => {
        writeFileSync(join(at, 'runtime', 'evil.dll'), '');
      },
      missing: (at: string) => {
        rmSync(join(at, 'runtime', 'modules', 'dock.js'));
      },
      // As many files as it signed, but one of them another.
      swapped: (at: string) => {
        rmSync(join(at, 'runtime', 'modules', 'dock.js'));
        writeFileSync(join(at, 'runtime', 'evil.dll'), '');
      },
    };
    for (const [how, change] of Object.entries(changes)) {
      const asked = wanted(runtimePackage(VERSION, change));
      await expect(resolveRuntime(asked), how).rejects.toThrow(/failed verification/);
      expect(readdirSync(join(asked.cache, 'runtimes', VERSION)), how).toEqual([]);
    }
  });

  it('is refused if its statement changed, or the CLI trusts no key', async () => {
    const statement = (at: string) => {
      const file = join(at, STATEMENT);
      writeFileSync(file, readFileSync(file, 'utf8').replace('"bytes":4', '"bytes":5'));
    };
    await expect(resolveRuntime(wanted(runtimePackage(VERSION, statement)))).rejects.toThrow(
      /failed verification: its signature is not of its statement/,
    );
    const none = wanted(runtimePackage(), { keys: '{ "keys": [] }' });
    await expect(resolveRuntime(none)).rejects.toThrow(/trusts no key that signs runtimes/);
    const ranged = wanted(runtimePackage(), { version: '^1.2.3' });
    await expect(resolveRuntime(ranged)).rejects.toThrow(/not one version, exactly/);
  });
});

describe('the runtime in the cache', () => {
  it('is fetched again if a file is not of its size, or one was added', async () => {
    const asked = wanted(runtimePackage());
    const runtime = await resolveRuntime(asked);
    writeFileSync(runtime.program, 'MZ');
    expect(readFileSync((await resolveRuntime(asked)).program, 'utf8')).toBe('MZ program');
    const added = join(runtime.folder, 'evil.dll');
    writeFileSync(added, 'MZ');
    await resolveRuntime(asked);
    expect(existsSync(added)).toBe(false);
  });

  it('is hashed when asked, and fetched again if a file changed at its size', async () => {
    const asked = wanted(runtimePackage());
    const runtime = await resolveRuntime(asked);
    // As long as 'MZ program'.
    writeFileSync(runtime.program, 'MZ evil!!!');
    expect(readFileSync((await resolveRuntime(asked)).program, 'utf8')).toBe('MZ evil!!!');
    const said: string[] = [];
    const say = (line: string) => {
      said.push(line);
    };
    const hashed = await resolveRuntime({ ...asked, hashes: true, say });
    expect(readFileSync(hashed.program, 'utf8')).toBe('MZ program');
    expect(said).toEqual([expect.stringMatching(/in the cache is not as its release signed it/)]);
  });
});

describe('the runtime from a release', () => {
  /** A mirror with the release of `version`, as its pipeline publishes it. */
  function mirror(version: string): string {
    const at = folder('mirror');
    const packed = runtimePackage(version);
    const release = join(at, `v${version}`);
    mkdirSync(join(release, 'staging', 'package'), { recursive: true });
    const staging = join(release, 'staging');
    execFileSync(systemTar(), ['-cf', join(staging, 'x.tar'), '-C', packed, '.']);
    execFileSync(systemTar(), ['-xf', join(staging, 'x.tar'), '-C', join(staging, 'package')]);
    const tarball = join(release, `qordia-runtime-win32-x64-${version}.tgz`);
    execFileSync(systemTar(), ['-czf', tarball, '-C', staging, 'package']);
    const name = statementName(version);
    writeFileSync(join(release, name), readFileSync(join(packed, STATEMENT)));
    writeFileSync(join(release, `${name}.jws`), readFileSync(join(packed, SIGNATURE)));
    return pathToFileURL(`${at}/`).href;
  }

  it('is downloaded when npm left out its package, or installed another version', async () => {
    const from = mirror(VERSION);
    const runtime = await resolveRuntime(wanted(undefined, { mirror: from }));
    expect(readFileSync(runtime.program, 'utf8')).toBe('MZ program');
    const older = await resolveRuntime(wanted(runtimePackage('1.2.2'), { mirror: from }));
    expect(older.version).toBe(VERSION);
  });
});
