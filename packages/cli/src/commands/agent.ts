import { Option, type Command } from 'commander';

import { addAgent, removeAgent, writeChange } from '../add-agent';
import { deskFile } from '../desk';
import { CLIENTS, type ClientName, thisComputer } from '../mcp-clients';

export const MANIFEST = ['--manifest <qordia.json>', "the desk's manifest", 'qordia.json'] as const;

/** `add agent`, among the parts that `add` adds. */
export function addAgentCommand(add: Command): void {
  const clients = Object.entries(CLIENTS).map(([name, title]) => `${name} is ${title}`);
  add
    .command('agent')
    .argument('<name>', "the agent's id, such as claude")
    .addOption(
      new Option('--client <client>', `the MCP client that uses the desk: ${clients.join(', ')}`)
        .choices(Object.keys(CLIENTS))
        .makeOptionMandatory(),
    )
    .option('--install', "write the client's settings, and not only print what to add")
    .option(...MANIFEST)
    .description(
      "Makes an MCP client, such as Claude Desktop, an agent of the desk: lists it in the manifest's " +
        "apps, unless it is there, with what the desk's other apps share and mark for agents, and " +
        'gives the settings that have the client start @qordia/mcp-server as it.',
    )
    .action(async (name: string, options: AddAgentOptions) => {
      const { manifest } = deskFile(options.manifest);
      const install = options.install === true;
      const change = await addAgent(name, options.client, manifest, install, thisComputer());
      console.log(change.lines.join('\n'));
      writeChange(change);
    });
}

/** `qordia remove`, which has only `agent`. */
export function removeCommands(program: Command): void {
  program
    .command('remove')
    .description('Take out what add agent added.')
    .command('agent')
    .argument('<name>', "the agent's id, such as claude")
    .option(...MANIFEST)
    .description(
      "Takes the agent out of the manifest's apps, and its server out of the settings of each MCP " +
        'client that has it.',
    )
    .action((name: string, options: { manifest: string }) => {
      const { manifest } = deskFile(options.manifest);
      console.log(removeAgent(name, manifest, thisComputer()).join('\n'));
    });
}

interface AddAgentOptions {
  client: ClientName;
  install?: boolean;
  manifest: string;
}
