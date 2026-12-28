/** What the copilot reads of the desk itself after each question, as if the model had asked for it. */
import type { ToolSource } from '@qordia/agent';
import type { ModelMessage, ToolResultPart } from 'ai';

/** The context that the desk's apps share, which the user can keep from the copilot. */
const CONTEXT = 'get_context';
const READINGS = ['find_apps', CONTEXT];

const HIDDEN = 'The user has turned off that you see this. Go by what they write.';

/**
 * `source`, the desk's tools, but while `seen` says no, what the desk's apps share stays from the
 * model. The tool stays in the list, which must not change during a chat.
 */
export function whileSeen(source: ToolSource, seen: () => boolean): ToolSource {
  return {
    listTools: () => source.listTools(),
    callTool: (use, options) =>
      use.name === CONTEXT && !seen()
        ? Promise.resolve({ content: [{ type: 'text', text: HIDDEN }], isError: true })
        : source.callTool(use, options),
  };
}

export type ToolResult = Awaited<ReturnType<ToolSource['callTool']>>;

/** What a tool answered, or why it did nothing, as the model reads it. */
export interface Answer {
  text: string;
  failed: boolean;
}

/** The answer that is the `result` of a tool. */
export function answerOf({ content, isError }: ToolResult): Answer {
  const text = content.map((part) => (part.type === 'text' ? part.text : `[${part.type}]`));
  return { text: text.join('\n'), failed: isError === true };
}

/** `answer` as a chat has it. */
export function outputOf({ text, failed }: Answer): ToolResultPart['output'] {
  return { type: failed ? 'error-text' : 'text', value: text };
}

/** The answer that a chat has as `output`. */
export function answerIn(output: ToolResultPart['output']): Answer {
  return { text: textOf(output), failed: output.type === 'error-text' };
}

function textOf(output: ToolResultPart['output']): string {
  switch (output.type) {
    case 'text':
    case 'error-text':
      return output.value;
    case 'content':
      return output.value.map((part) => ('text' in part ? part.text : '[file]')).join('\n');
    default:
      return JSON.stringify(output);
  }
}

/** What the tool `name` last answered in `messages`. */
function lastAnswer(messages: ModelMessage[], name: string): string | undefined {
  const results = messages
    .flatMap(({ role, content }) => (role === 'tool' ? content : []))
    .filter((part) => part.type === 'tool-result');
  const last = results.filter(({ toolName }) => toolName === name).at(-1);
  return last && textOf(last.output);
}

/**
 * The readings that `source`, which has the tools `names`, gives now and that differ from the last ones
 * in `messages`: each as a use of a tool and its answer. What was sent before stays as it was, so that
 * a provider can cache it, and Claude's thinking stays tied to it.
 */
export async function readings(
  source: ToolSource,
  names: string[],
  messages: ModelMessage[],
  signal: AbortSignal,
): Promise<ModelMessage[]> {
  const read: ModelMessage[] = [];
  for (const toolName of READINGS.filter((name) => names.includes(name))) {
    const result = await source.callTool({ name: toolName }, { signal });
    const answer = answerOf(result);
    if (answer.text === lastAnswer(messages, toolName)) continue;
    const use = { toolCallId: crypto.randomUUID(), toolName };
    const output = outputOf(answer);
    read.push(
      { role: 'assistant', content: [{ type: 'tool-call', ...use, input: {} }] },
      { role: 'tool', content: [{ type: 'tool-result', ...use, output }] },
    );
  }
  return read;
}
