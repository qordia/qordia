import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { addAgent, removeAgent, writeChange } from './add-agent';
import { newFolders, plainDesk, readJson, writeFiles } from './desk.fixture';
import type { ClientName, Computer } from './mcp-clients';
import { ownVersion } from './own';

const folder = newFolders('agent');
const SERVER = `@qordia/mcp-server@${ownVersion()}`;
const NAMED = ['--app', 'claude', '--desk', 'my-desk'];

/** A computer on `platform`, whose user has a home of their own. */
function computer(platform: NodeJS.Platform = 'win32'): Computer {
  const home = folder();
  const env = { APPDATA: join(home, 'Roaming'), LOCALAPPDATA: join(home, 'Local') };
  return { platform, home, env: platform === 'win32' ? env : {} };
}

const claudeFile = ({ home }: Computer) =>
  join(home, 'Roaming', 'Claude', 'claude_desktop_config.json');

/** A desk whose apps share contexts, and mark one of their intents for agents. */
function tradingDesk(): string {
  const root = folder();
  const app = (appId: string, interop: object) => ({
    appId,
    title: appId,
    type: 'other',
    details: {},
    interop,
  });
  const agent = { description: 'Gives the latest price.', risk: 'read' };
  const contexts = ['fdc3.instrument'];
  const apps = [
    app('blotter', {
      userChannels: { broadcasts: ['fdc3.instrument'], listensFor: ['fdc3.contact'] },
      appChannels: [{ id: 'acme.orders', broadcasts: ['fdc3.order'] }],
    }),
    app('Acme.Prices', {
      userChannels: { listensFor: ['fdc3.instrument'] },
      intents: { listensFor: { GetPrice: { contexts, agent }, ViewPrice: { contexts } } },
    }),
  ];
  const assistant = {
    ...app('assistant', {}),
    type: 'web',
    details: { url: 'https://acme.example/' },
    agent: { tools: ['find_apps'] },
  };
  const platform = { id: 'my-desk', name: 'My Desk' };
  const desk = { platform, apps: [...apps, assistant] };
  writeFiles(root, { 'qordia.json': JSON.stringify(desk, null, 2) });
  return join(root, 'qordia.json');
}

/** Adds an agent as the command does, and returns what it says. */
async function add(...given: Parameters<typeof addAgent>): Promise<string[]> {
  const change = await addAgent(...given);
  writeChange(change);
  return change.lines;
}

const appsIn = (manifest: string) =>
  (readJson(manifest) as { apps: Record<string, unknown>[] }).apps;

describe('qordia add agent', () => {
  it('gives the agent what the apps share and mark for agents', async () => {
    const manifest = tradingDesk();
    await add('claude', 'other', manifest, false, computer());
    expect(appsIn(manifest).at(-1)).toMatchObject({
      appId: 'claude',
      title: 'Claude',
      type: 'other',
      permissions: ['windows.manage', 'apps.launch'],
      interop: {
        userChannels: { listensFor: ['fdc3.instrument', 'fdc3.contact'] },
        appChannels: [{ id: 'acme.orders', listensFor: ['fdc3.order'] }],
      },
      agent: { tools: expect.arrayContaining(['get_context', 'acme-prices__GetPrice']) as unknown },
    });
  });

  it.each([
    ['win32', 'claude', { command: 'cmd', args: ['/c', 'npx', '-y', SERVER, ...NAMED] }],
    ['darwin', 'claude', { command: 'npx', args: ['-y', SERVER, ...NAMED] }],
    [
      'linux',
      'vscode',
      { type: 'stdio', command: 'npx', args: ['-y', SERVER, ...NAMED], tools: ['*'] },
    ],
    ['linux', 'cursor', { type: 'stdio', command: 'npx', args: ['-y', SERVER, ...NAMED] }],
  ] as const)(
    'prints what a client on %s gets, for %s, and writes nothing',
    async (os, client, entry) => {
      const here = computer(os);
      const lines = await add('claude', client, plainDesk(folder()), false, here);
      expect(JSON.parse(lines.at(-1) ?? '')).toEqual({ mcpServers: { 'qordia-my-desk': entry } });
      expect(existsSync(claudeFile(here))).toBe(false);
    },
  );

  it.each([
    ['blotter', 'claude', 'is no agent'],
    ['assistant', 'claude', 'is no agent'],
    ['Claude!', 'claude', 'is not a name'],
    ['claude', 'other', 'add the server there'],
  ] as [string, ClientName, string][])('refuses %s for %s', async (name, client, problem) => {
    await expect(addAgent(name, client, tradingDesk(), true, computer())).rejects.toThrow(problem);
  });
});

