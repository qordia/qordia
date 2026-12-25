// The page of the agent `analyst` of `pnpm test:agents`, which asks models with their providers' SDKs
// and an MCP server with its client, each through `gateway.fetch`. The test calls what it puts on
// `window`.
import Anthropic from '@anthropic-ai/sdk';
import { Client, StreamableHTTPClientTransport } from '@modelcontextprotocol/client';
import { gateway } from '@qordia/platform';
import OpenAI from 'openai';

const ASKED = { role: 'user' as const, content: 'What moved AAPL?' };
const { fetch } = gateway;
const options = { apiKey: 'none', dangerouslyAllowBrowser: true, fetch };

/** What the reply that streams now has said so far. */
let said = '';

async function askClaude(server: string) {
  said = '';
  const claude = new Anthropic({ ...options, baseURL: server });
  const stream = claude.messages.stream({
    model: 'claude-opus-5-6',
    max_tokens: 64,
    messages: [ASKED],
  });
  stream.on('text', (text) => {
    said += text;
  });
  const { usage, stop_reason } = await stream.finalMessage();
  return { said, output: usage.output_tokens, stopped: stop_reason };
}

async function askLocal(server: string) {
  said = '';
  const local = new OpenAI({ ...options, baseURL: `${server}/openai/v1/` });
  const stream = await local.chat.completions.create({
    model: 'llama3.2',
    messages: [ASKED],
    stream: true,
    stream_options: { include_usage: true },
  });
  let output: number | undefined;
  for await (const { choices, usage } of stream) {
    said += choices[0]?.delta.content ?? '';
    output = usage?.completion_tokens ?? output;
  }
  return { said, output };
}

/** The names of the MCP server's tools, or the answer of the tool `name`. */
async function useNotes(server: string, name?: string) {
  const client = new Client({ name: 'analyst', version: '1.0.0' });
  await client.connect(new StreamableHTTPClientTransport(new URL(`${server}/mcp`), { fetch }));
  try {
    if (name === undefined) {
      return (await client.listTools()).tools.map((tool) => tool.name);
    }
    const input = { name, arguments: { text: 'AAPL' } };
    const { content } = await client.callTool(input, { timeout: 90_000 });
    return content[0]?.type === 'text' ? content[0].text : undefined;
  } finally {
    await client.close();
  }
}

/** The status and the reason of the desk's refusal of a request, or the name of what it failed with. */
async function refusalOf(url: string, init?: RequestInit) {
  try {
    const response = await fetch(url, init);
    return [response.status, response.headers.get('qordia-refused')];
  } catch (error) {
    return [(error as Error).name];
  }
}

Object.assign(globalThis, { askClaude, askLocal, useNotes, refusalOf, heard: () => said });
