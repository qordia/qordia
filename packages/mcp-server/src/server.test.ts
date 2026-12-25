import type { Context } from '@finos/fdc3-standard';
import { Client, type ClientOptions } from '@modelcontextprotocol/client';
import { InMemoryTransport } from '@modelcontextprotocol/server';
import type { AgentDesk } from '@qordia/node';
import { type PlatformManifest, QordiaError } from '@qordia/protocol';
import { type DeskOptions, type TestApp, createDesk } from '@qordia/testing';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { serveDesk } from './server';

const RED = 'fdc3.channel.1';
const RED_URI = `desk://channels/${RED}`;
const INSTRUMENT: Context = { type: 'fdc3.instrument', id: { ticker: 'AAPL' } };
const TRACE = '0af7651916cd43dd8448eb211c80319c';

const app = (appId: string, more: object = {}) => ({
  appId,
  title: appId,
  type: 'web' as const,
  details: { url: `https://${appId}.example/` },
  ...more,
});

const MANIFEST: PlatformManifest = {
  platform: { id: 'acme', name: 'Acme' },
  apps: [
    app('blotter'),
    app('chart'),
    app('claude', {
      permissions: ['apps.launch', 'windows.manage'],
      interop: {
        userChannels: { listensFor: ['fdc3.instrument'] },
        appChannels: [{ id: 'Trade ideas', listensFor: ['fdc3.instrument'] }],
      },
      agent: { tools: ['find_apps', 'get_context', 'list_windows', 'share_context', 'open_app'] },
    }),
  ],
};

/** What a client says of the protocol that it speaks. */
type Era = Pick<ClientOptions, 'versionNegotiation' | 'supportedProtocolVersions'>;

const OLD: Era = {
  versionNegotiation: { mode: 'legacy' },
  supportedProtocolVersions: ['2025-06-18'],
};
const NEW: Era = { versionNegotiation: { mode: 'auto' } };
const ERAS: [string, Era][] = [
  ['2025-06-18', OLD],
  ['2026-07-28', NEW],
];

const clients: Client[] = [];

beforeEach(() => {
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
});

afterEach(async () => {
  await Promise.all(clients.splice(0).map((client) => client.close()));
  vi.restoreAllMocks();
});

/** The agent's place on a test desk, as `@qordia/node` gives it, and what ends it. */
function placeOf(agent: TestApp): { desk: AgentDesk; end: () => void } {
  const handlers = new Set<Parameters<AgentDesk['onConnectionChange']>[0]>();
  const end = () => {
    for (const handler of handlers) handler('closed');
  };
  const onConnectionChange: AgentDesk['onConnectionChange'] = (handler) => {
    handlers.add(handler);
    return { unsubscribe: () => handlers.delete(handler) };
  };
  const { agent: tools, fdc3, gateway } = agent;
  const close = () => Promise.resolve();
  return {
    desk: { agent: tools, gateway, fdc3: () => Promise.resolve(fdc3), onConnectionChange, close },
    end,
  };
}

/** A client in `era` of the server of the desk that `connect` joins. */
async function clientOf(era: Era, connect: () => Promise<AgentDesk>): Promise<Client> {
  const [ours, wire] = InMemoryTransport.createLinkedPair();
  serveDesk({ connect, wire });
  const client = new Client({ name: 'test', version: '1.0.0' }, era);
  await client.connect(ours);
  clients.push(client);
  return client;
}

/** A desk with a blotter, and a client in `era` of the server that is its agent `claude`. */
async function desk(era: Era, options: DeskOptions = {}) {
  const opened = await createDesk(MANIFEST, options);
  const blotter = await opened.connect('blotter');
  const { desk: place, end } = placeOf(await opened.connect('claude'));
  const client = await clientOf(era, () => Promise.resolve(place));
  return { blotter, client, end };
}

