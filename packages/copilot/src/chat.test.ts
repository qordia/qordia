import type { GatewayEndpoint } from '@qordia/platform';
import { type Approval, type ModelTurn, scriptedModel } from '@qordia/testing';
import { describe, expect, it } from 'vitest';

import { Chat, MOST_STEPS, happenings } from './chat';
import {
  AAPL,
  LONG_ANSWER,
  MSFT,
  OPEN,
  all,
  allowing,
  chatOf,
  manifest,
  openDesk,
} from './desk.fixture';

const never = new AbortController().signal;

type Api = NonNullable<GatewayEndpoint['model']>['api'];

/** A copilot whose model gives `turns`, at an endpoint with `api`. */
async function copilotWith(turns: ModelTurn[], api: Api = 'anthropic-messages') {
  const model = scriptedModel(turns);
  const asked: Approval[] = [];
  const opened: string[] = [];
  const desk = await openDesk(manifest({ name: 'some-model', api }), {
    endpoints: model,
    approve: allowing(asked),
    onLaunch: async (appId, { fdc3 }) => {
      opened.push(appId);
      await fdc3.addContextListener(AAPL.type, () => undefined);
    },
  });
  return { ...desk, model, asked, opened };
}

/** What `body` sends of the chat, in the API's own words. */
const sent = (body: Record<string, unknown>) => (body['messages'] ?? body['input']) as unknown[];

/** `sent` without what marks where a provider's cache ends, which moves. */
const plain = (body: Record<string, unknown>) =>
  sent(body).map((message) => JSON.stringify(message));

describe('a question', () => {
  it.each<Api>(['anthropic-messages', 'openai-responses', 'openai-chat-completions'])(
    'is answered with the tools of the desk by a model of %s',
    async (api) => {
      const turns = [{ calls: [OPEN] }, { text: 'Chart shows AAPL.' }, { text: 'Two apps.' }];
      const { copilot, model, asked, opened } = await copilotWith(turns, api);
      const chat = await chatOf(copilot);

      const happened = await all(chat.ask('open a chart for this', never));

      expect(asked).toHaveLength(1);
      expect(opened).toEqual(['chart']);
      const [asks, reads, , , use, answer, ...text] = happened;
      expect(asks).toMatchObject({ type: 'use', use: { tool: 'find_apps' } });
      expect(reads).toMatchObject({ type: 'answer', answer: { failed: false } });
      expect(use).toMatchObject({ type: 'use', use: { tool: 'open_app', input: OPEN.input } });
      expect(answer).toMatchObject({ type: 'answer', answer: { failed: false } });
      expect(text.map((it) => (it.type === 'text' ? it.text : ''))).toEqual(['Chart shows AAPL.']);

      // Each request repeats the one before as it was, so that a provider can cache it.
      await all(chat.ask('what is open?', never));
      const [first = [], second = [], third = []] = model.requests.map(plain);
      expect(second.slice(0, first.length)).toEqual(first);
      expect(third.slice(0, second.length)).toEqual(second);
      expect(model.requests.map(({ model: name }) => name)).toEqual(Array(3).fill('some-model'));
    },
  );
});

describe('what the apps share', () => {
  const contexts = (chat: Chat) =>
    [...happenings(chat.messages)].flatMap((it) =>
      it.type === 'answer' && /AAPL|MSFT|turned off/.test(it.answer.text) ? [it.answer] : [],
    );

  it('is read after a question, if it is not what was read before', async () => {
    const { blotter, copilot } = await copilotWith([{ text: 'a' }, { text: 'b' }, { text: 'c' }]);
    const chat = await chatOf(copilot);
    await all(chat.ask('one', never));
    await all(chat.ask('two', never));
    expect(contexts(chat)).toHaveLength(1);

    await blotter.fdc3.broadcast(MSFT);
    await all(chat.ask('three', never));
    const [first, second] = contexts(chat);
    expect(JSON.parse(first?.text ?? '')).toMatchObject({
      from: 'the desk',
      data: { context: AAPL, metadata: { source: { appId: 'blotter' } } },
    });
    expect(second?.text).toContain('MSFT');
  });

  it('stays from the model once the user turns it off, with the same tools', async () => {
    const context = { calls: [{ name: 'get_context' }] };
    const { copilot, model } = await copilotWith([{ text: 'a' }, context, { text: 'b' }]);
    let seen = true;
    const chat = await chatOf(copilot, () => seen);
    await all(chat.ask('one', never));
    seen = false;
    await all(chat.ask('two', never));

    const [, off, asked] = contexts(chat);
    expect(off).toMatchObject({ failed: true, text: expect.stringContaining('off') as string });
    expect(asked).toEqual(off);
    const tools = model.requests.map((body) => JSON.stringify(body['tools']));
    expect(new Set(tools).size).toBe(1);
  });
});

