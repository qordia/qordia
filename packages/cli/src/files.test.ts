import { existsSync, readdirSync, readFileSync, symlinkSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { newFolders, writeFiles } from './desk.fixture';
import { filesBelow, intoFolder, moveFolder } from './files';

const newFolder = newFolders('files');

describe("the CLI's files", () => {
  it('are listed below a folder, but for links and past the most', () => {
    const folder = newFolder();
    writeFiles(folder, { 'a.txt': 'a', 'b/c.txt': 'c', 'b/.env': 'x' });
    const below = filesBelow(folder, 3, (name) => name.startsWith('.'));
    expect(below.sort()).toEqual(['a.txt', 'b/c.txt']);
    expect(() => filesBelow(folder, 1)).toThrow(/holds more than 1 files/);
    // A junction on Windows, which needs no right to make, and a link elsewhere.
    symlinkSync(join(folder, 'b'), join(folder, 'link'), 'junction');
    expect(() => filesBelow(folder, 9)).toThrow(/link is neither a file nor a folder/);
  });

  it('are written whole into a folder, or not at all', async () => {
    const folder = join(newFolder(), 'kept');
    await intoFolder(folder, (staging) => {
      writeFiles(staging, { 'a.txt': 'first' });
    });
    const failed = intoFolder(folder, (staging) => {
      writeFiles(staging, { 'a.txt': 'second' });
      throw new Error('half written');
    });
    await expect(failed).rejects.toThrow('half written');
    expect(readFileSync(join(folder, 'a.txt'), 'utf8')).toBe('first');
    // Nothing of the staging folder is left beside it.
    expect(readdirSync(dirname(folder))).toEqual(['kept']);
  });

  it('fail to move from a folder that is not there, leaving the folder they would replace', async () => {
    const folder = newFolder();
    await expect(moveFolder(join(folder, 'gone'), join(folder, 'to'))).rejects.toThrow(/ENOENT/);
    expect(existsSync(join(folder, 'to'))).toBe(false);
    writeFiles(folder, { 'to/a.txt': 'kept' });
    await expect(moveFolder(join(folder, 'gone'), join(folder, 'to'))).rejects.toThrow(/ENOENT/);
    expect(readFileSync(join(folder, 'to', 'a.txt'), 'utf8')).toBe('kept');
    expect(readdirSync(folder)).toEqual(['to']);
  });
});
