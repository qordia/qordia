import { Option, type Command } from 'commander';

import { addAgent, removeAgent, writeChange } from '../add-agent';
import {
  AGENT_TEMPLATES,
  type AgentTemplate,
  DEFAULT_AGENT_TEMPLATE,
  addAgentApp,
} from '../add-agent-app';
import { addCopilot } from '../add-copilot';
import { deskFile } from '../desk';
import { CLIENTS, type ClientName, thisComputer } from '../mcp-clients';
import { DEFAULT_PROVIDER, PROVIDERS, type Provider } from '../model-endpoint';
import { npmShown } from '../npm';
import { MANIFEST, NO_INSTALL, reportAdded } from './added';

/** `add agent`, among the parts that `add` adds. */
export function addAgentCommand(add: Command): void {
  const templates = Object.entries(AGENT_TEMPLATES).map(([name, { is }]) => `${name} is ${is}`);
  const clients = Object.entries(CLIENTS).map(([name, title]) => `${name} is ${title}`);
  add
    .command('agent')
    .argument('<name>', "the agent's id, such as assistant")
    .addOption(
      new Option('--template <template>', templates.join(', '))
        .choices(Object.keys(AGENT_TEMPLATES))
        .default(DEFAULT_AGENT_TEMPLATE),
    )
    .addOption(provider())
    .option(...NO_INSTALL)
    .addOption(
      new Option('--client <client>', `make an MCP client the agent: ${clients.join(', ')}`)
        .choices(Object.keys(CLIENTS))
        .conflicts(['template', 'provider']),
    )
    .option('--install', 'with --client, write its settings, and not only print what to add')
    .option(...MANIFEST)
    .description(
      "Writes a new agent, which a language model drives, into the desk's apps folder, and lists it " +
        "in the manifest's apps, with what the desk's other apps share and mark for agents, and " +
        "its model in agents.endpoints. Then installs the desk's packages. With --client, it makes " +
        'an MCP client, such as Claude Desktop, an agent of the desk instead, and gives the ' +
        'settings that have the client start @qordia/mcp-server as it.',
    )
    .action(async (name: string, options: AddAgentOptions) => {
      const { manifest } = deskFile(options.manifest);
      const { client, template, provider, install } = options;
      if (client === undefined) {
        if (install === true) {
          throw new Error("--install writes an MCP client's settings: give --client");
        }
        const agent = await addAgentApp(name, template, provider, manifest);
        await reportAdded(`the agent ${name}`, agent, manifest, install !== false);
        return;
      }
      const change = await addAgent(name, client, manifest, install === true, thisComputer());
      console.log(change.lines.join('\n'));
      writeChange(change);
    });
}

/** `add copilot`, Qordia's own agent. */
export function addCopilotCommand(add: Command): void {
  add
    .command('copilot')
    .addOption(provider())
    .option(...MANIFEST)
    .option(...NO_INSTALL)
    .description(
      "Adds Qordia's copilot, a chat that sees what the desk's apps share and works with them: " +
        "installs its package, @qordia/copilot, and lists it in the manifest's apps, with what the " +
        "desk's other apps share and mark for agents, and its model in agents.endpoints.",
    )
    .action(async (options: { provider: Provider; manifest: string; install: boolean }) => {
      const { manifest } = deskFile(options.manifest);
      const npm = options.install ? npmShown : undefined;
      const copilot = await addCopilot(options.provider, manifest, npm);
      await reportAdded('the copilot', copilot, manifest, false);
    });
}

/** Who runs the model of a new agent. */
function provider(): Option {
  return new Option('--provider <provider>', 'who runs its model')
    .choices(Object.keys(PROVIDERS))
    .default(DEFAULT_PROVIDER);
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
        'client that has it. It leaves the code of an agent in the apps folder, and its endpoints.',
    )
    .action(async (name: string, options: { manifest: string }) => {
      const { manifest } = deskFile(options.manifest);
      console.log((await removeAgent(name, manifest, thisComputer())).join('\n'));
    });
}

interface AddAgentOptions {
  template: AgentTemplate;
  provider: Provider;
  client?: ClientName;
  /** With `--install` true, with `--no-install` false. */
  install?: boolean;
  manifest: string;
}
