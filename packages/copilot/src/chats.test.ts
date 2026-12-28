import type { ModelMessage } from 'ai';
import { expect, it } from 'vitest';

import { Chats, MOST_CHATS, shortened } from './chats';
import { manifest, openDesk } from './desk.fixture';

const said = (text: string): ModelMessage[] => [
  { role: 'user', content: text },
  { role: 'assistant', content: [{ type: 'text', text: `You said ${text}` }] },
];

async function newChats() {
  const { copilot } = await openDesk(manifest(), {});
  return { chats: new Chats(copilot.state), state: copilot.state };
}

/** `count` uses of a tool, each a step of an answer that starts with what the model thought. */
function steps(count: number, text: string): ModelMessage[] {
  return Array.from({ length: count }, (_, index): ModelMessage[] => {
    const use = { toolCallId: `call-${String(index)}`, toolName: 'find_apps' };
    const reasoning = { type: 'reasoning' as const, text };
    const output = { type: 'text' as const, value: text };
    return [
      { role: 'assistant', content: [reasoning, { type: 'tool-call', ...use, input: { text } }] },
      { role: 'tool', content: [{ type: 'tool-result', ...use, output }] },
    ];
  }).flat();
}

/** A question of `text`, the answer to which took `count` uses of a tool. */
function asked(text: string, count: number): ModelMessage[] {
  const [asks, answers] = said(text) as [ModelMessage, ModelMessage];
  return [asks, ...steps(count, text), answers];
}

/** The ids in the parts of `type` in `messages`. */
const idsIn = (messages: ModelMessage[], type: string) =>
  messages
    .flatMap(({ content }) => (typeof content === 'string' ? [] : (content as object[])))
    .filter((part) => 'type' in part && part.type === type)
    .map((part) => 'toolCallId' in part && part.toolCallId);

it.each([
  ['a short one', asked('hello', 1)],
  ['long texts', asked('long '.repeat(9000), 3)],
  ['texts that take six bytes a character', asked('\u0001'.repeat(9000), 12)],
  ['texts of emoji', asked('🙂'.repeat(9000), 12)],
  ['more steps than fit', asked('long '.repeat(9000), 40)],
  [
    'more questions than fit',
    Array.from({ length: 9 }, () => asked('long '.repeat(900), 9)).flat(),
  ],
])('shortens a chat of %s to a value that the desk keeps', async (_, messages: ModelMessage[]) => {
  const { chats } = await newChats();
  await chats.keep('it', messages);
  const kept = await chats.open('it');

  expect(kept).toEqual(shortened(messages));
  expect(kept[0]?.role).toBe('user');
  expect(kept.at(-1)).toMatchObject({ role: 'assistant', content: [{ type: 'text' }] });
  expect(idsIn(kept, 'reasoning')).toEqual([]);
  expect(idsIn(kept, 'tool-result')).toEqual(idsIn(kept, 'tool-call'));
  expect(shortened(kept)).toEqual(kept);
});

it('leaves a short chat as it is, but for the thinking', () => {
  const [asks, answers] = said('hello') as [ModelMessage, ModelMessage];
  const thinks: ModelMessage = { role: 'assistant', content: [{ type: 'reasoning', text: 'hm' }] };
  expect(shortened([asks, thinks, answers])).toEqual([asks, answers]);
});

it('keeps the latest chats, each by its first question', async () => {
  const { chats, state } = await newChats();
  for (let count = 0; count <= MOST_CHATS; count += 1) {
    await chats.keep(`id-${String(count)}`, said(`question ${String(count)}`));
  }
  await chats.keep('id-3', [...said('question 3'), ...said('more')]);

  const kept = await chats.list();
  expect(kept).toHaveLength(MOST_CHATS);
  expect(kept.slice(0, 2).map(({ title }) => title)).toEqual(['question 3', 'question 20']);
  expect(await chats.open('id-3')).toEqual([...said('question 3'), ...said('more')]);
  expect(await state.get('chat.id-0')).toBeNull();
});

it('deletes one chat, or all', async () => {
  const { chats, state } = await newChats();
  for (const id of ['a', 'b', 'c']) await chats.keep(id, said(id));
  await chats.delete((await chats.list()).filter(({ id }) => id === 'b'));
  expect((await chats.list()).map(({ id }) => id)).toEqual(['c', 'a']);
  expect(await chats.open('b')).toEqual([]);

  await chats.delete(await chats.list());
  expect(await chats.list()).toEqual([]);
  expect(await state.get('chat.a')).toBeNull();
});

it('lists every chat that is stored, also when a change is cut short', async () => {
  const { state } = await newChats();
  let left = Infinity;
  /** `change`, unless the window has closed. */
  const cut = <T extends unknown[]>(change: (...given: T) => Promise<void>) => {
    return async (...given: T) => {
      left -= 1;
      if (left < 0) throw new Error('the window closed');
      await change(...given);
    };
  };
  const chats = new Chats({
    ...state,
    set: cut(state.set.bind(state)),
    delete: cut(state.delete.bind(state)),
  });
  const listed = async () => (await chats.list()).map(({ id }) => id);
  await chats.keep('a', said('a'));
  await chats.keep('b', said('b'));

  left = 1;
  await expect(chats.keep('c', said('c'))).rejects.toThrow('closed');
  expect(await listed()).toEqual(['c', 'b', 'a']);
  left = 1;
  await expect(chats.delete(await chats.list())).rejects.toThrow('closed');
  expect(await listed()).toEqual(['c', 'b', 'a']);
  left = Infinity;
  await chats.delete(await chats.list());
  expect(await state.get('chat.a')).toBeNull();
});

it('takes changes that come at once in turn', async () => {
  const { chats } = await newChats();
  await chats.keep('a', said('a'));
  const kept = await chats.list();
  await Promise.all([chats.keep('b', said('b')), chats.keep('c', said('c')), chats.delete(kept)]);
  expect((await chats.list()).map(({ id }) => id)).toEqual(['c', 'b']);
});
