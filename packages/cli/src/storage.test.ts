import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { newFolders, writeFiles } from './desk.fixture';
import { packageProgram } from './storage';

const folder = newFolders('storage');

describe('a storage package', () => {
  it('gives its program from the nearest node_modules above the folder', () => {
    const desk = folder();
    const bin = { bin: { 'qordia-storage-server': './dist/main.js' } };
    writeFiles(desk, {
      'node_modules/@qordia/storage-server/package.json': JSON.stringify(bin),
      'apps/a/node_modules/.keep': '',
    });
    const from = join(desk, 'apps', 'a');
    const program = packageProgram(from, '@qordia/storage-server', 'qordia-storage-server');
    const server = join(desk, 'node_modules', '@qordia', 'storage-server');
    expect(program).toBe(join(server, 'dist', 'main.js'));
  });

  it('says how to install it when it is not there, and when it has no such program', () => {
    const desk = folder();
    expect(() => packageProgram(desk, '@qordia/nowhere', 'x')).toThrow(
      /npm install --save-dev @qordia\/nowhere/,
    );
    writeFiles(desk, { 'node_modules/@qordia/other/package.json': '{}' });
    expect(() => packageProgram(desk, '@qordia/other', 'x')).toThrow(/has no program x/);
  });
});
