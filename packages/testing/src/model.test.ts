import Anthropic from '@anthropic-ai/sdk';
import OpenAI from 'openai';
import { describe, expect, it } from 'vitest';

import { type ModelTurn, scriptedModel } from './index';

const TURNS: ModelTurn[] = [
  { text: 'One moment.', calls: [{ name: 'find_apps', input: { intent: 'ViewChart' } }] },
  { calls: [{ name: 'find_apps' }, { name: 'open_app', input: { appId: 'chart' } }] },
  { text: 'Here it is.' },
];

const messages = [{ role: 'user' as const, content: 'Show me a chart' }];

/** The `fetch` of an SDK whose endpoint is `model`. */
const fetchOf =
  (model: ReturnType<typeof scriptedModel>): typeof fetch =>
  (input, init) =>
    model(new Request(input, init));

describe("scriptedModel, to the providers' SDKs", () => {
  it.each([false, true])("replays its turns to Anthropic's SDK, streamed: %s", async (streams) => {
    const model = scriptedModel(TURNS);
    const client = new Anthropic({ apiKey: 'any', fetch: fetchOf(model) });
    const ask = async () => {
      const wanted = { model: 'claude-opus-5-6', max_tokens: 100, messages };
      return streams
        ? client.messages.stream(wanted).finalMessage()
        : client.messages.create(wanted);
    };

    expect(await ask()).toMatchObject({
      stop_reason: 'tool_use',
      content: [
        { type: 'text', text: 'One moment.' },
        { type: 'tool_use', name: 'find_apps', input: { intent: 'ViewChart' } },
      ],
    });
    expect((await ask()).content).toMatchObject([
      { name: 'find_apps', input: {} },
      { name: 'open_app', input: { appId: 'chart' } },
    ]);
    expect(await ask()).toMatchObject({ stop_reason: 'end_turn', content: [{ type: 'text' }] });
    expect(model.requests).toHaveLength(3);
    expect(model.requests[0]).toMatchObject({ model: 'claude-opus-5-6', messages });
  });

  it.each([false, true])("replays its turns to OpenAI's SDK, streamed: %s", async (streams) => {
    const model = scriptedModel(TURNS);
    const client = new OpenAI({ apiKey: 'any', fetch: fetchOf(model) });
    const ask = async () => {
      const wanted = { model: 'gpt', messages };
      const reply = await (streams
        ? client.chat.completions.stream(wanted).finalChatCompletion()
        : client.chat.completions.create(wanted));
      return reply.choices[0];
    };

    const called = (name: string, input: object) => ({
      type: 'function',
      function: { name, arguments: JSON.stringify(input) },
    });
    expect(await ask()).toMatchObject({
      finish_reason: 'tool_calls',
      message: {
        content: 'One moment.',
        tool_calls: [called('find_apps', { intent: 'ViewChart' })],
      },
    });
    expect((await ask())?.message.tool_calls).toMatchObject([
      called('find_apps', {}),
      called('open_app', { appId: 'chart' }),
    ]);
    expect(await ask()).toMatchObject({
      finish_reason: 'stop',
      message: { content: 'Here it is.' },
    });
  });
});

describe("scriptedModel, to OpenAI's Responses API", () => {
  it.each([false, true])('replays its turns, streamed: %s', async (streams) => {
    const client = new OpenAI({ apiKey: 'any', fetch: fetchOf(scriptedModel(TURNS)) });
    const ask = async () => {
      const wanted = { model: 'gpt', input: 'Show me a chart' };
      const { output, output_text } = await (streams
        ? client.responses.stream(wanted).finalResponse()
        : client.responses.create(wanted));
      const calls = output.flatMap((item) =>
        item.type === 'function_call' ? [[item.name, item.arguments]] : [],
      );
      return { calls, text: output_text };
    };
    expect(await ask()).toEqual({
      calls: [['find_apps', '{"intent":"ViewChart"}']],
      text: 'One moment.',
    });
    expect((await ask()).calls).toEqual([
      ['find_apps', '{}'],
      ['open_app', '{"appId":"chart"}'],
    ]);
    expect(await ask()).toEqual({ calls: [], text: 'Here it is.' });
  });
});

describe('scriptedModel', () => {
  it('says what it does not have', async () => {
    const model = scriptedModel([]);
    const post = async (path: string) => {
      const response = await model(
        new Request(`https://api.example/v1/${path}`, { method: 'POST', body: '{}' }),
      );
      return [response.status, await response.text()];
    };
    expect(await post('embeddings')).toEqual([404, expect.stringContaining('/v1/embeddings')]);
    expect(await post('messages')).toEqual([400, expect.stringContaining('no turn 1')]);
  });
});
