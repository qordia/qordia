import { Client, type ClientOptions, InMemoryTransport } from '@modelcontextprotocol/client';
import { serveDesk } from '@qordia/mcp-server';
import type { AgentDesk } from '@qordia/node';

import type { TestApp } from './options';

/** The place of `agent` on its test desk as `@qordia/node` gives one, whose connection never drops. */
export function placeOf({ agent, gateway, fdc3 }: TestApp): AgentDesk {
  return {
    agent,
    gateway,
    fdc3: () => Promise.resolve(fdc3),
    onConnectionChange: () => ({ unsubscribe: () => undefined }),
    close: () => Promise.resolve(),
  };
}

/** An MCP client, as `options` has it, of the server that is the desk's agent once it could `connect`. */
export async function clientOf(
  connect: () => Promise<AgentDesk>,
  options: ClientOptions = { versionNegotiation: { mode: 'auto' } },
): Promise<Client> {
  const [ours, wire] = InMemoryTransport.createLinkedPair();
  serveDesk({ connect, wire });
  const client = new Client({ name: 'test', version: '1.0.0' }, options);
  await client.connect(ours);
  return client;
}
