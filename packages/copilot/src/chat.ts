/** A chat with the model, which works with the desk's tools until it has answered. */
import type { ToolSource } from '@qordia/agent';
import { unlessAborted } from '@qordia/protocol';
import {
  type FinishReason,
  type LanguageModel,
  type ModelMessage,
  type TextStreamPart,
  type ToolCallPart,
  ToolLoopAgent,
  type ToolSet,
  isStepCount,
} from 'ai';

import { PROVIDER_OPTIONS } from './model';
import { type Answer, type ToolResult, answerIn, answerOf, readings } from './readings';
import { unfinished } from './unfinished';

/** The most times that the model is asked for one question. */
export const MOST_STEPS = 12;

/** What a chat runs on, the same from its first question to its last. */
export interface Setting {
  model: LanguageModel;
  /** The tools of the desk and of its MCP servers. */
  tools: ToolSet;
  /** The desk's own tools, for the readings. */
  desk: ToolSource;
  instructions: string;
}

/** Makes what a new chat runs on, until `signal` stops it. */
export type NewSetting = (signal: AbortSignal) => Promise<Setting>;

/** A use of a tool. */
export interface Use {
  id: string;
  tool: string;
  input: unknown;
}

/** What happens during a chat. */
export type Happening =
  | { type: 'question'; text: string }
  | { type: 'text'; text: string }
  | { type: 'use'; use: Use }
  | { type: 'answer'; id: string; answer: Answer }
  /**
   * The answer ends before it is done: the model was asked {@link MOST_STEPS} times, its answer was as
   * long as it may be, or its provider kept it back.
   */
  | { type: 'end'; why: 'limit' | 'tooLong' | 'keptBack' };

export class Chat {
  readonly #newSetting: NewSetting;
  #setting: Setting | undefined;
  readonly #messages: ModelMessage[];

  /** A new chat, or with `messages` one from before. It gets its setting for the first answer. */
  constructor(newSetting: NewSetting, messages: readonly ModelMessage[] = []) {
    this.#newSetting = newSetting;
    this.#messages = [...messages];
  }

  /** What the model is sent, which only grows, but for an answer that it has to begin again. */
  get messages(): readonly ModelMessage[] {
    return this.#messages;
  }

  /** Asks `question`, and tells what happens until it is answered. */
  async *ask(question: string, signal: AbortSignal): AsyncGenerator<Happening, void> {
    this.#messages.push({ role: 'user', content: question });
    yield* this.goOn(signal);
  }

  /** Goes on from what is there, as after an answer that failed or was cut short. */
  async *goOn(signal: AbortSignal): AsyncGenerator<Happening, void> {
    this.#setting ??= await unlessAborted(this.#newSetting(signal), signal);
    const { desk, tools } = this.#setting;
    const last = this.#messages.at(-1)?.role;
    if (last === 'user') {
      const read = await readings(desk, Object.keys(tools), this.#messages, signal);
      this.#messages.push(...read);
      yield* happenings(read);
    }
    // Models do not go on from the middle of a text.
    if (last === 'assistant') this.#messages.pop();
    yield* this.#answer(this.#setting, signal);
  }

  async *#answer(setting: Setting, signal: AbortSignal): AsyncGenerator<Happening, void> {
    const { model, tools, instructions } = setting;
    /** The steps that are over but not among the messages yet, and what the one that comes now told. */
    const over: ModelMessage[] = [];
    let step: Happening[] = [];
    /** Whether the last step used a tool, after which only the limit ends an answer. */
    let usedTools = false;
    const agent = new ToolLoopAgent({
      model,
      tools,
      instructions,
      stopWhen: isStepCount(MOST_STEPS),
      providerOptions: PROVIDER_OPTIONS,
      // It comes in the stream too, and the SDK would write it to the console.
      onError: () => undefined,
    });
    const answer = await agent.stream({
      messages: [...this.#messages],
      abortSignal: signal,
      onStepEnd: ({ response }) => {
        over.push(...response.messages);
      },
    });
    try {
      for await (const part of answer.stream) {
        if (part.type === 'error') throw part.error;
        // The SDK is done with a step by the time that the next one starts.
        if (part.type === 'start-step') this.#messages.push(...over.splice(0));
        if (part.type === 'finish-step') {
          usedTools = step.some(({ type }) => type === 'use');
          step = [];
        }
        if (part.type === 'finish') yield* endOf(part.finishReason, usedTools);
        const happening = happeningOf(part);
        if (happening === undefined) continue;
        step.push(happening);
        yield happening;
      }
      signal.throwIfAborted();
    } finally {
      this.#messages.push(...(step.length > 0 ? unfinished(step) : over));
    }
  }
}

/** What `part` of the model's answer tells people, if anything. */
function happeningOf(part: TextStreamPart<ToolSet>): Happening | undefined {
  switch (part.type) {
    case 'text-delta':
      return { type: 'text', text: part.text };
    case 'tool-call':
      return useOf(part);
    case 'tool-result':
      return { type: 'answer', id: part.toolCallId, answer: answerOf(part.output as ToolResult) };
    case 'tool-error':
      // The model asked for no such tool, or gave it what it does not take.
      return {
        type: 'answer',
        id: part.toolCallId,
        answer: { text: String(part.error), failed: true },
      };
    default:
      return undefined;
  }
}

/** Why an answer ends before it is done, by what the SDK says of its end. */
const EARLY: Partial<Record<FinishReason, 'tooLong' | 'keptBack'>> = {
  length: 'tooLong',
  'content-filter': 'keptBack',
};

/** Tells if an answer ended early, as at the limit of steps, where not every server gives that reason. */
function* endOf(reason: FinishReason, usedTools: boolean): Generator<Happening, void> {
  const why = usedTools ? 'limit' : EARLY[reason];
  if (why !== undefined) yield { type: 'end', why };
}

function useOf({ toolCallId: id, toolName: tool, input }: Omit<ToolCallPart, 'type'>): Happening {
  return { type: 'use', use: { id, tool, input } };
}

/** What happened in `messages`, as when somebody opens a chat from before. */
export function* happenings(messages: readonly ModelMessage[]): Generator<Happening, void> {
  for (const { role, content } of messages) {
    if (typeof content === 'string') {
      if (role !== 'system') yield { type: role === 'user' ? 'question' : 'text', text: content };
      continue;
    }
    for (const part of content) {
      if (part.type === 'text') yield { type: 'text', text: part.text };
      if (part.type === 'tool-call') yield useOf(part);
      if (part.type === 'tool-result') {
        yield { type: 'answer', id: part.toolCallId, answer: answerIn(part.output) };
      }
    }
  }
}