describe.each(ERAS)('the server, to a client on %s', (_, era) => {
  it('has the tools of the agent, with what each takes, answers and risks', async () => {
    const { client } = await desk(era, { approve: () => 'deny' });
    const { tools } = await client.listTools();
    expect(tools.map(({ name }) => name).sort()).toEqual([
      'find_apps',
      'get_context',
      'list_windows',
      'open_app',
      'share_context',
    ]);
    const byName = new Map(tools.map((tool) => [tool.name, tool]));
    expect(byName.get('get_context')).toMatchObject({
      annotations: { readOnlyHint: true, destructiveHint: false },
      outputSchema: { type: 'object' },
    });
    expect(byName.get('share_context')).toMatchObject({
      annotations: { readOnlyHint: false, destructiveHint: false },
    });
    expect(byName.get('share_context')?.outputSchema).toBeUndefined();
  });

  it('reads a channel, with the metadata of its context, as a tool and as a resource', async () => {
    const { blotter, client } = await desk(era);
    await blotter.fdc3.joinUserChannel(RED);
    await blotter.fdc3.broadcast(INSTRUMENT);

    const input = { name: 'get_context', arguments: { channelId: RED } };
    const read = await client.callTool({
      ...input,
      _meta: { traceparent: `00-${TRACE}-b7ad6b7169203331-01` },
    });
    const seen = { context: INSTRUMENT, metadata: { source: { appId: 'blotter' } } };
    expect(read.structuredContent).toMatchObject(seen);
    expect(read._meta).toMatchObject({ 'app.qordia/traceId': TRACE });
    const untraced = await client.callTool(input);
    expect(untraced._meta?.['app.qordia/traceId']).toMatch(/^[\da-f]{32}$/);

    const { resources } = await client.listResources();
    expect(resources.map(({ uri }) => uri)).toContain(RED_URI);
    const { contents } = await client.readResource({ uri: RED_URI });
    const [content] = contents as { text: string }[];
    expect(JSON.parse(content?.text ?? '')).toMatchObject(seen);
    const ideas = 'desk://channels/Trade%20ideas';
    expect(resources.map(({ uri }) => uri)).toContain(ideas);
    const empty = (await client.readResource({ uri: ideas })).contents as { text: string }[];
    expect(JSON.parse(empty[0]?.text ?? '')).toMatchObject({ context: null });
    for (const uri of ['desk://apps', 'desk://channels/%']) {
      await expect(client.readResource({ uri })).rejects.toThrow('no resource');
    }
  });
});

describe.each(ERAS)('the desk, through a client on %s', (_, era) => {
  it('changes once its user agrees, and tells the model of a refusal', async () => {
    const answers = ['allowOnce', 'deny'] as const;
    let asked = 0;
    const approve = vi.fn(() => answers[asked++] ?? 'deny');
    const { client } = await desk(era, { approve });
    const open = { name: 'open_app', arguments: { appId: 'chart' } };

    const opened = await client.callTool(open);
    expect(opened.structuredContent).toMatchObject({ appIdentifier: { appId: 'chart' } });

    const refused = await client.callTool(open);
    expect(refused.isError).toBe(true);
    const [said] = refused.content as { text: string }[];
    expect(said?.text).toMatch(/^permission_denied \(denied\): .*\nDo not try this again unless/);
    expect(approve).toHaveBeenCalledTimes(2);
  });

  it('tells of a channel that the client follows, once the server is in', async () => {
    const { blotter, client } = await desk(era, { approve: () => 'deny' });
    const updated = vi.fn();
    client.setNotificationHandler('notifications/resources/updated', ({ params }) => {
      updated(params.uri);
    });
    if (era === NEW) {
      await client.listen({ resourceSubscriptions: [RED_URI] });
    } else {
      await client.subscribeResource({ uri: RED_URI });
    }
    await blotter.fdc3.joinUserChannel(RED);
    await blotter.fdc3.broadcast(INSTRUMENT);
    expect(updated).not.toHaveBeenCalled();

    // The desk's refusal of a change tells that the server is in.
    const refused = await client.callTool({ name: 'open_app', arguments: { appId: 'chart' } });
    expect(refused.isError).toBe(true);
    await vi.waitFor(() => {
      expect(updated).toHaveBeenCalledWith(RED_URI);
    });
  });
});

describe('without a desk', () => {
  it('has no tools and says why, until one runs', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const opened = await createDesk(MANIFEST);
    const { desk: place, end } = placeOf(await opened.connect('claude'));
    let runs = false;
    const none = new QordiaError({ code: 'unavailable', message: 'no running desk has claude' });
    const connect = vi.fn(() => (runs ? Promise.resolve(place) : Promise.reject(none)));
    const client = await clientOf(OLD, connect);
    const changed = vi.fn();
    client.setNotificationHandler('notifications/tools/list_changed', changed);

    expect(client.getInstructions()).toContain('no running desk has claude');
    expect((await client.listTools()).tools).toEqual([]);
    const call = await client.callTool({ name: 'find_apps', arguments: {} });
    expect(call.isError).toBe(true);

    runs = true;
    await vi.advanceTimersByTimeAsync(5_000);
    await vi.waitFor(() => {
      expect(changed).toHaveBeenCalledOnce();
    });
    expect((await client.listTools()).tools).not.toEqual([]);

    runs = false;
    end();
    await vi.advanceTimersByTimeAsync(0);
    expect(changed).toHaveBeenCalledTimes(2);
    expect((await client.listTools()).tools).toEqual([]);

    // A request finds the desk before the server looks for it again.
    runs = true;
    expect((await client.listResources()).resources).not.toEqual([]);
    await vi.waitFor(() => {
      expect(changed).toHaveBeenCalledTimes(3);
    });
    vi.useRealTimers();
  });
});
