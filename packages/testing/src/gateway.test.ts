import type { PlatformManifest } from '@qordia/protocol';
import { describe, expect, it, vi } from 'vitest';

import { type Approval, type DeskOptions, type TestApp, createDesk } from './index';
import { manifest } from './manifest.fixture';
import { NOTES } from './notes.fixture';

const CLAUDE = 'https://api.anthropic.com/v1/messages';

/** The test desk with an agent, `assistant`, that may ask a model and use tools of an MCP server. */
const withEndpoints: PlatformManifest = {
  ...manifest,
  agents: {
    endpoints: [
      {
        id: 'claude',
        kind: 'model',
        url: 'https://api.anthropic.com/v1/',
        auth: { type: 'key', header: 'x-api-key' },
      },
      {
        id: 'notes',
        kind: 'mcp',
        url: NOTES,
        auth: { type: 'none' },
        tools: { search: { risk: 'read' }, delete: { risk: 'irreversible' } },
      },
    ],
  },
  apps: [
    ...manifest.apps,
    {
      appId: 'assistant',
      title: 'Assistant',
      type: 'web',
      details: { url: 'assistant/index.html' },
      agent: { endpoints: ['claude', 'notes'], tools: ['notes__search', 'notes__delete'] },
    },
  ],
};

async function assistant(options?: DeskOptions): Promise<TestApp> {
  const desk = await createDesk(withEndpoints, options);
  return desk.connect('assistant');
}

/** A reply that comes in `parts`. */
function streams(...parts: string[]): Response {
  const encoder = new TextEncoder();
  const left = parts.map((part) => encoder.encode(part));
  const body = new ReadableStream({
    pull: (controller) => {
      const part = left.shift();
      if (part === undefined) {
        controller.close();
      } else {
        controller.enqueue(part);
      }
    },
  });
  return new Response(body, { headers: { 'content-type': 'text/event-stream' } });
}

/** A use of the tool `name`, as an MCP client sends it. */
const callOf = (name: string): RequestInit => ({
  method: 'POST',
  headers: { 'content-type': 'application/json' },
  body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name } }),
});

describe('gateway.endpoints', () => {
  it('lists the models and MCP servers that the agent may call', async () => {
    const { gateway } = await assistant({ approve: () => 'deny' });

    expect(await gateway.endpoints()).toEqual([
      { id: 'claude', kind: 'model', url: 'https://api.anthropic.com/v1/', tools: [] },
      { id: 'notes', kind: 'mcp', url: NOTES, tools: ['delete', 'search'] },
    ]);
  });
});

describe('gateway.fetch', () => {
  it('asks a model, signed in by the desk alone', async () => {
    const asked: Request[] = [];
    const { gateway } = await assistant({
      endpoints: (request) => {
        asked.push(request);
        return streams('data: one\n\n', 'data: two\n\n');
      },
    });

    const body = JSON.stringify({ model: 'claude-opus-5-6', padding: 'p'.repeat(600_000) });
    const headers = { 'x-api-key': 'placeholder', 'anthropic-version': '2023-06-01' };
    const response = await gateway.fetch(CLAUDE, { method: 'POST', body, headers });

    expect(response.headers.get('content-type')).toBe('text/event-stream');
    expect(await response.text()).toBe('data: one\n\ndata: two\n\n');
    const [request] = asked;
    expect(request?.url).toBe(CLAUDE);
    expect(request?.headers.get('x-api-key')).toBe('test');
    expect(request?.headers.get('anthropic-version')).toBe('2023-06-01');
    expect(await request?.text()).toBe(body);
  });

  it('uses the tools of an MCP server as the user approves', async () => {
    const approvals: Approval[] = [];
    const endpoints = vi.fn(() => Response.json({ jsonrpc: '2.0', id: 1, result: {} }));
    const approve = (approval: Approval) => {
      approvals.push(approval);
      return 'deny' as const;
    };
    const { gateway } = await assistant({ endpoints, approve });

    const found = await gateway.fetch(NOTES, callOf('search'));
    const denied = await gateway.fetch(NOTES, callOf('delete'));
    const unknown = await gateway.fetch(NOTES, callOf('drop'));

    expect([found.status, denied.status, unknown.status]).toEqual([200, 403, 403]);
    expect(denied.headers.get('qordia-refused')).toBe('denied');
    expect(approvals.map(({ wants }) => wants)).toEqual([expect.stringContaining('“delete”')]);
    expect(endpoints).toHaveBeenCalledTimes(1);
  });
});

describe('gateway.fetch without a server', () => {
  it('refuses what the agent may not reach, and fails for the rest', async () => {
    const { gateway } = await assistant();

    const elsewhere = await gateway.fetch('https://evil.example/');
    expect(elsewhere.headers.get('qordia-refused')).toBe('noEndpoint');
    await expect(gateway.fetch(CLAUDE)).rejects.toThrow('endpoints');
  });

  it('ends the request at the server once its caller gives up', async () => {
    let served: AbortSignal | undefined;
    const { gateway } = await assistant({
      endpoints: ({ signal }) => {
        served = signal;
        return new Promise(() => undefined);
      },
    });
    const stop = new AbortController();
    const reply = gateway.fetch(CLAUDE, { signal: stop.signal });
    await vi.waitFor(() => {
      expect(served).toBeDefined();
    });
    stop.abort(new Error('enough'));

    await expect(reply).rejects.toThrow('enough');
    await vi.waitFor(() => {
      expect(served?.aborted).toBe(true);
    });
  });
});
