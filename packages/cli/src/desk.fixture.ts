/** Desks and other files for tests, each in a new folder of a temporary one, removed after them. */
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

import { afterAll } from 'vitest';

/** Gives a new folder at each call, in a temporary folder that goes after the file's tests. */
export function newFolders(name: string): () => string {
  const root = mkdtempSync(join(tmpdir(), `qordia-${name}-`));
  afterAll(() => {
    // Windows may hold a program for a moment after it ends.
    rmSync(root, { recursive: true, force: true, maxRetries: 8 });
  });
  let made = 0;
  return () => {
    made += 1;
    const folder = join(root, String(made));
    mkdirSync(folder);
    return folder;
  };
}

/** Writes `files`, by their paths, into `folder`. */
export function writeFiles(folder: string, files: Readonly<Record<string, string>>): void {
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, path)), { recursive: true });
    writeFileSync(join(folder, path), text);
  }
}

/** Writes the manifest of the desk `my-desk` into `folder`, with `more` after its apps. */
export function plainDesk(folder: string, more = ''): string {
  writeFiles(folder, {
    'qordia.json': `{\n  "platform": { "id": "my-desk", "name": "My Desk" },\n  "apps": []${more}\n}\n`,
  });
  return join(folder, 'qordia.json');
}

/** What follows a desk's apps in its manifest to give its agents `models`: a URL for each id. */
export function withModels(models: Readonly<Record<string, string>>): string {
  const endpoints = Object.entries(models).map(([id, url]) => ({
    id,
    kind: 'model',
    url,
    auth: { type: 'none' },
  }));
  return `,\n  "agents": ${JSON.stringify({ endpoints })}`;
}

export const readJson = (path: string): unknown => JSON.parse(readFileSync(path, 'utf8'));
