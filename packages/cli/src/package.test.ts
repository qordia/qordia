import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { describe, expect, it } from 'vitest';

import { newFolders, withModels, writeFiles } from './desk.fixture';
import { checkDesk } from './engine';
import { describeIssues } from './issues';
import { filesOf, packageShared } from './package';
import { signatureOf, writeKey } from './sign';

const newFolder = newFolders('package');

/**
 * A desk with a built app, `apps/a/dist`, an icon and a module in a folder, beside what npm
 * installed in it and its `.env`, whose manifest has `more` after its apps. Returns its manifest.
 */
function desk(more = ''): string {
  const folder = newFolder();
  writeFiles(folder, {
    'apps/a/dist/index.html': '<title>A</title>',
    'apps/a/dist/assets/a.js': 'a',
    'apps/a/src/main.js': 'not built',
    'icon.png': 'png',
    'modules/log/qordia-module.json': '{}',
    'modules/log/.env': 'TOKEN=secret',
    'modules/log/node_modules/x/index.js': 'x',
    'qordia.json': `{
  "platform": { "id": "my-desk", "name": "My Desk", "icon": "icon.png" },
  "apps": [{ "appId": "a", "title": "A", "type": "web", "details": { "url": "apps/a/dist/index.html" } }],
  "modules": [{ "source": "./modules/log", "permissions": [] }]${more}
}
`,
  });
  return join(folder, 'qordia.json');
}

const URL_GIVEN = 'https://desks.example/trading/';

it('qordia package names the endpoints that a desk from a web server cannot reach', async () => {
  const models = withModels({
    ollama: 'http://localhost:11434/v1/',
    acme: 'https://models.acme.example/',
  });
  const notes = await packageShared(desk(models), {});
  expect(notes.filter((note) => note.includes('cannot call ollama of'))).toHaveLength(1);
});

it('qordia package writes an app that is an npm package, which nothing installs there', async () => {
  const manifest = desk();
  const text = readFileSync(manifest, 'utf8').replaceAll('apps/a/', 'node_modules/@acme/a/');
  writeFiles(dirname(manifest), {
    'qordia.json': text,
    'node_modules/@acme/a/dist/index.html': '<title>A</title>',
  });
  await packageShared(manifest, {});
  const page = 'dist/web/node_modules/@acme/a/dist/index.html';
  expect(existsSync(join(dirname(manifest), page))).toBe(true);
});

describe('qordia package of a desk with native apps', () => {
  /** The desk, whose one app is the program at `path`. */
  function native(path: string): string {
    const manifest = desk();
    const app = { appId: 'risk', title: 'Risk', type: 'native', details: { path } };
    const platform = { id: 'my-desk', name: 'My Desk' };
    writeFiles(dirname(manifest), {
      'qordia.json': JSON.stringify({ platform, apps: [app] }),
      'tools/risk/risk.exe': 'MZ',
      'tools/risk/app/node_modules/dep/index.js': '',
      'tools/risk/.env': 'SECRET=1',
    });
    return manifest;
  }

  it("takes the folder of the desk's own program along in an installer, and to no web server", async () => {
    const manifest = native('./tools/risk/risk.exe');
    const checked = await checkDesk(readFileSync(manifest), pathToFileURL(manifest).href);
    const files = filesOf(manifest, checked, join(newFolder(), 'out'));
    expect(files.map(([from]) => basename(from)).sort()).toEqual(['index.js', 'risk.exe']);
    await expect(packageShared(manifest, {})).rejects.toThrow(/From a web server, [^]*no programs/);
  });

  it('says what a desk on a web server needs for them to start', async () => {
    const notes = await packageShared(native('excel.exe'), {});
    expect(notes.some((note) => note.includes('AllowedNativeApps'))).toBe(true);
  });
});

