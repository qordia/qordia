import { createHash, generateKeyPairSync } from 'node:crypto';
import { chmodSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { flattenedVerify, importJWK } from 'jose';
import { afterAll, describe, expect, it } from 'vitest';

import { keySigner, publicJwk } from '../sign';
import { runtimePlatform } from './platform';
import { engine } from '../engine';
import {
  RELEASE_HEADER,
  RUNTIME_FOLDER,
  SIGNATURE,
  STATEMENT,
  runtimeStatement,
  signRuntime,
} from './release';

const MOST = 8;

const folder = mkdtempSync(join(tmpdir(), 'qordia-release-'));
afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

/** A runtime's folder holding `files`, by path. */
function runtime(name: string, files: Record<string, string>): string {
  const root = join(folder, name);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(join(root, path, '..'), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

const sha256 = (text: string) => createHash('sha256').update(text).digest('hex');

describe('a release of the runtime', () => {
  it('keeps its files under the names the launcher reads', async () => {
    const layout = (await engine()).runtimeLayout();
    expect(layout).toEqual([STATEMENT, SIGNATURE, RUNTIME_FOLDER]);
  });

  it('names the platform of each computer the runtime is built for', () => {
    expect(runtimePlatform('win32', 'x64')).toBe('win32-x64');
    expect(runtimePlatform('win32', 'arm64')).toBe('win32-arm64');
    expect(runtimePlatform('darwin', 'arm64')).toBe('darwin-universal');
    expect(runtimePlatform('darwin', 'x64')).toBe('darwin-universal');
    expect(runtimePlatform('linux', 'x64')).toBe('linux-x64');
    expect(() => runtimePlatform('linux', 'arm64')).toThrow(
      'the Qordia runtime is not built for linux-arm64',
    );
  });

  it('lists every file of a platform, in order, with its size and hash', () => {
    const files = { 'qordia-shell.exe': 'MZ program', 'modules/@qordia/dock/index.js': 'dock' };
    const root = runtime('windows', files);
    const statement = runtimeStatement(
      '1.2.3',
      { 'win32-x64': { program: 'qordia-shell.exe', folder: root } },
      MOST,
    );
    expect(statement).toEqual({
      version: '1.2.3',
      platforms: {
        'win32-x64': {
          program: 'qordia-shell.exe',
          files: [
            { path: 'modules/@qordia/dock/index.js', bytes: 4, sha256: sha256('dock') },
            {
              path: 'qordia-shell.exe',
              bytes: 10,
              sha256: sha256('MZ program'),
              executable: true,
            },
          ],
        },
      },
    });
  });
});

describe("a release's statement", () => {
  it.runIf(process.platform !== 'win32')('marks the files the system may run', () => {
    const root = runtime('mac', { 'Qordia.app/Contents/MacOS/helper': '#!', 'a.txt': 'a' });
    chmodSync(join(root, 'Qordia.app/Contents/MacOS/helper'), 0o755);
    const built = { 'darwin-universal': { program: 'a.txt', folder: root } };
    const [listed] =
      runtimeStatement('1.0.0', built, MOST).platforms['darwin-universal']?.files ?? [];
    expect(listed).toMatchObject({ path: 'Qordia.app/Contents/MacOS/helper', executable: true });
  });

  it('refuses a folder without its program, with a link, or with too many files', () => {
    const empty = runtime('empty', { 'readme.txt': '' });
    const built = (root: string) => ({ 'linux-x64': { program: 'qordia-shell', folder: root } });
    expect(() => runtimeStatement('1.0.0', built(empty), MOST)).toThrow('holds no qordia-shell');
    const many = runtime('many', {});
    mkdirSync(many, { recursive: true });
    for (let i = 0; i <= MOST; i += 1) writeFileSync(join(many, `${String(i)}.js`), '');
    expect(() => runtimeStatement('1.0.0', built(many), MOST)).toThrow('more than 8 files');
    const linked = runtime('linked', { qordia: '' });
    try {
      symlinkSync(join(linked, 'qordia'), join(linked, 'qordia-shell'), 'file');
    } catch {
      return; // Windows lets only some users make links.
    }
    expect(() => runtimeStatement('1.0.0', built(linked), MOST)).toThrow(
      'neither a file nor a folder',
    );
  });
});

describe("a release's signature", () => {
  it('signs the statement for its version, as a signature of no other kind', async () => {
    const key = generateKeyPairSync('ec', { namedCurve: 'P-256' }).privateKey;
    const bytes = Buffer.from('{"version":"1.2.3"}');
    const [encoded = '', , signature = ''] = signRuntime(keySigner(key), '1.2.3', bytes)
      .trim()
      .split('.');
    const header: unknown = JSON.parse(Buffer.from(encoded, 'base64url').toString());
    const jwk = publicJwk(key);
    expect(header).toEqual({
      alg: 'ES256',
      kid: jwk.kid,
      [RELEASE_HEADER]: '1.2.3',
      crit: [RELEASE_HEADER],
    });
    const options = { algorithms: ['ES256'], crit: { [RELEASE_HEADER]: true } };
    const payload = bytes.toString('base64url');
    const verified = flattenedVerify(
      { protected: encoded, payload, signature },
      await importJWK(jwk, 'ES256'),
      options,
    );
    await expect(verified).resolves.toBeDefined();
  });
});
