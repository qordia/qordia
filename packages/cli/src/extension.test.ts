import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterAll, describe, expect, it } from 'vitest';

import { packExtension } from './extension';

const scratch = realpathSync(mkdtempSync(join(tmpdir(), 'qordia-pack-')));
afterAll(() => {
  rmSync(scratch, { recursive: true, force: true });
});

const PACKAGE = {
  name: '@acme/pricer',
  version: '1.2.0',
  description: 'Prices instruments.',
  license: 'MIT',
  scripts: { build: 'cargo build --release' },
  devDependencies: { '@qordia/cli': '*' },
  files: ['qordia-module.json'],
};
const MODULE = {
  id: 'acme.pricer',
  version: '1.2.0',
  engine: '*',
  title: 'Pricer',
  process: { bin: { 'win32-x64': './target/release/pricer.exe' } },
};

/** A new folder of an extension with `files`, by path, and the binaries it built. */
function extension(files: Record<string, unknown> = {}): string {
  const folder = mkdtempSync(join(scratch, 'extension-'));
  const all = { 'package.json': PACKAGE, 'qordia-module.json': MODULE, ...files };
  for (const [path, json] of Object.entries(all)) {
    mkdirSync(join(folder, path, '..'), { recursive: true });
    writeFileSync(join(folder, path), typeof json === 'string' ? json : JSON.stringify(json));
  }
  return folder;
}

const read = (file: string): unknown => JSON.parse(readFileSync(file, 'utf8'));

describe('qordia extension pack', () => {
  it("writes a package for each platform's binary, then the extension's that lists them", async () => {
    const folder = extension({
      'README.md': '# Pricer',
      'out/pricer.exe': 'MZ',
      'out/pricer': 'ELF',
    });
    const before = readFileSync(join(folder, 'qordia-module.json'), 'utf8');
    const out = join(folder, 'npm');
    const binaries = [
      { platform: 'win32-x64', file: join(folder, 'out', 'pricer.exe') },
      { platform: 'linux-arm64', file: join(folder, 'out', 'pricer') },
    ];

    const written = await packExtension(folder, binaries, out);

    const [windows, linux, own] = [
      'acme-pricer-win32-x64',
      'acme-pricer-linux-arm64',
      'acme-pricer',
    ] as const;
    expect(written).toEqual([windows, linux, own].map((name) => join(out, name)));
    expect(read(join(out, linux, 'package.json'))).toEqual({
      name: '@acme/pricer-linux-arm64',
      description: 'The program of @acme/pricer for linux-arm64.',
      version: '1.2.0',
      license: 'MIT',
      os: ['linux'],
      cpu: ['arm64'],
      files: ['bin'],
      preferUnplugged: true,
    });
    expect(readFileSync(join(out, windows, 'bin', 'pricer.exe'), 'utf8')).toBe('MZ');
    expect(read(join(out, own, 'package.json'))).toEqual({
      name: '@acme/pricer',
      version: '1.2.0',
      description: 'Prices instruments.',
      license: 'MIT',
      files: ['qordia-module.json'],
      optionalDependencies: {
        '@acme/pricer-win32-x64': '1.2.0',
        '@acme/pricer-linux-arm64': '1.2.0',
      },
    });
    expect(read(join(out, own, 'qordia-module.json'))).toEqual({
      ...MODULE,
      process: {
        bin: {
          'win32-x64': '@acme/pricer-win32-x64/bin/pricer.exe',
          'linux-arm64': '@acme/pricer-linux-arm64/bin/pricer',
        },
      },
    });
    expect(readFileSync(join(out, own, 'README.md'), 'utf8')).toBe('# Pricer');
    expect(readFileSync(join(folder, 'qordia-module.json'), 'utf8')).toBe(before);
  });
});

/** What the command refuses: the files of the extension, each binary's platform and file, and why. */
const REFUSED: [string, Record<string, unknown>, [string, string][], string][] = [
  [
    'a script on Node.js',
    { 'qordia-module.json': { ...MODULE, process: { node: 'main.js' } } },
    [['win32-x64', 'pricer.exe']],
    'which needs no package for each platform',
  ],
  [
    'a web module',
    { 'qordia-module.json': { ...MODULE, process: undefined, main: 'dist/index.js' } },
    [['win32-x64', 'pricer.exe']],
    'which makes it a web module',
  ],
  [
    'a platform the desk runs no binary on',
    {},
    [['freebsd-x64', 'pricer.exe']],
    'freebsd-x64 is not a platform the desk runs a binary on: use darwin-arm64,',
  ],
  [
    'two binaries for one platform',
    {},
    [
      ['win32-x64', 'pricer.exe'],
      ['win32-x64', 'pricer.exe'],
    ],
    'win32-x64 has two binaries',
  ],
  ['a missing binary', {}, [['win32-arm64', 'arm.exe']], 'arm.exe is not a file: build the binary'],
  [
    'a package without a version',
    { 'package.json': { name: '@acme/pricer' } },
    [['win32-x64', 'pricer.exe']],
    'package.json has no name or no version',
  ],
];

describe('qordia extension pack refuses', () => {
  it.each(REFUSED)('%s, and writes nothing', async (_, files, built, problem) => {
    const folder = extension({ ...files, 'pricer.exe': 'MZ' });
    const binaries = built.map(([platform, file]) => ({ platform, file: join(folder, file) }));
    const out = join(folder, 'npm');

    await expect(packExtension(folder, binaries, out)).rejects.toThrow(problem);
    expect(existsSync(out)).toBe(false);
  });
});