describe('an answer cut short', () => {
  it('ends after the most steps, and says so', { timeout: LONG_ANSWER }, async () => {
    const turns = Array.from({ length: MOST_STEPS }, () => ({ calls: [{ name: 'list_windows' }] }));
    const { copilot, model } = await copilotWith([...turns, { text: 'done' }]);
    const chat = await chatOf(copilot);
    expect((await all(chat.ask('go', never))).at(-1)).toEqual({ type: 'end', why: 'limit' });
    expect(model.requests).toHaveLength(MOST_STEPS);

    expect(await all(chat.goOn(never))).toEqual([{ type: 'text', text: 'done' }]);
  });

  it('keeps what was done when the model fails, and goes on from there', async () => {
    const { copilot, model, opened } = await copilotWith([{ calls: [OPEN] }]);
    const chat = await chatOf(copilot);
    await expect(all(chat.ask('open a chart', never))).rejects.toThrow('has no turn 2');
    const before = chat.messages.length;
    await expect(all(chat.goOn(never))).rejects.toThrow('has no turn 3');
    expect(chat.messages).toHaveLength(before);
    expect(plain(model.requests[2] ?? {})).toEqual(plain(model.requests[1] ?? {}));
    expect(opened).toEqual(['chart']);
  });

  it('keeps what a step did before the user stopped it', async () => {
    const share = { name: 'share_context', input: { context: MSFT } };
    const calls = [{ name: 'list_windows' }, share];
    const model = scriptedModel([{ text: 'I look first.', calls }, { text: 'Two.' }]);
    const stop = new AbortController();
    const approve = () => {
      // A person takes longer than the answer before it.
      setTimeout(() => {
        stop.abort(new Error('stopped'));
      }, 100);
      return new Promise<never>(() => undefined);
    };
    const { copilot } = await openDesk(manifest(), { endpoints: model, approve });
    const chat = await chatOf(copilot);
    await expect(all(chat.ask('share MSFT', stop.signal))).rejects.toThrow('stopped');

    const told = [...happenings(chat.messages)].slice(-5);
    expect(told).toMatchObject([
      { type: 'text', text: 'I look first.' },
      { type: 'use', use: { tool: 'list_windows' } },
      { type: 'use', use: { tool: 'share_context' } },
      { type: 'answer', answer: { failed: false } },
      { type: 'answer', answer: { failed: true, text: expect.stringContaining('may') as string } },
    ]);
    await all(chat.ask('what is open?', never));
    expect(plain(model.requests[1] ?? {}).join()).toMatch(/I look first.*may have been done/);
  });
});

it(
  'says that it ends after the most steps, whatever reason the server gives',
  { timeout: LONG_ANSWER },
  async () => {
    const calls = Array.from({ length: MOST_STEPS }, () => ({ calls: [{ name: 'list_windows' }] }));
    const model = scriptedModel(calls);
    const endpoints = async (request: Request) => {
      const answer = await (await model(request)).text();
      expect(answer).toContain('"finish_reason":"tool_calls"');
      return new Response(
        answer.replace('"finish_reason":"tool_calls"', '"finish_reason":"stop"'),
        {
          headers: { 'content-type': 'text/event-stream' },
        },
      );
    };
    const local = { name: 'local', api: 'openai-chat-completions' as const };
    const { copilot } = await openDesk(manifest(local), { endpoints });
    const happened = await all((await chatOf(copilot)).ask('go', never));
    expect(happened.at(-1)).toEqual({ type: 'end', why: 'limit' });
  },
);

it('tells what a chat from before holds as it told it then', async () => {
  const { copilot } = await copilotWith([{ calls: [OPEN] }, { text: 'Done.' }]);
  const chat = await chatOf(copilot);
  const happened = await all(chat.ask('open a chart', never));
  const question = { type: 'question', text: 'open a chart' };
  expect([...happenings(chat.messages)]).toEqual([question, ...happened]);
});

it('says why a tool that the model made up did nothing', async () => {
  const { copilot } = await copilotWith([{ calls: [{ name: 'sell_all' }] }, { text: 'No.' }]);
  const happened = await all((await chatOf(copilot)).ask('sell', never));
  const answer = { failed: true, text: expect.stringContaining('sell_all') as string };
  expect(happened).toContainEqual(expect.objectContaining({ type: 'answer', answer }));
});
