import type { CallToolResult } from '@modelcontextprotocol/client';
import { ToolLoopAgent } from 'ai';
import { MockLanguageModelV4 } from 'ai/test';
import { describe, expect, it, vi } from 'vitest';

import { aiTools, deskFetch } from './ai-sdk';
import type { ToolSource } from './source';

const text = (it: string): CallToolResult => ({ content: [{ type: 'text', text: it }] });

/** Tools of these names, each of which answers as `callTool` does. */
function sourceOf(names: string[], callTool: ToolSource['callTool']): ToolSource {
  const tools = names.map((name) => ({ name, inputSchema: { type: 'object' as const } }));
  return { listTools: () => Promise.resolve({ tools }), callTool };
}

type Reply = Awaited<ReturnType<MockLanguageModelV4['doGenerate']>>;

const usage = {
  inputTokens: { total: 1, noCache: 1, cacheRead: 0, cacheWrite: 0 },
  outputTokens: { total: 1, text: 1, reasoning: 0 },
};

/** A model that uses each of `uses` at once, and then says that it is done. */
function modelThat(...uses: string[]): MockLanguageModelV4 {
  const calls = uses.map((toolName) => ({
    type: 'tool-call' as const,
    toolCallId: toolName,
    toolName,
    input: '{"id":7}',
  }));
  const reply = (content: Reply['content'], unified: 'stop' | 'tool-calls'): Reply => ({
    content,
    finishReason: { unified, raw: undefined },
    usage,
    warnings: [],
  });
  return new MockLanguageModelV4({
    doGenerate: [reply(calls, 'tool-calls'), reply([{ type: 'text', text: 'done' }], 'stop')],
  });
}

describe('aiTools', () => {
  it('runs what the model uses at once one after another, whichever source it is of', async () => {
    const order: string[] = [];
    const callTool: ToolSource['callTool'] = async ({ name, arguments: input }) => {
      order.push(`${name} ${JSON.stringify(input)}`);
      await new Promise((resolve) => setTimeout(resolve, 5));
      order.push(`${name} done`);
      if (name === 'one') throw new Error('one fails');
      return text(name);
    };
    const tools = await aiTools(sourceOf(['one', 'two'], callTool), sourceOf(['three'], callTool));

    const agent = new ToolLoopAgent({ model: modelThat('three', 'one', 'two'), tools });
    const { text: said } = await agent.generate({ prompt: 'go' });

    expect(said).toBe('done');
    const each = ['three', 'one', 'two'].flatMap((name) => [`${name} {"id":7}`, `${name} done`]);
    expect(order).toEqual(each);
  });
});

describe('the result of a tool', () => {
  it('gives the model what a result says, without its copy for programs', async () => {
    const results: Record<string, CallToolResult> = {
      found: { ...text('{"apps":[]}'), structuredContent: { apps: [] } },
      refused: { ...text('denied'), isError: true },
      counted: { content: [], structuredContent: { notes: 3 } },
      drawn: {
        content: [
          { type: 'image', data: 'AAAA', mimeType: 'image/png' },
          { type: 'resource_link', uri: 'https://a.example/', name: 'a' },
        ],
      },
    };
    const names = Object.keys(results);
    const callTool = vi.fn<ToolSource['callTool']>(({ name }) => {
      return Promise.resolve(results[name] ?? text(''));
    });
    const model = modelThat(...names);
    const tools = await aiTools(sourceOf(names, callTool));
    await new ToolLoopAgent({ model, tools }).generate({ prompt: 'go' });

    const told = model.doGenerateCalls[1]?.prompt.at(-1);
    expect(told?.content).toMatchObject([
      { output: { type: 'content', value: [{ type: 'text', text: '{"apps":[]}' }] } },
      { output: { type: 'error-text', value: 'denied' } },
      { output: { type: 'text', value: '{"notes":3}' } },
      {
        output: {
          type: 'content',
          value: [
            { type: 'file', mediaType: 'image/png', data: { type: 'data', data: 'AAAA' } },
            { type: 'text', text: expect.stringContaining('https://a.example/') as string },
          ],
        },
      },
    ]);
  });
});

describe('deskFetch', () => {
  const answering = (response: Response) =>
    deskFetch({ fetch: () => Promise.resolve(response) })('https://api.example/v1/');

  it('rejects with what the desk refused', async () => {
    const [type, message, reason] = ['limit_exceeded', 'at most 120 a minute', 'tooManyRequests'];
    const refused = Response.json(
      { error: { type, message, reason } },
      { status: 429, headers: { 'qordia-refused': reason } },
    );
    await expect(answering(refused)).rejects.toMatchObject({
      name: 'QordiaError',
      code: type,
      message,
      details: { reason },
    });
  });

  it("leaves a provider's own refusal to its SDK", async () => {
    const busy = Response.json({ error: { message: 'slow down' } }, { status: 429 });
    await expect(answering(busy)).resolves.toBe(busy);
  });
});

describe('aiTools, asked too much', () => {
  it('takes no two tools of one name', async () => {
    const source = sourceOf(['open_app'], () => Promise.resolve(text('')));
    await expect(aiTools(source, source)).rejects.toThrow('two tools are named open_app');
  });

  it('starts no use once the agent was stopped', async () => {
    const stop = new AbortController();
    const callTool = vi.fn<ToolSource['callTool']>((_, { signal } = {}) => {
      expect(signal).toBeDefined();
      stop.abort(new Error('enough'));
      return Promise.reject(new Error('enough'));
    });
    const tools = await aiTools(sourceOf(['one', 'two'], callTool));
    const agent = new ToolLoopAgent({ model: modelThat('one', 'two'), tools });
    await expect(agent.generate({ prompt: 'go', abortSignal: stop.signal })).rejects.toThrow();
    expect(callTool).toHaveBeenCalledOnce();
  });
});
