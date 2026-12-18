import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it, vi } from 'vitest';

import { npm, npmShown } from './npm';

describe('npm', () => {
  it('runs nothing with an argument a shell may read more into', () => {
    for (const arg of ['a b', 'a&b', '%PATH%', 'a^b', 'a|b', 'a"b', '!x', '']) {
      expect(() => npm(['view', arg], '.')).toThrow('which a shell may read more into');
    }
  });

  it.runIf(process.platform === 'win32')('runs npm, not an npm.cmd in its folder', () => {
    const folder = mkdtempSync(join(tmpdir(), 'qordia-npm-'));
    // As on a computer that does not set it already.
    vi.stubEnv('NoDefaultCurrentDirectoryInExePath', undefined);
    try {
      writeFileSync(join(folder, 'npm.cmd'), '@echo planted> "%~dp0ran.txt"\r\n@echo planted\r\n');
      expect(npm(['--version'], folder).trim()).toMatch(/^\d+\.\d+\.\d+$/);
      expect(existsSync(join(folder, 'ran.txt'))).toBe(false);
    } finally {
      vi.unstubAllEnvs();
      rmSync(folder, { recursive: true, force: true });
    }
  });
});

describe('npm, shown as it runs', () => {
  it('runs in the folder given, and fails as npm does', async () => {
    const folder = mkdtempSync(join(tmpdir(), 'qordia-npm-'));
    try {
      await npmShown(['--version'], folder);
      await expect(npmShown(['qordia-no-such-command'], folder)).rejects.toThrow(
        /npm qordia-no-such-command failed in/,
      );
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });
});
