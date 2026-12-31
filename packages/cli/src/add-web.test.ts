import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { addApp, addModule, addNative } from './add-web';
import { moduleId } from './adding';
import { newFolders, plainDesk, readJson as read, withModels } from './desk.fixture';
import { validateDesk } from './validate';

const folder = newFolders('add-web');
const desk = (more = '') => plainDesk(folder(), more);

describe('qordia add app', () => {
  it('writes the app in its framework, and lists it with the page its build writes', async () => {
    const manifest = desk();
    const { folder, notes } = await addApp('blotter', 'vue', manifest);
    expect(folder).toBe(join(dirname(manifest), 'apps', 'blotter'));
    expect(notes).toEqual([]);
    expect(read(join(folder, 'package.json'))).toMatchObject({ name: 'blotter' });
    expect(readFileSync(join(folder, 'index.html'), 'utf8')).toContain('<title>Blotter</title>');
    expect(existsSync(join(folder, 'src', 'App.vue'))).toBe(true);
    const shared = ['fdc3.instrument'];
    expect(read(manifest)).toMatchObject({
      apps: [
        {
          appId: 'blotter',
          title: 'Blotter',
          details: { url: 'apps/blotter/dist/index.html' },
          interop: { userChannels: { broadcasts: shared, listensFor: shared } },
        },
      ],
    });
  });

  it('lists the first app of a desk that lists none', async () => {
    const manifest = join(folder(), 'qordia.json');
    writeFileSync(manifest, '{ "platform": { "id": "my-desk", "name": "My Desk" } }\n');
    await addApp('blotter', 'vanilla', manifest);
    expect(read(manifest)).toMatchObject({ apps: [{ appId: 'blotter' }] });
  });

  it('refuses a folder that is there, and an app that the desk would not open with', async () => {
    const manifest = desk();
    await addApp('blotter', 'vanilla', manifest);
    await expect(addApp('blotter', 'vanilla', manifest)).rejects.toThrow(/there already/);
    const listed = desk(withModels({ news: 'https://models.acme.example/' }));
    const before = readFileSync(listed, 'utf8');
    await expect(addApp('news', 'vanilla', listed)).rejects.toThrow(
      /would not open with the app news[^]*endpoints/,
    );
    expect(readFileSync(listed, 'utf8')).toBe(before);
    expect(existsSync(join(dirname(listed), 'apps'))).toBe(false);
  });
});

describe('qordia add app --native', () => {
  it('lists the program, and writes nothing else', async () => {
    const manifest = desk();
    const path = String.raw`%ProgramFiles%\Acme\risk.exe`;
    expect(await addNative('risk-monitor', path, manifest)).toHaveLength(1);
    const entry = { appId: 'risk-monitor', title: 'Risk Monitor', type: 'native' };
    expect(read(manifest)).toMatchObject({ apps: [{ ...entry, details: { path } }] });
    expect(existsSync(join(dirname(manifest), 'apps'))).toBe(false);
    expect(await validateDesk(manifest)).toEqual([]);
  });

  it('refuses a program that no desk starts', async () => {
    const manifest = desk();
    const before = readFileSync(manifest, 'utf8');
    await expect(addNative('shell', 'cmd.exe', manifest)).rejects.toThrow(
      /would not open with the app shell[^]*shell/,
    );
    expect(readFileSync(manifest, 'utf8')).toBe(before);
  });
});

describe('qordia add module', () => {
  it("lists it after Qordia's own modules, which a desk with no list had", async () => {
    const manifest = desk();
    const { folder } = await addModule('channel-log', manifest);
    const module = read(join(folder, 'qordia-module.json')) as { id: string; title: string };
    expect([module.id, module.title]).toEqual(['my-desk.channel-log', 'Channel Log']);
    expect(read(join(folder, 'package.json'))).toMatchObject({ name: 'my-desk-channel-log' });
    const { modules } = read(manifest) as { modules: { source: string }[] };
    expect(modules.map(({ source }) => source)).toContain('@qordia/launcher');
    expect(modules.at(-1)).toEqual({ source: './modules/channel-log', permissions: [] });
    // The desk and the module's manifest, as the runtime reads them.
    expect(await validateDesk(manifest)).toEqual([]);
  });

  it('adds it last to a list the desk has', async () => {
    const manifest = desk(',\n  "modules": []');
    await addModule('channel-log', manifest);
    expect(read(manifest)).toMatchObject({
      modules: [{ source: './modules/channel-log', permissions: [] }],
    });
  });
});

describe("a module's id", () => {
  it("is the desk's id and the module's name, if that is an id", async () => {
    expect(await moduleId('my-desk', 'log')).toBe('my-desk.log');
    await expect(moduleId('my-desk', 'Not A Name')).rejects.toThrow(/is not a module's id/);
  });
});
