import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { deskFile, deskManifest } from './desk';
import { newFolders, plainDesk, writeFiles } from './desk.fixture';

const newFolder = newFolders('desk');

describe('the manifest a command opens', () => {
  it('is a URL as it is given, or a file with the runtime it names', () => {
    const url = 'https://desks.example/qordia.json';
    expect(deskManifest(url)).toEqual({ manifest: url, runtimeVersion: undefined });
    const folder = newFolder();
    writeFiles(folder, {
      'named.json': '{ "runtime": { "version": "1.2.3" } }',
      'broken.json': '{',
      'number.json': '{ "runtime": { "version": 1 } }',
    });
    const named = join(folder, 'named.json');
    expect(deskManifest(named)).toEqual({ manifest: named, runtimeVersion: '1.2.3' });
    // The runtime says what is wrong with these.
    for (const file of ['broken.json', 'number.json']) {
      expect(deskManifest(join(folder, file)).runtimeVersion).toBeUndefined();
    }
  });

  it('says what to do when there is none, or a URL where it must be a file', () => {
    expect(() => deskManifest(join(newFolder(), 'qordia.json'))).toThrow(
      /there is no .*qordia\.json\. Run this in a desk's folder/,
    );
    expect(() => deskFile('http://desks.example/qordia.json')).toThrow(
      /is a URL, and this works in a desk's folder/,
    );
    const manifest = plainDesk(newFolder());
    expect(deskFile(manifest).manifest).toBe(manifest);
  });
});
