import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';

import { innerTexts, licenceTexts, noticesText, standardText } from './licences.mjs';

const folder = mkdtempSync(join(tmpdir(), 'qordia-licences-'));
afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

/** Writes the files `names` into the folder `at`, each holding its name, and returns its path. */
function write(at: string, names: string[]): string {
  mkdirSync(join(folder, at), { recursive: true });
  for (const name of names) writeFileSync(join(folder, at, name), `${name}\r\n`);
  return join(folder, at);
}

describe('licenceTexts', () => {
  it('reads the licences and notices of a package, and no other file', () => {
    const at = write('whole', ['LICENSE_MIT', 'license.md', 'COPYING', 'NOTICE', 'licenses.rs']);
    const texts = ['COPYING', 'LICENSE_MIT', 'license.md', 'NOTICE'];
    expect(licenceTexts(at, 'a', 'MIT', [])).toEqual(texts);
  });

  it('takes no notice for a licence', () => {
    const at = write('noticed', ['NOTICE', 'COPYRIGHT']);
    expect(licenceTexts(at, 'a', 'MIT', ['Ann'])).toEqual([
      standardText('a', 'MIT', ['Ann']),
      'COPYRIGHT',
      'NOTICE',
    ]);
    expect(() => licenceTexts(at, 'a', 'BSD-3-Clause', [])).toThrow('a (BSD-3-Clause)');
  });
});

describe('innerTexts', () => {
  it('reads the licences in the folders inside', () => {
    write('src/code', ['LICENSE.txt', 'code.c']);
    write('src/docs', ['README.md']);
    expect(innerTexts(write('src', ['LICENSE']))).toEqual(['LICENSE.txt']);
  });
});

describe('standardText', () => {
  it('takes a licence that the package lets us choose', () => {
    const apache = readFileSync('LICENSE-APACHE', 'utf8').trim();
    expect(standardText('a', 'Zlib OR Apache-2.0 OR MIT', [])).toBe(apache);
    expect(standardText('a', 'MIT/Apache-2.0', [])).toBe(apache);
    expect(standardText('a', 'MIT', ['Ann $& Co', 'Bo'])).toContain('Copyright (c) Ann $& Co, Bo');
    expect(standardText('a', 'MIT', [])).toContain('Copyright (c) The authors of a');
  });

  it('fails for one it has no text of, or that comes with another', () => {
    expect(() => standardText('a', 'BSD-3-Clause', [])).toThrow('a (BSD-3-Clause)');
    const all = ['MIT AND Zlib', 'BSD-3-Clause AND (MIT OR Apache-2.0 OR Zlib)', '(MIT OR Zlib)'];
    for (const licence of all) {
      expect(() => standardText('a', licence, [])).toThrow(`a (${licence})`);
    }
  });
});

describe('noticesText', () => {
  it('lists each package, and each text once with those it is of', () => {
    const notice = { version: '1.0.0', licence: 'MIT', source: 'https://a.example' };
    const text = noticesText('It', [
      { ...notice, name: 'b', texts: ['Same\n  text'] },
      { ...notice, name: 'a', texts: ['Same text', 'Its own'] },
    ]);
    expect(text).toContain(
      'a 1.0.0 (MIT)\n  https://a.example\nb 1.0.0 (MIT)\n  https://a.example\n',
    );
    expect(text).toContain('\na 1.0.0, b 1.0.0\n');
    expect(text.match(/Same\s+text/g)).toHaveLength(1);
    expect(text).toContain('Its own');
  });
});
