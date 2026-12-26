import {
  McpServer,
  WebStandardStreamableHTTPServerTransport,
  createMcpHandler,
} from '@modelcontextprotocol/server';
import type { PlatformManifest } from '@qordia/protocol';

import { manifest } from './manifest.fixture';

/** Where the MCP server of {@link withNotes} is. */
export const NOTES = 'https://notes.acme.example/mcp';

/** The name of a tool that is longer than model providers take. */
export const LONG_NAME = 'search_'.repeat(10);

/**
 * The test desk with two agents that may use tools of the MCP server `notes`: `assistant`, and
 * `reader`, whose tools have names that model providers refuse, or that are the same to them.
 */
export const withNotes: PlatformManifest = {
  ...manifest,
  agents: {
    endpoints: [
      {
        id: 'notes',
        kind: 'mcp',
        url: NOTES,
        auth: { type: 'none' },
        tools: {
          'notes.search': { risk: 'read' },
          delete: { risk: 'irreversible' },
          drop: { risk: 'change' },
          notes_search: { risk: 'read' },
          [LONG_NAME]: { risk: 'read' },
        },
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
      permissions: ['apps.launch'],
      agent: {
        endpoints: ['notes'],
        tools: ['find_apps', 'open_app', 'notes__notes.search', 'notes__delete'],
      },
    },
    {
      appId: 'reader',
      title: 'Reader',
      type: 'web',
      details: { url: 'reader/index.html' },
      agent: {
        endpoints: ['notes'],
        tools: ['notes__notes.search', 'notes__notes_search', `notes__${LONG_NAME}`],
      },
    },
  ],
};

/** An MCP server whose tools a test can change as it runs. */
export class Notes {
  /** The description of each tool. */
  readonly tools: Record<string, string> = {
    'notes.search': 'Searches the notes.',
    delete: 'Deletes a note.',
    drop: 'Deletes every note.',
  };
  /** The methods that it was asked, in order. */
  readonly asked: string[] = [];

  /** Answers on the protocol's revision of 2026. */
  readonly modern = async (request: Request): Promise<Response> => {
    await this.#note(request);
    return createMcpHandler(() => this.#server()).fetch(request);
  };

  /** Answers on the revisions before that, which keep a session, until `sessions` is cleared. */
  readonly legacy = async (request: Request): Promise<Response> => {
    await this.#note(request);
    const kept = this.sessions.get(request.headers.get('mcp-session-id') ?? '');
    if (kept !== undefined) {
      return kept.handleRequest(request);
    }
    if (request.headers.has('mcp-session-id')) {
      return new Response(null, { status: 404 });
    }
    const transport = new WebStandardStreamableHTTPServerTransport({
      sessionIdGenerator: () => crypto.randomUUID(),
      onsessioninitialized: (id) => void this.sessions.set(id, transport),
    });
    await this.#server().connect(transport);
    return transport.handleRequest(request);
  };
  readonly sessions = new Map<string, WebStandardStreamableHTTPServerTransport>();

  async #note(request: Request): Promise<void> {
    const body = await request.clone().text();
    this.asked.push(body === '' ? request.method : (JSON.parse(body) as { method: string }).method);
  }

  #server(): McpServer {
    const mcp = new McpServer({ name: 'notes', version: '1.0.0' }, { capabilities: { tools: {} } });
    mcp.server.setRequestHandler('tools/list', () => ({
      tools: Object.entries(this.tools).map(([name, description]) => {
        const inputSchema = { type: 'object' as const, properties: { text: {} } };
        return { name, description, inputSchema };
      }),
    }));
    mcp.server.setRequestHandler('tools/call', ({ params: { name } }) => ({
      content: [{ type: 'text', text: `${name} did it` }],
    }));
    return mcp;
  }
}
