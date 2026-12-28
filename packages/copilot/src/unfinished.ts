/** What a chat keeps of a step that was cut short, by the user or by a failure. */
import type { AssistantContent, ModelMessage } from 'ai';

import type { Happening } from './chat';
import { type Answer, outputOf } from './readings';

/** What the model reads of a tool whose answer did not come: the desk may have done it. */
const NO_ANSWER = 'No answer came before this was stopped. It may have been done.';

/** What happened in the `step`, as messages that any model takes. */
export function unfinished(step: readonly Happening[]): ModelMessage[] {
  const said: Exclude<AssistantContent, string> = [];
  const answers = new Map<string, Answer>();
  for (const happening of step) {
    if (happening.type === 'answer') answers.set(happening.id, happening.answer);
    if (happening.type === 'use') {
      const { id, tool, input } = happening.use;
      // What a model wrote that is no JSON comes as its text, which no model takes back.
      const given = typeof input === 'object' ? input : {};
      said.push({ type: 'tool-call', toolCallId: id, toolName: tool, input: given });
    }
    if (happening.type === 'text') {
      const last = said.at(-1);
      if (last?.type === 'text') last.text += happening.text;
      else said.push({ type: 'text', text: happening.text });
    }
  }
  const content = said.filter((part) => part.type !== 'text' || part.text.trim() !== '');
  const results = content.flatMap((part) => {
    if (part.type !== 'tool-call') return [];
    const { toolCallId, toolName } = part;
    const answer = answers.get(toolCallId) ?? { text: NO_ANSWER, failed: true };
    return [{ type: 'tool-result' as const, toolCallId, toolName, output: outputOf(answer) }];
  });
  return [
    ...(content.length > 0 ? [{ role: 'assistant' as const, content }] : []),
    ...(results.length > 0 ? [{ role: 'tool' as const, content: results }] : []),
  ];
}
