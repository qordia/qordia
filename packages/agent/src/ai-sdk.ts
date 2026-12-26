/**
 * The tools of a desk's agents for the AI SDK, version 7.
 *
 * @packageDocumentation
 */
import type { CallToolResult, Tool } from '@modelcontextprotocol/client';
import { type ToolResultPart, type ToolSet, dynamicTool, jsonSchema } from 'ai';

import type { ToolSource } from './source';
import { type InTurn, inTurn } from './turns';

type ModelOutput = ToolResultPart['output'];
type ModelPart = Extract<
  Extract<ModelOutput, { type: 'content' }>['value'][number],
  { type: 'text' | 'file' }
>;
type Part = CallToolResult['content'][number];

/**
 * The tools of `sources` that there are now, for the `tools` of the AI SDK's `generateText`,
 * `streamText` and `ToolLoopAgent`. Rejects if two have the same name, and if a source does not list
 * its tools, as when an MCP server is away. When the model uses several at once they run one after
 * another, as the desk asks its user to approve one use of an agent's at a time.
 */
export async function aiTools(...sources: ToolSource[]): Promise<ToolSet> {
  const tools: ToolSet = {};
  const uses = inTurn();
  for (const source of sources) {
    for (const tool of (await source.listTools()).tools) {
      if (Object.hasOwn(tools, tool.name)) {
        throw new Error(`two tools are named ${tool.name}`);
      }
      tools[tool.name] = aiTool(source, tool, uses);
    }
  }
  return tools;
}

function aiTool(source: ToolSource, tool: Tool, uses: InTurn) {
  const { name, description, inputSchema } = tool;
  return dynamicTool({
    ...(description !== undefined && { description }),
    inputSchema: jsonSchema(inputSchema as Parameters<typeof jsonSchema>[0]),
    execute: (input, { abortSignal: signal }) =>
      uses(() => {
        signal?.throwIfAborted();
        const use = { name, arguments: input as Record<string, unknown> };
        return source.callTool(use, signal && { signal });
      }),
    toModelOutput: ({ output }) => modelOutput(output as CallToolResult),
  });
}

/** What the model gets of a result: its content, or what it has for programs if that is all. */
function modelOutput({ content, structuredContent, isError }: CallToolResult): ModelOutput {
  if (isError === true) {
    return { type: 'error-text', value: content.map(textOf).join('\n') };
  }
  if (content.length === 0 && structuredContent !== undefined) {
    return { type: 'text', value: JSON.stringify(structuredContent) };
  }
  return { type: 'content', value: content.map(modelPart) };
}

function modelPart(part: Part): ModelPart {
  if (part.type === 'image') {
    return { type: 'file', mediaType: part.mimeType, data: { type: 'data', data: part.data } };
  }
  return { type: 'text', text: textOf(part) };
}

function textOf(part: Part): string {
  return part.type === 'text' ? part.text : JSON.stringify(part);
}
