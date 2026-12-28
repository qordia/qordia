// Stand-ins on this computer for the servers that agents of `pnpm test:agents` ask through the desk:
// a model with Anthropic's API, one with OpenAI's, as Ollama has it, and an MCP server.
import { createServer } from 'node:http';
import { text } from 'node:stream/consumers';
import { setTimeout as sleep } from 'node:timers/promises';

import { McpServer, createMcpHandler, fromJsonSchema } from '@modelcontextprotocol/server';

import { listen } from '../runtime/programs.mjs';

/** The key that the Anthropic one wants. */
export const KEY = 'sk-test-5e1f0c';

/** @typedef {{ method: string, path: string, headers: import('node:http').IncomingHttpHeaders, body: string }} Asked */

/** The two halves of each model's reply, which come apart. */
export const HALVES = ['AAPL rose', ' on earnings.'];

/** Serves the stand-ins at one address, on paths of their own. */
export async function serveModels() {
  /** @type {Asked[]} */
  const asked = [];
  /** Sends the second half of the last reply. */
  let finish = () => {};
  const mcp = createMcpHandler(notes);
  const server = createServer((request, response) => {
    void (async () => {
      const body = await text(request);
      const { method = '', url: path = '', headers } = request;
      const finished = new Promise((/** @type {(value?: undefined) => void} */ resolve) => {
        finish = resolve;
      });
      asked.push({ method, path, headers, body });
      if (path === '/mcp') {
        await answerWith((given) => mcp.fetch(given), { method, path, headers, body }, response);
      } else if (path === '/v1/moved') {
        response.writeHead(307, { location: '/elsewhere' }).end();
      } else if (path === '/v1/messages' && headers['x-api-key'] !== KEY) {
        const error = { type: 'authentication_error', message: 'invalid x-api-key' };
        response.writeHead(401, { 'content-type': 'application/json' });
        response.end(JSON.stringify({ type: 'error', error }));
      } else {
        const [first, second] = path === '/v1/messages' ? anthropic() : openai();
        response.writeHead(200, { 'content-type': 'text/event-stream', 'set-cookie': 'id=1' });
        response.write(first);
        await finished;
        response.write(second);
        // As real ones do, it ends a while after its last event, by when OpenAI's SDK reads no more.
        await sleep(500);
        response.end();
      }
    })();
  });
  const url = `http://127.0.0.1:${String(await listen(server))}`;
  return {
    url,
    asked,
    finish: () => {
      finish();
    },
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}

/**
 * Answers the request `asked` in `response` as `handler`, which takes those of `fetch`, does.
 * @param {(request: Request) => Promise<Response>} handler
 * @param {Asked} asked
 * @param {import('node:http').ServerResponse} response
 */
export async function answerWith(handler, { method, path, headers, body }, response) {
  const given = new Request(`http://127.0.0.1${path}`, {
    method,
    headers: /** @type {Record<string, string>} */ (headers),
    ...(body === '' ? {} : { body }),
  });
  const answer = await handler(given);
  response.writeHead(answer.status, Object.fromEntries(answer.headers));
  response.end(Buffer.from(await answer.arrayBuffer()));
}

/** The MCP server's tools: one reads, one changes something, and one is no agent's. */
function notes() {
  const server = new McpServer({ name: 'notes', version: '1.0.0' });
  const inputSchema = fromJsonSchema({ type: 'object', properties: { text: { type: 'string' } } });
  for (const name of ['search', 'post', 'drop']) {
    server.registerTool(name, { inputSchema }, () => ({
      content: [{ type: 'text', text: `${name} is done` }],
    }));
  }
  return server;
}

/** The events of a reply of Anthropic's Messages API, in two parts. */
function anthropic() {
  const events = (/** @type {{ type: string, [key: string]: unknown }[]} */ ...all) =>
    all.map((it) => `event: ${it.type}\ndata: ${JSON.stringify(it)}\n\n`).join('');
  const delta = (/** @type {string | undefined} */ part) => ({
    type: 'content_block_delta',
    index: 0,
    delta: { type: 'text_delta', text: part },
  });
  const usage = { input_tokens: 11, output_tokens: 1 };
  const message = {
    id: 'msg_1',
    type: 'message',
    role: 'assistant',
    model: 'claude-opus-5-6',
    content: [],
    stop_reason: null,
    stop_sequence: null,
    usage,
  };
  return [
    events(
      { type: 'message_start', message },
      { type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } },
      delta(HALVES[0]),
    ),
    events(
      delta(HALVES[1]),
      { type: 'content_block_stop', index: 0 },
      {
        type: 'message_delta',
        delta: { stop_reason: 'end_turn' },
        usage: { output_tokens: 7 },
      },
      { type: 'message_stop' },
    ),
  ];
}

/** The chunks of a reply of OpenAI's Chat Completions API, in two parts. */
function openai() {
  const chunk = (/** @type {object[]} */ choices, /** @type {object} */ more = {}) => {
    const it = { id: 'c1', object: 'chat.completion.chunk', created: 1, model: 'llama3.2' };
    return `data: ${JSON.stringify({ ...it, choices, ...more })}\n\n`;
  };
  const delta = (/** @type {string | undefined} */ content) =>
    chunk([{ index: 0, delta: { role: 'assistant', content }, finish_reason: null }]);
  const usage = { prompt_tokens: 13, completion_tokens: 5, total_tokens: 18 };
  return [delta(HALVES[0]), `${delta(HALVES[1])}${chunk([], { usage })}data: [DONE]\n\n`];
}