describe('an agent that the desk has', () => {
  /** A desk with the id `deskId`, whose one app is the agent `appId`. */
  function deskOf(deskId: string, appId: string): string {
    const root = folder();
    const apps = [{ appId, type: 'other', agent: { tools: [] } }];
    const platform = { id: deskId, name: 'My Desk' };
    writeFiles(root, { 'qordia.json': JSON.stringify({ platform, apps }) });
    return join(root, 'qordia.json');
  }

  it('gets a client set up, whatever its id, and stays as it is', async () => {
    const manifest = deskOf('my-desk', 'Acme.Assistant');
    const before = readFileSync(manifest, 'utf8');
    const lines = await add('Acme.Assistant', 'other', manifest, false, computer());
    expect(lines.at(-1)).toContain('"Acme.Assistant"');
    expect(readFileSync(manifest, 'utf8')).toBe(before);
  });

  it.each([
    ['my-desk & calc', 'claude'],
    ['my-desk', 'claude & calc'],
  ])('gets no command line that a shell would take apart: %s, %s', async (deskId, appId) => {
    const adding = addAgent(appId, 'other', deskOf(deskId, appId), false, computer());
    await expect(adding).rejects.toThrow('is no id for a command line');
  });
});

it('says what it adds before it writes it', async () => {
  const manifest = plainDesk(folder());
  const here = computer();
  const change = await addAgent('claude', 'claude', manifest, true, here);
  expect(change.lines.join('\n')).toContain(SERVER);
  expect(existsSync(claudeFile(here))).toBe(false);
  expect(appsIn(manifest)).toEqual([]);
  writeChange(change);
  expect(existsSync(claudeFile(here))).toBe(true);
  expect(appsIn(manifest)).toHaveLength(1);
});

describe("a client's settings", () => {
  it('get the server beside the others, once, and lose it again', async () => {
    const manifest = plainDesk(folder());
    const here = computer();
    const before = '{\n  "theme": "dark",\n  "mcpServers": { "mine": { "command": "mine" } }\n}\n';
    writeFiles(here.home, { 'Roaming/Claude/claude_desktop_config.json': before });
    await add('claude', 'claude', manifest, true, here);
    const after = readJson(claudeFile(here)) as { mcpServers: object };
    expect(after).toMatchObject({ theme: 'dark', mcpServers: { mine: { command: 'mine' } } });
    expect(Object.keys(after.mcpServers)).toEqual(['mine', 'qordia-my-desk']);

    const again = await add('claude', 'claude', manifest, true, here);
    expect(again.join('\n')).toMatch(
      /an agent of the desk already[^]*has the server qordia-my-desk/,
    );
    expect(appsIn(manifest)).toHaveLength(1);

    await removeAgent('claude', manifest, here);
    expect(readJson(claudeFile(here))).toEqual(JSON.parse(before));
    expect(appsIn(manifest)).toEqual([]);
    await expect(removeAgent('claude', manifest, here)).rejects.toThrow('no agent claude');
    await expect(removeAgent('blotter', tradingDesk(), here)).rejects.toThrow('no agent blotter');
  });

  it('lose the server that a user changed for a desk from a URL, the last one too', async () => {
    const manifest = plainDesk(folder());
    const here = computer();
    await add('claude', 'claude', manifest, true, here);
    const settings = readFileSync(claudeFile(here), 'utf8');
    const changed = settings
      .replace(/,\s*"--desk",\s*"my-desk"/, '')
      .replace(/\}(\s*\}\s*\}\s*)$/, '},$1');
    writeFiles(here.home, {
      'Roaming/Claude/claude_desktop_config.json': changed,
      '.cursor/mcp.json': '{ "mcpServers": ',
    });
    const lines = await removeAgent('claude', manifest, here);
    expect(readJson(claudeFile(here))).toEqual({ mcpServers: {} });
    expect(appsIn(manifest)).toEqual([]);
    expect(lines.at(-1)).toMatch(/\.cursor.*is not JSON/);
  });

  it("are those of the Microsoft Store's Claude where it has its own", async () => {
    const here = computer();
    const store = 'Local/Packages/Claude_abc/LocalCache/Roaming/Claude/claude_desktop_config.json';
    writeFiles(here.home, { [store]: '' });
    await add('claude', 'claude', plainDesk(folder()), true, here);
    expect(readJson(join(here.home, store))).toHaveProperty(['mcpServers', 'qordia-my-desk']);
    expect(existsSync(claudeFile(here))).toBe(false);
  });

  it.each([
    ['settings that are not JSON', '{ "mcpServers": ', 'is not JSON'],
    ['another server of that name', '{ "mcpServers": { "qordia-my-desk": {} } }', 'another server'],
  ])('stay as they are with %s', async (_, settings, problem) => {
    const manifest = plainDesk(folder());
    const here = computer();
    writeFiles(here.home, { 'Roaming/Claude/claude_desktop_config.json': settings });
    await expect(addAgent('claude', 'claude', manifest, true, here)).rejects.toThrow(problem);
    expect(readFileSync(claudeFile(here), 'utf8')).toBe(settings);
    expect(appsIn(manifest)).toEqual([]);
  });
});
