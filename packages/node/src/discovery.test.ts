import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, describe, expect, it, vi } from 'vitest';

import { bridgeFolder, find, running } from './discovery';

const folders: string[] = [];

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
  vi.restoreAllMocks();
});

/** A folder with a bridge file for each desk in `desks`, by id, with the pid of each. */
function bridgeFiles(desks: Record<string, number>): string {
  const folder = mkdtempSync(join(tmpdir(), 'qordia-bridge-'));
  folders.push(folder);
  for (const [id, pid] of Object.entries(desks)) {
    const file = { desk: { id, name: id }, pid, url: `ws://${id}`, apps: { prices: `${id}-1` } };
    writeFileSync(join(folder, `${id}.json`), JSON.stringify(file));
  }
  return folder;
}

const ALWAYS = { env: {}, running: () => true };

describe('bridgeFolder', () => {
  it('is in the folder for local data that the runtime uses', () => {
    const home = join('/home', 'ana');
    const local = join(home, 'AppData', 'Local');
    const share = join(home, '.local', 'share');
    const desktop = (root: string) => join(root, 'app.qordia.desktop', 'bridge');

    expect(bridgeFolder('win32', { LOCALAPPDATA: 'L:' }, home)).toBe(desktop('L:'));
    expect(bridgeFolder('win32', {}, home)).toBe(desktop(local));
    expect(bridgeFolder('darwin', {}, home)).toBe(
      desktop(join(home, 'Library', 'Application Support')),
    );
    expect(bridgeFolder('linux', { XDG_DATA_HOME: '/data' }, home)).toBe(desktop('/data'));
    expect(bridgeFolder('linux', { XDG_DATA_HOME: 'data' }, home)).toBe(desktop(share));
    expect(bridgeFolder('linux', {}, home)).toBe(desktop(share));
  });
});

describe('find', () => {
  it('finds the running desk that has the app', async () => {
    const folder = bridgeFiles({ acme: 1, gone: 2 });
    writeFileSync(join(folder, 'broken.json'), '{');
    writeFileSync(join(folder, 'other.json'), '{"desk":{}}');
    writeFileSync(join(folder, 'notes.txt'), 'not a bridge file');

    const found = await find(
      { appId: 'prices' },
      { ...ALWAYS, folder, running: (pid) => pid === 1 },
    );

    expect(found).toEqual({ url: 'ws://acme', secret: 'acme-1' });
  });

  it('needs the desk when more than one running desk has the app', async () => {
    const folder = bridgeFiles({ acme: 1, beta: 2 });

    const both = find({ appId: 'prices' }, { ...ALWAYS, folder });

    await expect(both).rejects.toMatchObject({
      code: 'invalid_input',
      message: 'more than one running desk has the app prices (acme, beta): give `desk`',
    });
    const beta = await find({ appId: 'prices', desk: 'beta' }, { ...ALWAYS, folder });
    expect(beta?.secret).toBe('beta-1');
  });

  it('finds nothing while no desk with the app runs', async () => {
    const folder = bridgeFiles({ acme: 1 });

    expect(await find({ appId: 'charts' }, { ...ALWAYS, folder })).toBeUndefined();
    expect(
      await find({ appId: 'prices' }, { ...ALWAYS, folder: join(folder, 'no') }),
    ).toBeUndefined();
  });

  it('uses the secret the runtime gave a program it started, which needs no app', async () => {
    const env = { QORDIA_BRIDGE_URL: 'ws://127.0.0.1:1', QORDIA_BRIDGE_SECRET: 's' };

    const given = await find({}, { ...ALWAYS, env, folder: 'unused' });
    const without = find({}, { ...ALWAYS, folder: 'unused' });

    expect(given).toEqual({ url: 'ws://127.0.0.1:1', secret: 's' });
    await expect(without).rejects.toMatchObject({ code: 'invalid_input' });
  });

  it('has a native app join the desk that started it, as its app and while that desk runs', async () => {
    const folder = bridgeFiles({ acme: 1, beta: 2 });
    const env = {
      QORDIA_BRIDGE_URL: 'ws://acme',
      QORDIA_BRIDGE_SECRET: 'its-own',
      QORDIA_APP_ID: 'prices',
    };
    const own = { url: 'ws://acme', secret: 'its-own' };
    const beta = { url: 'ws://beta', secret: 'beta-1' };
    const place = { ...ALWAYS, env, folder };

    expect(await find({ appId: 'prices' }, place)).toEqual(own);
    expect(await find({ appId: 'prices', desk: 'beta' }, place)).toEqual(beta);
    expect(await find({ appId: 'charts' }, place)).toBeUndefined();
    expect(await find({ appId: 'prices' }, { ...place, running: (pid) => pid === 2 })).toEqual(
      beta,
    );
  });
});

describe('running', () => {
  it('says whether a process runs, counting one the user may not signal', () => {
    expect(running(process.pid)).toBe(true);
    expect(running(0x7fff_fff0)).toBe(false);
    vi.spyOn(process, 'kill').mockImplementation(() => {
      throw Object.assign(new Error('not permitted'), { code: 'EPERM' });
    });
    expect(running(1)).toBe(true);
  });
});
