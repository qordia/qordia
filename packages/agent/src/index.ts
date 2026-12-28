/**
 * The tools of a desk's agents, for a language model: the desk's own, and those of the MCP servers that
 * the desk's manifest lists. `@qordia/agent/ai-sdk` gives them to the AI SDK.
 *
 * @packageDocumentation
 */
export { deskTools } from './desk';
export { labelled } from './labelled';
export { type McpOptions, mcpClient } from './mcp';
export type { ToolSource, ToolUse } from './source';
