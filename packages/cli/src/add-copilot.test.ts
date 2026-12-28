import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it, vi } from 'vitest';

import { removeAgent } from './add-agent';
import { addCopilot } from './add-copilot';
import { createDesk } from './create';
import { newFolders, plainDesk, readJson } from './desk.fixture';
import { ownVersion } from './own';

const folder = newFolders('copilot');

/** What npm is asked to install, in place of running it. */
const npm = () => vi.fn(() => Promise.resolve());
const install = ['install', '--prefix', '.', `@qordia/copilot@${ownVersion()}`];

describe('qordia add copilot', () => {
  it('installs its package and lists it, with what the apps share and a model', async () => {
    const root = join(folder(), 'my-desk');
    await createDesk(root, 'vanilla');
    const manifest = join(root, 'qordia.json');
    const run = npm();
    const { folder: added, notes } = await addCopilot('anthropic', manifest, run);

    expect(run).toHaveBeenCalledExactlyOnceWith(install, root);
    expect(added).toBe(join(root, 'node_modules', '@qordia', 'copilot'));
    const { apps, agents } = readJson(manifest) as {
      apps: unknown[];
      agents: { endpoints: unknown[] };
    };
    expect(apps.at(-1)).toMatchObject({
      appId: 'copilot',
      title: 'Copilot',
      type: 'web',
      details: { url: 'node_modules/@qordia/copilot/dist/index.html' },
      interop: { userChannels: { listensFor: ['fdc3.instrument'] } },
      agent: { endpoints: ['anthropic'] },
    });
    expect(agents.endpoints).toMatchObject([
      { id: 'anthropic', model: { name: 'claude-opus-5-6', api: 'anthropic-messages' } },
    ]);
    expect(notes.join('\n')).toMatch(/key set anthropic[^]*launcher/);
  });

  it('says how to install the package if it may not', async () => {
    const { notes } = await addCopilot('ollama', plainDesk(folder()), undefined);
    expect(notes[0]).toBe(`Install its package: npm ${install.join(' ')}`);
  });

  it('changes nothing if the desk has it already, or npm fails', async () => {
    const manifest = plainDesk(folder());
    const before = readFileSync(manifest, 'utf8');
    const fails = () => Promise.reject(new Error('npm install failed'));
    await expect(addCopilot('ollama', manifest, fails)).rejects.toThrow('npm install failed');
    expect(readFileSync(manifest, 'utf8')).toBe(before);

    await addCopilot('ollama', manifest, npm());
    const once = readFileSync(manifest, 'utf8');
    const run = npm();
    await expect(addCopilot('ollama', manifest, run)).rejects.toThrow(/copilot[^]*nothing/);
    expect(run).not.toHaveBeenCalled();
    expect(readFileSync(manifest, 'utf8')).toBe(once);
  });

  it('is taken out by remove agent, which says that its package is left', async () => {
    const manifest = plainDesk(folder());
    await addCopilot('ollama', manifest, npm());
    const nobody = { platform: process.platform, home: folder(), env: {} };
    const lines = await removeAgent('copilot', manifest, nobody);
    expect(lines.join('\n')).toContain('npm uninstall @qordia/copilot');
    expect(readFileSync(manifest, 'utf8')).not.toContain('@qordia/copilot');
  });
});
