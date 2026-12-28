import type { CallToolResult, Tool } from '@modelcontextprotocol/client';

/** One use of a tool, as a model asks for it. */
export interface ToolUse {
  name: string;
  arguments?: Record<string, unknown> | undefined;
}

/**
 * Tools for a language model, as an MCP client has them: the `Client` of the MCP SDK is one too, and
 * what takes the tools of an MCP client takes these.
 */
export interface ToolSource {
  /** The tools there are now. */
  listTools(): Promise<{ tools: Tool[] }>;
  /**
   * Uses the tool `name` as the model asks. A tool that fails or is refused has a result with `isError`
   * that tells the model why. Rejects once `signal` aborts.
   */
  callTool(use: ToolUse, options?: { signal?: AbortSignal }): Promise<CallToolResult>;
}

/** A part of a tool's result. */
export type Part = CallToolResult['content'][number];

/** What a model reads of `part`. */
export function textOf(part: Part): string {
  return part.type === 'text' ? part.text : JSON.stringify(part);
}
