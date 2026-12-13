import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterAll, describe, expect, it } from 'vitest';

import { nodeFolder } from './folder';

describe("a theme's folder, read with Node", () => {
  const scratch = mkdtempSync(join(tmpdir(), 'qordia-node-folder-'));
  afterAll(() => {
    rmSync(scratch, { recursive: true, force: true });
  });
  const root = join(scratch, 'theme');
  const outside = join(scratch, 'outside');
  mkdirSync(join(root, 'tokens'), { recursive: true });
  mkdirSync(outside);
  writeFileSync(join(root, 'tokens', 'a.json'), '{}');
  writeFileSync(join(outside, 'b.json'), '{}');
  symlinkSync(outside, join(root, 'out'), 'junction');
  symlinkSync(join(root, 'tokens'), join(root, 'in'), 'junction');
  const folder = nodeFolder(root);

  it('lists every file below it, a link as a file, with its size', () => {
    const listed = JSON.parse(folder.list(10)) as { path: string; bytes: number }[];
    expect(listed.map((file) => file.path).sort()).toEqual(['in', 'out', 'tokens/a.json']);
    expect(listed.find((file) => file.path === 'tokens/a.json')?.bytes).toBe(2);
  });

  it('lists nothing past as many files and folders as it may', () => {
    expect(folder.list(3)).toBe('null');
  });

  it('reads a file, through a link that stays in the folder, up to a byte past the most', () => {
    expect(new TextDecoder().decode(folder.read('in/a.json', 10))).toBe('{}');
    expect(folder.read('tokens/a.json', 0)).toHaveLength(1);
  });

  it('reads nothing a link leads to out of the folder, nor a folder, nor a missing file', () => {
    expect(folder.read('out/b.json', 10)).toBeUndefined();
    expect(folder.read('tokens', 10)).toBeUndefined();
    expect(folder.read('nothing.json', 10)).toBeUndefined();
  });

  it('may be only the files named of it, which with their folders count against the most', () => {
    const named = nodeFolder(root, ['tokens/a.json']);
    expect(JSON.parse(named.list(2))).toEqual([{ path: 'tokens/a.json', bytes: 2 }]);
    expect(named.list(1)).toBe('null');
    expect(named.read('in/a.json', 10)).toBeUndefined();
    expect(named.read('tokens/a.json', 10)).toHaveLength(2);
  });

  it('says why a folder cannot be listed', () => {
    const gone = nodeFolder(join(root, 'tokens'));
    rmSync(join(root, 'tokens'), { recursive: true });
    expect(JSON.parse(gone.list(10))).toContain('ENOENT');
  });
});
