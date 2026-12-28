/**
 * The chats that the copilot keeps, as an app's state: `chats` lists them, and `chat.<id>` has the
 * messages of one, shortened to fit. The list names every one that has messages, also when a change is cut
 * short, so that the user can always delete it.
 */
import { inTurn } from '@qordia/protocol';
import type { AssistantContent, ModelMessage, ToolContent } from 'ai';

import type { Desk } from './desk';
import { answerIn, outputOf } from './readings';

/** The most chats that are kept: the oldest goes for a new one. */
export const MOST_CHATS = 20;
/** The most bytes of JSON of a chat: a value of state has at most 64 KiB. */
const MOST_BYTES = 60 * 1024;
/** The most bytes of what a tool got or answered, and of a text of the user's or the model's. */
const TOOL_BYTES = 2 * 1024;
const TEXT_BYTES = 8 * 1024;
const ELLIPSIS_BYTES = 3;
const TITLE_BYTES = 120;

const LIST = 'chats';
const keyOf = (id: string) => `chat.${id}`;

/** A chat in the list. */
export interface Kept {
  id: string;
  /** Its first question. */
  title: string;
  /** When it was last added to, in milliseconds since 1970. */
  at: number;
}

export class Chats {
  readonly #state: Desk['state'];
  /** So that a change of the list starts from the one before it. */
  readonly #changes = inTurn();

  constructor(state: Desk['state']) {
    this.#state = state;
  }

  /** The chats, the latest first. */
  list(): Promise<Kept[]> {
    return this.#changes(() => this.#list());
  }

  /** The messages of the chat `id`, none if it is gone. */
  async open(id: string): Promise<ModelMessage[]> {
    return ((await this.#state.get(keyOf(id))) ?? []) as ModelMessage[];
  }

  /** Keeps `messages` as the chat `id`, shortened, as the latest. */
  keep(id: string, messages: readonly ModelMessage[]): Promise<void> {
    return this.#changes(async () => {
      const kept = await this.#list();
      const before = kept.find((chat) => chat.id === id);
      const title = before?.title ?? titleOf(messages);
      const others = kept.filter((chat) => chat.id !== id);
      const stay = others.slice(0, MOST_CHATS - 1);
      await this.#forget(others.slice(MOST_CHATS - 1));
      await this.#state.set(LIST, [{ id, title, at: Date.now() }, ...stay]);
      await this.#state.set(keyOf(id), shortened(messages));
    });
  }

  /** Deletes `chats`. */
  delete(chats: readonly Kept[]): Promise<void> {
    const ids = new Set(chats.map(({ id }) => id));
    return this.#changes(async () => {
      const left = (await this.#list()).filter(({ id }) => !ids.has(id));
      await this.#forget(chats);
      await this.#state.set(LIST, left);
    });
  }

  async #list(): Promise<Kept[]> {
    return ((await this.#state.get(LIST)) ?? []) as Kept[];
  }

  async #forget(chats: readonly Kept[]): Promise<void> {
    for (const { id } of chats) await this.#state.delete(keyOf(id));
  }
}

function titleOf([question]: readonly ModelMessage[]): string {
  const text = typeof question?.content === 'string' ? question.content : '';
  return cut(text.trim(), TITLE_BYTES);
}

/**
 * `messages` with at most {@link MOST_BYTES} of JSON: without the model's thinking, which it needs only
 * while it answers, with long texts cut, and without the oldest questions if it is still too long.
 */
export function shortened(messages: readonly ModelMessage[]): ModelMessage[] {
  const questions: ModelMessage[][] = [];
  for (const message of messages.flatMap(brief)) {
    if (message.role === 'user') questions.push([]);
    questions.at(-1)?.push(message);
  }
  const kept: ModelMessage[] = [];
  let bytes = 0;
  for (const question of questions.reverse()) {
    bytes += bytesOf(question);
    if (bytes > MOST_BYTES) break;
    kept.unshift(...question);
  }
  const [last = []] = questions;
  return kept.length > 0 ? kept : withoutTools(last);
}

/** The question that starts `messages` and the last answer to it. */
function withoutTools([question, ...messages]: ModelMessage[]): ModelMessage[] {
  const answers = messages.filter(
    ({ role, content }) =>
      role === 'assistant' && (content as Part[]).every(({ type }) => type === 'text'),
  );
  return [question, answers.at(-1)].filter((message) => message !== undefined);
}

type Part = Exclude<AssistantContent, string>[number] | ToolContent[number];

/** `message` with its long texts cut, or nothing if only thinking was in it. */
function brief({ role, content }: ModelMessage): ModelMessage[] {
  if (typeof content === 'string') {
    const text = cut(content, TEXT_BYTES);
    return role === 'user' ? [{ role, content: text }] : [];
  }
  const parts = (content as Part[]).flatMap(briefPart);
  return parts.length === 0 ? [] : [{ role, content: parts } as ModelMessage];
}

function briefPart(part: Part): Part[] {
  switch (part.type) {
    case 'text':
      return [{ type: 'text', text: cut(part.text, TEXT_BYTES) }];
    case 'tool-call': {
      const { type, toolCallId, toolName, input } = part;
      const short = bytesOf(input) > TOOL_BYTES ? { leftOut: 'too long to keep' } : input;
      return [{ type, toolCallId, toolName, input: short }];
    }
    case 'tool-result': {
      const { type, toolCallId, toolName, output } = part;
      const { text, failed } = answerIn(output);
      const short = outputOf({ text: cut(text, TOOL_BYTES), failed });
      return [{ type, toolCallId, toolName, output: short }];
    }
    default:
      return [];
  }
}

/** `text`, or its start and an ellipsis if it takes more than `most` bytes of JSON. */
function cut(text: string, most: number): string {
  let kept = '';
  let bytes = 0;
  for (const character of text) {
    // Without its quotes.
    bytes += bytesOf(character) - 2;
    if (bytes > most) return `${kept}…`;
    if (bytes <= most - ELLIPSIS_BYTES) kept += character;
  }
  return text;
}

const encoder = new TextEncoder();

function bytesOf(value: unknown): number {
  return encoder.encode(JSON.stringify(value)).length;
}
