import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Readable } from 'node:stream';

import { afterAll, afterEach, expect, it, vi } from 'vitest';

import { main } from './program';
import { ask } from './runtime/ask';

vi.mock('./runtime/ask');
vi.mock('./runtime/find', () => ({
  findRuntime: (version: string) => Promise.resolve({ program: `qordia-${version}` }),
}));

const folder = mkdtempSync(join(tmpdir(), 'qordia-key-'));
const manifest = join(folder, 'qordia.json');
writeFileSync(manifest, JSON.stringify({ runtime: { version: '1.2.3' } }));

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});
afterEach(() => {
  vi.restoreAllMocks();
});

it('gives the key that is piped to it to the runtime that the desk names, on its stdin', async () => {
  const piped = Object.assign(Readable.from(['sk-1\n']), { isTTY: false });
  vi.spyOn(process, 'stdin', 'get').mockReturnValue(piped as unknown as typeof process.stdin);

  await main(['key', 'set', 'claude', '--manifest', manifest]);
  await main(['key', 'remove', 'claude', '--manifest', manifest]);

  const calls = vi.mocked(ask).mock.calls;
  expect(calls).toEqual([
    [
      'qordia-1.2.3',
      ['--set-key', 'claude', '--manifest', manifest],
      { minutes: 2, input: 'sk-1\n' },
    ],
    ['qordia-1.2.3', ['--remove-key', 'claude', '--manifest', manifest], { minutes: 2 }],
  ]);
});
