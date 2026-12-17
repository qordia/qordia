import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import {
  afterAll,
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
  vi,
  type MockInstance,
} from 'vitest';

import { main } from './program';

const folder = mkdtempSync(join(tmpdir(), 'qordia-program-'));
afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

let printed: MockInstance<typeof console.log>;
let failed: MockInstance<typeof console.error>;
beforeEach(() => {
  printed = vi.spyOn(console, 'log').mockImplementation(() => undefined);
  failed = vi.spyOn(console, 'error').mockImplementation(() => undefined);
  vi.spyOn(process.stdout, 'write').mockImplementation(() => true);
  vi.spyOn(process.stderr, 'write').mockImplementation(() => true);
});
afterEach(() => {
  vi.restoreAllMocks();
  process.exitCode = undefined;
});

/** The code `qordia <args>` exits with, after commands that set none. */
async function exitCode(...args: string[]): Promise<number> {
  await main(args);
  return Number(process.exitCode ?? 0);
}

describe('qordia', () => {
  it.each([
    [[]],
    [['nothing']],
    [['manifest', 'keygen']],
    [['manifest', 'keygen', 'a.pem', 'b.pem']],
    [['manifest', 'sign', 'qordia.json', '--key', 'key.pem']],
    [['theme', 'validate', '--key', 'key.pem']],
    [['theme', 'preview', '--port', '70000']],
    [['extension', 'pack', '--out', 'out', '--bin', 'pricer.exe']],
    [['extension', 'pack', '--bin', 'win32-x64=pricer.exe']],
  ])('exits with 2 for %j, which is no command', async (args) => {
    expect(await exitCode(...args)).toBe(2);
  });

  it('exits with 0 when asked for help', async () => {
    expect(await exitCode('--help')).toBe(0);
    expect(await exitCode('manifest', 'sign', '--help')).toBe(0);
  });

  it('runs a command, and says which one failed and why, exiting with 1', async () => {
    const key = join(folder, 'key.pem');
    expect(await exitCode('manifest', 'keygen', key)).toBe(0);
    expect(existsSync(key)).toBe(true);
    expect(String(printed.mock.calls[0]?.[0])).toMatch(/"kty":"EC"/);
    expect(await exitCode('manifest', 'keygen', key)).toBe(1);
    expect(String(failed.mock.calls[0]?.[0])).toMatch(/^qordia manifest keygen: /);
  });
});
