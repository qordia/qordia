import { resolve } from 'node:path';

import type { Command } from 'commander';

export function mcpCommands(program: Command): void {
  program
    .command('mcp')
    .argument('[folder]', "the desk's folder, this one if none")
    .description(
      'Serves a desk to an AI coding tool, over MCP on standard input and output. Its tools check ' +
        'the desk as qordia validate does, give the schemas, search and read the docs of this ' +
        "version, and add to the desk as qordia add does. A tool starts it from the desk's " +
        '.mcp.json. See https://qordia.app/docs/ai-coding-tools.',
    )
    .action(async (folder?: string) => {
      // The MCP SDK loads only for this command.
      const { serveDesk } = await import('../mcp');
      serveDesk(resolve(folder ?? '.'));
    });
}