describe('qordia package', () => {
  it('writes the manifest as it is, with the files it names and no others', async () => {
    const manifest = desk();
    const notes = await packageShared(manifest, {});
    const out = join(dirname(manifest), 'dist', 'web');
    expect(notes[0]).toContain(out);
    expect(notes[1]).toMatch(/--url/);
    expect(readFileSync(join(out, 'qordia.json'))).toEqual(readFileSync(manifest));
    const written = readdirSync(out, { recursive: true, withFileTypes: true })
      .filter((entry) => entry.isFile())
      .map((entry) =>
        join(entry.parentPath, entry.name)
          .slice(out.length + 1)
          .replaceAll('\\', '/'),
      )
      .sort();
    expect(written).toEqual([
      '.qordia-package',
      'apps/a/dist/assets/a.js',
      'apps/a/dist/index.html',
      'icon.png',
      'modules/log/qordia-module.json',
      'qordia.json',
    ]);
  });

  it('writes the link and the shortcuts that open it from its URL, and signs it there', async () => {
    const manifest = desk();
    const unsigned = await packageShared(manifest, { url: URL_GIVEN });
    expect(unsigned.some((note) => note.startsWith('Signed it'))).toBe(false);
    const key = join(dirname(manifest), 'desk.key');
    writeKey(key);
    const notes = await packageShared(manifest, { url: URL_GIVEN, key });
    const dist = join(dirname(manifest), 'dist');
    const link = 'qordia://launch?manifest=https%3A%2F%2Fdesks.example%2Ftrading%2Fqordia.json';
    expect(notes).toContain(`Its users open it with ${link}`);
    expect(readFileSync(join(dist, 'my-desk.url'), 'utf8')).toBe(
      `[InternetShortcut]\r\nURL=${link}\r\n`,
    );
    expect(readFileSync(join(dist, 'my-desk.webloc'), 'utf8')).toContain(
      `<string>${link}</string>`,
    );
    expect(readFileSync(signatureOf(join(dist, 'web', 'qordia.json')), 'utf8')).toMatch(/^ey/);
  });

  it('writes again over a package it wrote, and over nothing else, such as another desk', async () => {
    const manifest = desk();
    await packageShared(manifest, {});
    await packageShared(manifest, {});
    const other = join(dirname(manifest), 'other');
    mkdirSync(other);
    writeFileSync(join(other, 'qordia.json'), '{}');
    await expect(packageShared(manifest, { out: other })).rejects.toThrow(
      /holds files qordia package did not write/,
    );
    expect(readFileSync(join(other, 'qordia.json'), 'utf8')).toBe('{}');
    await expect(packageShared(manifest, { out: dirname(manifest) })).rejects.toThrow(
      /holds the desk/,
    );
  });
});

describe('qordia package refuses', () => {
  it('a desk that could not open from a web server, saying where and how to fix it', async () => {
    const manifest = desk(',\n  "extensions": [{ "source": "./extensions/pricer" }]');
    await expect(packageShared(manifest, {})).rejects.toThrow(
      /^From a web server, the desk has problems:\n.*qordia\.json:5:3: extensions: a desk from a URL has no extensions\n {2}fix: .*\n {2}see https:\/\/qordia\.app\/docs\/manifest#extensions$/,
    );
  });

  it('npm packages that the runtime does not hold, and pages that are not built', async () => {
    const theme = desk(',\n  "theme": { "source": "@acme/theme" }');
    await expect(packageShared(theme, {})).rejects.toThrow(
      /theme\.source: `@acme\/theme` is an npm/,
    );
    const unbuilt = desk();
    rmSync(join(dirname(unbuilt), 'apps', 'a', 'dist'), { recursive: true });
    await expect(packageShared(unbuilt, {})).rejects.toThrow(/is not there: build the apps first/);
  });

  it("an app whose page is in the desk's own folder, as the app would be the whole desk", async () => {
    const folder = newFolder();
    const app = '{ "appId": "a", "title": "A", "type": "web", "details": { "url": "index.html" } }';
    writeFiles(folder, {
      'index.html': '<title>A</title>',
      'qordia.json': `{ "platform": { "id": "my-desk", "name": "My Desk" }, "apps": [${app}] }`,
    });
    await expect(packageShared(join(folder, 'qordia.json'), {})).rejects.toThrow(
      /names a file in the desk's own folder/,
    );
  });

  it('a module that is not there, and --out inside what it copies', async () => {
    const manifest = desk();
    const app = join(dirname(manifest), 'apps', 'a', 'dist');
    await expect(packageShared(manifest, { out: join(app, 'web') })).rejects.toThrow(
      /is inside .*: name another with --out/,
    );
    rmSync(join(dirname(manifest), 'modules', 'log'), { recursive: true });
    await expect(packageShared(manifest, {})).rejects.toThrow(
      /which is not there: put it there, or change the manifest/,
    );
  });

  it('--key without --url, and a URL it cannot be opened from', async () => {
    const manifest = desk();
    const key = join(dirname(manifest), 'desk.key');
    await expect(packageShared(manifest, { key })).rejects.toThrow(/give its --url too/);
    await expect(packageShared(manifest, { url: 'http://desks.example/' })).rejects.toThrow(
      /is not an https URL/,
    );
  });
});

describe('a manifest problem', () => {
  it('is told at its field, or the nearest field above it that the file has', () => {
    const text = '{\n  "team": {\n    "roles": { "a b": { "source": 1 } }\n  }\n}\n';
    const at = (path: string) => describeIssues('q.json', text, [{ path, problem: 'p', fix: 'f' }]);
    expect(at('team.roles["a b"].source')).toMatch(
      /^q\.json:3:25: team\.roles\["a b"\]\.source: p/,
    );
    expect(at('team.roles["a b"].integrity')).toMatch(/^q\.json:3:16: /);
    expect(at('.')).toBe('q.json:1:1: p\n  fix: f\n  see https://qordia.app/docs/manifest');
    const list = '{\n  "apps": [\n    { "appId": "a" }\n  ]\n}\n';
    const element = describeIssues('q.json', list, [{ path: 'apps[0]', problem: 'p', fix: 'f' }]);
    expect(element).toMatch(/^q\.json:3:5: apps\[0\]: p/);
  });
});
