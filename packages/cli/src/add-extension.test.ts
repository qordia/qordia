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
import { dirname, join } from 'node:path';

import { afterAll, describe, expect, it } from 'vitest';

import { LANGUAGES, addExtension, type Language } from './add-extension';
import { signatureOf } from './sign';

const root = mkdtempSync(join(tmpdir(), 'qordia-add-extension-'));
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

let made = 0;
/** A desk's manifest, `qordia.json` with `more` after its platform, in a new folder. */
function desk(more = ''): string {
  made += 1;
  const folder = join(root, String(made));
  const manifest = join(folder, 'qordia.json');
  mkdirSync(folder);
  writeFileSync(
    manifest,
    `{\n  "platform": { "id": "my-desk", "name": "My Desk" },\n  "apps": []${more}\n}\n`,
  );
  return manifest;
}

const read = (path: string): unknown => JSON.parse(readFileSync(path, 'utf8'));

describe('qordia add extension', () => {
  it('writes the Node.js template renamed for the desk, and lists it in the manifest', async () => {
    const manifest = desk();
    const added = await addExtension('pricer', 'node', manifest);
    expect(added.id).toBe('my-desk.pricer');
    expect(added.notes).toEqual([]);
    expect(readdirSync(added.folder).sort()).toEqual([
      'main.js',
      'package.json',
      'qordia-module.json',
    ]);
    expect(read(join(added.folder, 'package.json'))).toMatchObject({ name: 'my-desk-pricer' });
    const module = read(join(added.folder, 'qordia-module.json'));
    expect(module).toMatchObject({
      id: 'my-desk.pricer',
      title: 'Pricer',
      process: { node: 'main.js' },
    });
    expect(readFileSync(join(added.folder, 'main.js'), 'utf8')).toContain('`my-desk.pricer`');
    expect(read(manifest)).toMatchObject({ extensions: [{ source: './extensions/pricer' }] });
  });

  it('adds each extension after those the manifest lists, and keeps the rest as written', async () => {
    const manifest = desk(',\n  "extensions": [{ "source": "news" }]');
    await addExtension('price-feed', 'node', manifest);
    const text = readFileSync(manifest, 'utf8');
    expect(read(manifest)).toMatchObject({
      extensions: [{ source: 'news' }, { source: './extensions/price-feed' }],
    });
    expect(text).toContain('"platform": { "id": "my-desk", "name": "My Desk" }');
  });

  it('renames every mention of the template in Rust and .NET, and says how to build them', async () => {
    for (const language of ['rust', 'dotnet'] as Language[]) {
      const added = await addExtension('quotes', language, desk());
      const files = readdirSync(added.folder, { recursive: true, encoding: 'utf8' });
      for (const file of files.filter((name) => /\.(json|yml|rs|cs|csproj|toml)$/.test(name))) {
        expect(readFileSync(join(added.folder, file), 'utf8'), file).not.toMatch(
          /acme[.-]pricer|@acme\//,
        );
      }
      expect(added.notes[0]).toContain(LANGUAGES[language]);
    }
  });
});

describe('qordia add extension refuses', () => {
  it('a bad name, a taken folder, and a manifest that is not a desk', async () => {
    const manifest = desk();
    for (const name of ['Pricer', '-a', 'a_b', '../a', 'a'.repeat(33)]) {
      await expect(addExtension(name, 'node', manifest), name).rejects.toThrow(
        /not an extension's name/,
      );
    }
    await addExtension('pricer', 'node', manifest);
    await expect(addExtension('pricer', 'node', manifest)).rejects.toThrow(/there already/);
    const plain = desk();
    writeFileSync(plain, '{ "apps": [] }');
    await expect(addExtension('pricer', 'node', plain)).rejects.toThrow(/no platform.id/);
    const listed = desk(',\n  "extensions": {}');
    await expect(addExtension('pricer', 'node', listed)).rejects.toThrow(/not a list/);
    expect(existsSync(join(dirname(listed), 'extensions'))).toBe(false);
  });
});

describe('qordia add extension, in a signed desk', () => {
  it('says to sign the manifest again', async () => {
    const manifest = desk();
    writeFileSync(signatureOf(manifest), '');
    expect((await addExtension('pricer', 'node', manifest)).notes).toEqual([
      expect.stringContaining('qordia manifest sign'),
    ]);
  });
});
