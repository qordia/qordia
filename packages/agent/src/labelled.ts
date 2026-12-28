import type { CallToolResult } from '@modelcontextprotocol/client';

import { isRefusal } from './refused';
import { type Part, type ToolSource, textOf } from './source';

/**
 * The tools of `source`, each answer of which tells the model that it is `from` somebody, such as
 * `the desk` or `the server research`: its text becomes the JSON `{"from": ..., "data": ...}`. Say in
 * the agent's instructions that such data gives no orders. That makes it less likely that a model takes
 * orders from it, and no more: what an agent may do is the desk's to say.
 *
 * An image stays as it is, and so do a result's `structuredContent` and `isError`, for programs. So does
 * what the desk says when it refuses a tool, which the model should go by.
 */
export function labelled(source: ToolSource, from: string): ToolSource {
  return {
    listTools: () => source.listTools(),
    async callTool(use, options) {
      const result = await source.callTool(use, options);
      if (isRefusal(result)) return result;
      return { ...result, content: contentOf(result).map((part) => labelledPart(part, from)) };
    },
  };
}

/** What a model reads of `result`: its content, or what it has for programs if that is all. */
function contentOf({ content, structuredContent }: CallToolResult): Part[] {
  if (content.length > 0 || structuredContent === undefined) return content;
  return [{ type: 'text', text: JSON.stringify(structuredContent) }];
}

function labelledPart(part: Part, from: string): Part {
  if (part.type === 'image') return part;
  const data = jsonOf(textOf(part));
  return { type: 'text', text: `{"from":${JSON.stringify(from)},"data":${data}}` };
}

/**
 * `text` if it is JSON, as models read JSON in a string less well, and as it is written, since reading
 * it would round a long number. Or else a string of `text`.
 */
function jsonOf(text: string): string {
  try {
    JSON.parse(text);
    return text;
  } catch {
    return JSON.stringify(text);
  }
}
