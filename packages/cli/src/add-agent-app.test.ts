import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { removeAgent } from './add-agent';
import { type AgentTemplate, addAgentApp } from './add-agent-app';
import { createDesk } from './create';
import { newFolders, plainDesk, readJson, withModels } from './desk.fixture';
import type { Provider } from './model-endpoint';
import { ownVersion } from './own';

const folder = newFolders('agent-app');

interface Desk {
  apps: { appId: string; type: string; agent?: { tools: string[]; endpoints: string[] } }[];
  agents: { endpoints: { id: string; url: string; model?: { name: string; api: string } }[] };
}

const deskIn = (manifest: string) => readJson(manifest) as Desk;

/** The text of `file` of the agent in `added`. */
const textOf = (added: string, file: string) => readFileSync(join(added, file), 'utf8');

describe('qordia add agent, from a template', () => {
  it('adds an agent to a new desk, with what its apps share and a model', async () => {
    const root = join(folder(), 'my-desk');
    await createDesk(root, 'vanilla');
    const manifest = join(root, 'qordia.json');
    const { folder: added, notes } = await addAgentApp('assistant', 'web', 'ollama', manifest);

    expect(added).toBe(join(root, 'apps', 'assistant'));
    const { apps, agents } = deskIn(manifest);
    expect(apps.at(-1)).toMatchObject({
      appId: 'assistant',
      title: 'Assistant',
      type: 'web',
      details: { url: 'apps/assistant/dist/index.html' },
      interop: { userChannels: { listensFor: ['fdc3.instrument'] } },
      agent: { endpoints: ['ollama'] },
    });
    expect(agents.endpoints).toEqual([
      {
        id: 'ollama',
        kind: 'model',
        url: 'http://localhost:11434/v1/',
        auth: { type: 'none' },
        model: { name: 'qwen3:8b', api: 'openai-chat-completions' },
      },
    ]);
    expect(notes.join('\n')).toMatch(/ollama pull qwen3:8b[^]*launcher/);
    expect(textOf(added, 'src/main.js')).toContain('// Assistant, an agent of the desk');
  });

  it.each([
    ['web', 'anthropic', '@ai-sdk/anthropic', 'anthropic-messages'],
    ['node', 'openai', '@ai-sdk/openai', 'openai-responses'],
  ] as [AgentTemplate, Provider, string, string][])(
    'writes a %s agent with a model of %s, whose key the desk asks for',
    async (template, provider, sdk, api) => {
      const manifest = plainDesk(folder());
      const { folder: added, notes } = await addAgentApp('helper', template, provider, manifest);
      expect(notes.join('\n')).toContain(`npx qordia key set ${provider}`);
      expect(notes.join('\n')).toContain("None of the desk's apps says which contexts it shares");
      expect(readJson(join(added, 'package.json'))).toMatchObject({
        name: 'my-desk-helper',
        dependencies: { [sdk]: '^4.0.0' },
      });
      expect(textOf(added, 'src/model.js')).toContain(`from '${sdk}'`);
      expect(deskIn(manifest).agents.endpoints[0]?.model?.api).toBe(api);
      expect(existsSync(join(added, 'index.html'))).toBe(template === 'web');
    },
  );
});

