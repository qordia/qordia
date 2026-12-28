import { type CallToolResult, Client, type Tool } from '@modelcontextprotocol/client';
import type { Gateway } from '@qordia/platform';
import { type GatewayEndpoint, QordiaError, unlessAborted } from '@qordia/protocol';

import { version } from '../package.json';
import { DeskTransport } from './transport';

/** How long a tool may take, in ms: longer than the desk waits for its user to approve the use. */
const CALL_MS = 120_000;

/** The longest name of a tool that model providers take. */
const MOST_NAME = 64;

interface Connected {
  client: Client;
  /** The tools that the agent may use: the server's name for each, by the name that a model gets. */
  allowed: Map<string, string>;
}

/** An MCP server that the desk's manifest lists, over the gateway. It connects once it is used. */
export class McpServer {
  readonly #endpoint: string;
  readonly #gateway: Gateway;
  /** Each tool as it was described last, as the client compiles the schemas of each new object. */
  readonly #described = new Map<string, Tool>();
  #connecting: Promise<Connected> | undefined;

  constructor(endpoint: string, gateway: Gateway) {
    this.#endpoint = endpoint;
    this.#gateway = gateway;
  }

  /**
   * The tools that the agent may use, as the server describes them now, by the names that a model gets.
   */
  async tools(signal?: AbortSignal): Promise<Map<string, Tool>> {
    signal?.throwIfAborted();
    const connecting = this.#connected();
    try {
      const { client, allowed } = await unlessAborted(connecting, signal);
      // `bypass`, as the client may keep a list for as long as the server says.
      const options = { cacheMode: 'bypass' as const, ...(signal && { signal }) };
      const { tools } = await client.listTools(undefined, options);
      const byName = new Map(tools.map((tool) => [tool.name, tool]));
      return new Map(
        [...allowed].flatMap(([name, theirs]) => {
          const tool = byName.get(theirs);
          return tool === undefined ? [] : [[name, this.#unchanged(tool)] as const];
        }),
      );
    } catch (error) {
      signal?.throwIfAborted();
      // The next use connects again, as the server may have forgotten this connection. It stays open
      // for the uses under way, which may have done what they were for.
      this.#forget(connecting);
      throw QordiaError.from(error);
    }
  }

  /** Has the server run `tool`, which is as it described it last. */
  async call(
    tool: Tool,
    input: Record<string, unknown> | undefined,
    signal: AbortSignal | undefined,
  ): Promise<CallToolResult> {
    const { client } = await this.#connected();
    // With `toolDefinition` the client does not look for another definition of its own accord.
    const options = { timeout: CALL_MS, toolDefinition: tool, ...(signal && { signal }) };
    const use = { name: tool.name, ...(input && { arguments: input }) };
    return client.callTool(use, options);
  }

  async close(): Promise<void> {
    const connected = await this.#connecting?.catch(() => undefined);
    this.#connecting = undefined;
    await connected?.client.close();
  }

  /** `tool`, or the same object as before if nothing about it changed. */
  #unchanged(tool: Tool): Tool {
    const before = this.#described.get(tool.name);
    if (before !== undefined && JSON.stringify(before) === JSON.stringify(tool)) {
      return before;
    }
    this.#described.set(tool.name, tool);
    return tool;
  }

  #connected(): Promise<Connected> {
    if (this.#connecting === undefined) {
      const connecting = this.#connect();
      this.#connecting = connecting;
      connecting.catch(() => {
        this.#forget(connecting);
      });
    }
    return this.#connecting;
  }

  #forget(connecting: Promise<Connected>): void {
    if (this.#connecting === connecting) {
      this.#connecting = undefined;
    }
  }

  async #connect(): Promise<Connected> {
    const endpoints = await this.#gateway.endpoints();
    const endpoint = endpoints.find(({ id, kind }) => id === this.#endpoint && kind === 'mcp');
    if (endpoint === undefined) {
      const message = `the agent may call no MCP server ${this.#endpoint}`;
      throw new QordiaError({ code: 'not_found', message, details: { reason: 'noEndpoint' } });
    }
    const client = new Client(
      { name: 'qordia-agent', version },
      // What a server asks for in place of a result would be another use of its tool, to approve again.
      { versionNegotiation: { mode: 'auto' }, inputRequired: { autoFulfill: false } },
    );
    await client.connect(new DeskTransport(new URL(endpoint.url), this.#gateway));
    return { client, allowed: namesOf(endpoint) };
  }
}

/** The tools of `endpoint`, by the name that a model gets for each: one that providers take. */
function namesOf({ id, tools }: GatewayEndpoint): Map<string, string> {
  const names = new Map<string, string>();
  for (const tool of tools) {
    const plain = `${id}__${tool}`.replace(/[^\w-]/g, '_').slice(0, MOST_NAME);
    let name = plain;
    for (let count = 2; names.has(name); count += 1) {
      const end = `_${String(count)}`;
      name = plain.slice(0, MOST_NAME - end.length) + end;
    }
    names.set(name, tool);
  }
  return names;
}
