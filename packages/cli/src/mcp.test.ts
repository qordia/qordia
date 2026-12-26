import { existsSync, symlinkSync } from 'node:fs';
import { join } from 'node:path';

import { Client } from '@modelcontextprotocol/client';
import { InMemoryTransport } from '@modelcontextprotocol/server';
import { describe, expect, it } from 'vitest';

import { newFolders, plainDesk, readJson, writeFiles } from './desk.fixture';
import { loadDocs } from './docs';
import { deskServer, inDesk } from './mcp';
import { validation } from './validate';

const folder = newFolders('mcp');
const docs = loadDocs();

/** A client of the server of the desk in `root`, connected over memory. */
async function connected(root: string): Promise<Client> {
  const [ours, theirs] = InMemoryTransport.createLinkedPair();
  await deskServer(root, () => docs).connect(theirs);
  const client = new Client({ name: 'test', version: '1.0.0' });
  await client.connect(ours);
  return client;
}

/** Calls `tool` with `args`, and gives its text, its data, and whether it failed. */
async function call(client: Client, tool: string, args: Record<string, unknown>) {
  const result = await client.callTool({ name: tool, arguments: args });
  const [first] = result.content as { type: string; text?: string }[];
  return {
    text: first?.text ?? '',
    data: result.structuredContent,
    error: result.isError === true,
  };
}

/** A desk whose second app's page is on plain HTTP, which the runtime refuses. */
function brokenDesk(): string {
  const root = folder();
  const apps = ['https://a.example/', 'http://b.example/'].map(
    (url, at) =>
      `{ "appId": "${String(at)}", "title": "A", "type": "web", "details": { "url": "${url}" } }`,
  );
  writeFiles(root, {
    'qordia.json': `{\n  "platform": { "id": "my-desk", "name": "My Desk" },\n  "apps": [${apps.join(',\n')}]\n}\n`,
  });
  return root;
}

describe("qordia mcp's tools", () => {
  it('are five, which only read but for add', async () => {
    const { tools } = await (await connected(folder())).listTools();
    expect(tools.map(({ name }) => name).sort()).toEqual(
      ['add', 'read_doc', 'schema', 'search_docs', 'validate'].sort(),
    );
    for (const { name, annotations } of tools) {
      expect(annotations?.readOnlyHint, name).toBe(name !== 'add');
      expect(annotations?.openWorldHint, name).toBe(false);
    }
  });

  it('check a desk as qordia validate does, with the same text', async () => {
    const root = brokenDesk();
    const { text, data } = await call(await connected(root), 'validate', {});
    const expected = await validation({ manifest: join(root, 'qordia.json') });
    expect(expected.ok).toBe(false);
    expect(text).toBe(expected.text);
    expect(data).toEqual({ ok: false, problems: expected.problems, settings: [] });
  });

  it('check a file of policy, and refuse a path outside the desk', async () => {
    const root = folder();
    writeFiles(root, { 'policy.json': '{ "BridgeEnabled": false }' });
    const client = await connected(root);
    const { data } = await call(client, 'validate', { policy: 'policy.json' });
    const { ok, settings } = data as { ok: boolean; settings: string[] };
    expect(ok).toBe(true);
    expect(settings[0]).toMatch(/^BridgeEnabled: /);
    const outside = await call(client, 'validate', { manifest: '../qordia.json' });
    expect(outside.error).toBe(true);
    expect(outside.text).toMatch(/outside the desk's folder/);
  });

  it('give a schema by its name', async () => {
    const name = 'platform-manifest.v1';
    const { text } = await call(await connected(folder()), 'schema', { name });
    expect(JSON.parse(text)).toMatchObject({ $id: `https://qordia.app/schemas/${name}.json` });
  });

  it('search the docs, and read a page by the address a problem gives', async () => {
    const client = await connected(folder());
    const { data } = await call(client, 'search_docs', { query: 'intents listensFor' });
    const { results } = data as { results: { url: string }[] };
    expect(results.length).toBeGreaterThan(0);
    expect(results.length).toBeLessThanOrEqual(8);
    expect(results.some(({ url }) => url.startsWith('https://qordia.app/docs/manifest'))).toBe(
      true,
    );
    const url = 'https://qordia.app/docs/manifest#apps';
    expect((await call(client, 'read_doc', { url })).text).toMatch(/^# The desk manifest/);
  });
});

describe("qordia mcp's add", () => {
  it('adds each part as qordia add does, and installs nothing', async () => {
    const root = folder();
    plainDesk(root);
    const client = await connected(root);
    const app = await call(client, 'add', { kind: 'app', name: 'blotter', template: 'vanilla' });
    expect(app.data).toMatchObject({ folder: join(root, 'apps', 'blotter') });
    expect(app.text).toMatch(/Run npm install/);
    await call(client, 'add', { kind: 'module', name: 'channel-log' });
    await call(client, 'add', { kind: 'extension', name: 'pricer' });
    expect(existsSync(join(root, 'extensions', 'pricer', 'qordia-module.json'))).toBe(true);
    const agent = { kind: 'agent', name: 'helper', template: 'node', provider: 'anthropic' };
    expect((await call(client, 'add', agent)).text).toMatch(/key set anthropic/);
    expect(existsSync(join(root, 'node_modules'))).toBe(false);
    expect(readJson(join(root, 'qordia.json'))).toMatchObject({
      apps: [{ appId: 'blotter' }, { appId: 'helper', type: 'other' }],
    });
  });

  it('refuses a part the desk has, and a template or provider that is not for it', async () => {
    const root = folder();
    plainDesk(root);
    const client = await connected(root);
    await call(client, 'add', { kind: 'app', name: 'blotter' });
    const again = await call(client, 'add', { kind: 'app', name: 'blotter' });
    expect(again.error).toBe(true);
    expect(again.text).toMatch(/there already/);
    for (const [part, problem] of [
      [{ kind: 'module', name: 'log', template: 'react' }, /takes no template/],
      [{ kind: 'agent', name: 'helper', template: 'react' }, /template is one of web, node/],
      [{ kind: 'app', name: 'news', provider: 'openai' }, /no app has a provider/],
    ] as const) {
      const refused = await call(client, 'add', part);
      expect(refused.error).toBe(true);
      expect(refused.text).toMatch(problem);
    }
  });
});

it('qordia mcp works only in its folder, where no link leads out of it', () => {
  const root = folder();
  expect(inDesk(root, 'apps/a/x.json')).toBe(join(root, 'apps', 'a', 'x.json'));
  const elsewhere = folder();
  writeFiles(elsewhere, { 'x.json': '{}' });
  symlinkSync(elsewhere, join(root, 'link'), 'junction');
  for (const outside of ['..', '../x.json', join(root, '..', 'y'), 'link/x.json']) {
    expect(() => inDesk(root, outside), outside).toThrow(/outside the desk's folder/);
  }
});