describe("a desk's endpoints", () => {
  it('get each model once, under the id that the desk has for it', async () => {
    const manifest = plainDesk(folder(), withModels({ mine: 'http://localhost:11434/v1/' }));
    await addAgentApp('one', 'node', 'ollama', manifest);
    await addAgentApp('two', 'node', 'anthropic', manifest);
    const { apps, agents } = deskIn(manifest);
    expect(agents.endpoints.map(({ id }) => id)).toEqual(['mine', 'anthropic']);
    expect(apps.map(({ agent }) => agent?.endpoints)).toEqual([['mine'], ['anthropic']]);
  });

  it('say which model to ask for, which a new agent leaves as it is', async () => {
    const manifest = plainDesk(folder(), withModels({ mine: 'http://localhost:11434/v1/' }));
    await addAgentApp('one', 'node', 'ollama', manifest);
    const desk = deskIn(manifest);
    const [mine] = desk.agents.endpoints;
    expect(mine?.model).toEqual({ name: 'qwen3:8b', api: 'openai-chat-completions' });

    const model = { name: 'gpt-oss:20b', api: 'openai-chat-completions' };
    writeFileSync(
      manifest,
      JSON.stringify({ ...desk, agents: { endpoints: [{ ...mine, model }] } }),
    );
    const { notes } = await addAgentApp('two', 'node', 'ollama', manifest);
    expect(notes.join('\n')).toContain('ollama pull gpt-oss:20b');
    expect(deskIn(manifest).agents.endpoints).toEqual([{ ...mine, model }]);
  });

  it('may need the runtime of this CLI, which the desk is told if it names another', async () => {
    const add = async (version: string) => {
      const manifest = plainDesk(folder(), `,\n  "runtime": { "version": "${version}" }`);
      return (await addAgentApp('helper', 'node', 'ollama', manifest)).notes.join('\n');
    };
    expect(await add('0.0.1')).toContain(`set its runtime.version to ${ownVersion()}`);
    expect(await add(ownVersion())).not.toContain('runtime.version');
  });

  it('are not written over: a desk that would not open stays as it is', async () => {
    const manifest = plainDesk(folder(), withModels({ ollama: 'https://models.acme.example/' }));
    const before = readFileSync(manifest, 'utf8');
    const adding = addAgentApp('helper', 'node', 'ollama', manifest);
    await expect(adding).rejects.toThrow(/would not open with the agent[^]*ollama/);
    expect(readFileSync(manifest, 'utf8')).toBe(before);
    expect(existsSync(join(dirname(manifest), 'apps'))).toBe(false);
  });

  it.each(['{ "endpoints": {} }', '[]'])('are left as they are if agents is %s', async (agents) => {
    const manifest = plainDesk(folder(), `,\n  "agents": ${agents}`);
    const before = readFileSync(manifest, 'utf8');
    await expect(addAgentApp('helper', 'node', 'ollama', manifest)).rejects.toThrow(
      'agents.endpoints that are not a list',
    );
    expect(readFileSync(manifest, 'utf8')).toBe(before);
  });
});

describe('qordia remove agent', () => {
  const nobody = { platform: process.platform, home: folder(), env: {} };

  /** A desk with the agent `helper`, and a workspace that opens `appId`. */
  async function deskWith(appId: string): Promise<string> {
    const manifest = plainDesk(folder());
    await addAgentApp('helper', 'web', 'ollama', manifest);
    const workspaces = [{ id: 'start', title: 'Start', apps: [{ appId }] }];
    writeFileSync(manifest, JSON.stringify({ ...deskIn(manifest), workspaces }));
    return manifest;
  }

  it('takes it out of the desk, and leaves its code and its endpoint', async () => {
    const manifest = plainDesk(folder());
    const { folder: added } = await addAgentApp('helper', 'web', 'ollama', manifest);
    const lines = await removeAgent('helper', manifest, nobody);
    expect(lines.join('\n')).toContain(`Its code is still in ${added}`);
    expect(lines.at(-1)).toContain('still has what it called: ollama');
    expect(deskIn(manifest).agents.endpoints).toHaveLength(1);
    expect(deskIn(manifest).apps).toEqual([]);
    expect(existsSync(added)).toBe(true);
  });

  it('refuses if the desk opens only with it, and not if it does not open anyway', async () => {
    const opens = await deskWith('helper');
    await expect(removeAgent('helper', opens, nobody)).rejects.toThrow(/without the agent helper/);
    expect(deskIn(opens).apps).toHaveLength(1);

    const broken = await deskWith('gone');
    await removeAgent('helper', broken, nobody);
    expect(deskIn(broken).apps).toEqual([]);
  });
});
