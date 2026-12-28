import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { newFolders, readJson, writeFiles } from './desk.fixture';
import { serveApps, watchModules } from './dev';

const newFolder = newFolders('dev');
const SLOW = 30_000;

/**
 * A stand-in for Vite in the desk's `node_modules`: its program serves on the port it is given,
 * but in a project named `quits`, and its build reports one build, which fails in a folder named
 * `broken`, and writes `closed` in the folder when it is closed.
 */
const VITE = {
  'node_modules/vite/package.json': '{ "name": "vite", "version": "0.0.0", "main": "index.mjs" }',
  'node_modules/vite/bin/vite.js': `
const { createServer } = require('node:http');
const args = process.argv.slice(2);
if (process.cwd().endsWith('quits')) process.exit(1);
const server = createServer((_, response) => response.end('served'));
server.listen(Number(args[args.indexOf('--port') + 1]), '127.0.0.1');
`,
  'node_modules/vite/index.mjs': `
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
export async function build({ root }) {
  const listeners = [];
  setTimeout(() => {
    for (const listener of listeners) listener({ code: root.includes('broken') ? 'ERROR' : 'END' });
  }, 10);
  return {
    on: (_, listener) => listeners.push(listener),
    close: async () => writeFileSync(join(root, 'closed'), ''),
  };
}
`,
};

/** A desk in a new folder, with `files`, whose manifest has `apps` and `modules`. */
function desk(apps: object[], modules: object[], files: Record<string, string>): string {
  const folder = newFolder();
  const manifest = { platform: { id: 'dev-desk', name: 'Dev Desk' }, apps, modules };
  writeFiles(folder, { 'qordia.json': JSON.stringify(manifest, null, 2), ...files });
  return join(folder, 'qordia.json');
}

const app = (appId: string, url: string) => ({
  appId,
  title: appId,
  type: 'web',
  details: { url },
});

describe("qordia dev's apps", () => {
  it(
    'serves each project an app is built from, once, and names its pages in qordia.dev.json',
    async () => {
      const manifest = desk(
        [
          app('a', 'apps/a/dist/index.html'),
          app('b', 'https://b.example/'),
          app('c', 'apps/a/dist/c.html'),
          app('d', 'pages/d.html'),
          app('e', 'node_modules/@acme/e/dist/index.html'),
          { appId: 'f', title: 'F', type: 'web' },
        ],
        [],
        { ...VITE, 'apps/a/package.json': '{}', 'node_modules/@acme/e/package.json': '{}' },
      );
      const { started, file } = await serveApps(manifest);
      try {
        expect(started).toHaveLength(1);
        const { apps } = readJson(file) as { apps: { details?: { url: string } }[] };
        const urls = apps.map(({ details }) => details?.url);
        const [served = ''] = urls;
        expect(served).toMatch(/^http:\/\/127\.0\.0\.1:\d+\/index\.html$/);
        expect(urls.slice(1, 5)).toEqual([
          'https://b.example/',
          served.replace('index.html', 'c.html'),
          'pages/d.html',
          'node_modules/@acme/e/dist/index.html',
        ]);
        expect(await (await fetch(served)).text()).toBe('served');
      } finally {
        await Promise.all(started.map((each) => each.stop()));
      }
    },
    SLOW,
  );

  it('starts nothing for a desk that lists no apps', async () => {
    const manifest = join(newFolder(), 'qordia.json');
    writeFiles(dirname(manifest), {
      'qordia.json': '{ "platform": { "id": "dev-desk", "name": "Dev Desk" } }',
    });
    const { started, file } = await serveApps(manifest);
    expect(started).toEqual([]);
    expect(readJson(file)).toEqual(readJson(manifest));
  });
});

describe("qordia dev's apps that do not start", () => {
  it(
    'stops the dev servers it started when one does not start, and says which',
    async () => {
      const manifest = desk(
        [app('a', 'apps/a/dist/index.html'), app('q', 'quits/dist/index.html')],
        [],
        { ...VITE, 'apps/a/package.json': '{}', 'quits/package.json': '{}' },
      );
      await expect(serveApps(manifest)).rejects.toThrow(/dev server of .*quits did not start/);
    },
    SLOW,
  );

  it('says how to get Vite for a project where Node.js finds none it can load', async () => {
    // Found before any other, as pnpm gives its programs the repo's Vite through NODE_PATH.
    const manifest = desk([app('a', 'apps/a/dist/index.html')], [], {
      'node_modules/vite/package.json': '{ "name": "vite", "exports": {} }',
      'apps/a/package.json': '{}',
    });
    await expect(serveApps(manifest)).rejects.toThrow(/apps.a has no Vite. Run npm install/);
  });
});

describe("qordia dev's modules", () => {
  it(
    'builds each module that Vite builds, and stops watching it when stopped',
    async () => {
      const vite = '{ "devDependencies": { "vite": "*" } }';
      const manifest = desk(
        [],
        [{ source: './modules/log' }, { source: './modules/plain' }, { source: './modules/own' }],
        {
          ...VITE,
          'modules/log/package.json': vite,
          'modules/plain/qordia-module.json': '{}',
          'modules/own/package.json': '{ "dependencies": {} }',
        },
      );
      const started = await watchModules(manifest);
      expect(started).toHaveLength(1);
      await Promise.all(started.map((each) => each.stop()));
      expect(await started[0]?.ended).toBe(0);
      expect(existsSync(join(manifest, '..', 'modules', 'log', 'closed'))).toBe(true);
    },
    SLOW,
  );

  it(
    'stops watching every module when one does not build',
    async () => {
      const vite = '{ "dependencies": { "vite": "*" } }';
      const manifest = desk([], [{ source: './modules/log' }, { source: './modules/broken' }], {
        ...VITE,
        'modules/log/package.json': vite,
        'modules/broken/package.json': vite,
      });
      await expect(watchModules(manifest)).rejects.toThrow(/modules.broken did not build/);
      for (const module of ['log', 'broken']) {
        expect(existsSync(join(manifest, '..', 'modules', module, 'closed'))).toBe(true);
      }
    },
    SLOW,
  );
});
