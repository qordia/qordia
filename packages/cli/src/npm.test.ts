import { existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it, vi } from 'vitest';

import { newFolders } from './desk.fixture';
import { npm, npmShown, packedFiles } from './npm';

const newFolder = newFolders('npm');
/** What Node.js warned of, which it does once a process: so from before any test runs npm. */
const warned: string[] = [];
process.on('warning', ({ message }) => warned.push(message));

describe('npm', () => {
  it('runs nothing with an argument a shell may read more into', () => {
    for (const arg of ['a b', 'a&b', '%PATH%', 'a^b', 'a|b', 'a"b', '!x', '']) {
      expect(() => npm(['view', arg], '.')).toThrow('which a shell may read more into');
    }
  });

  it.runIf(process.platform === 'win32')('runs npm, not an npm.cmd in its folder', () => {
    const folder = newFolder();
    // As on a computer that does not set it already.
    vi.stubEnv('NoDefaultCurrentDirectoryInExePath', undefined);
    try {
      writeFileSync(join(folder, 'npm.cmd'), '@echo planted> "%~dp0ran.txt"\r\n@echo planted\r\n');
      expect(npm(['--version'], folder).trim()).toMatch(/^\d+\.\d+\.\d+$/);
      expect(existsSync(join(folder, 'ran.txt'))).toBe(false);
    } finally {
      vi.unstubAllEnvs();
    }
  });
});

describe('the files npm packs', () => {
  it('are read as npm 12 prints them, and as npm before it did', () => {
    const packed = { name: '@acme/theme', files: [{ path: 'package.json' }, { path: 'a/b.json' }] };
    for (const printed of [{ '@acme/theme': packed }, [packed]]) {
      const files = packedFiles('.', () => JSON.stringify(printed));
      expect(files).toEqual(['package.json', 'a/b.json']);
    }
  });
});

describe('npm, shown as it runs', () => {
  it('runs in the folder given, and fails as npm does', async () => {
    const folder = newFolder();
    await Promise.all([
      npmShown(['--version'], folder),
      expect(npmShown(['qordia-no-such-command'], folder)).rejects.toThrow(
        /npm qordia-no-such-command failed in/,
      ),
    ]);
    // Node.js would show it to whoever runs `npx create-qordia`.
    expect(warned).toEqual([]);
  });
});
