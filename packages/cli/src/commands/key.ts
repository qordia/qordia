import type { Command } from 'commander';

import { deskManifest } from '../desk';
import { ask } from '../runtime/ask';
import { findRuntime } from '../runtime/find';
import { typed } from '../typed';

export function keyCommands(program: Command): void {
  const key = program
    .command('key')
    .description(
      "The keys that a desk signs in to its agents' models and MCP servers with. The computer's " +
        'keyring holds them, for its user, and no app gets them.',
    );
  onEndpoint(key, 'set')
    .description(
      'Keeps the key of an endpoint, which it asks for or reads from stdin, in place of any before ' +
        'it. A desk that runs takes it for its next request.',
    )
    .action(async (endpoint: string, { manifest }: { manifest: string }) => {
      const input = await typed(`Key for ${endpoint}: `);
      await change('--set-key', endpoint, manifest, input);
    });
  onEndpoint(key, 'remove')
    .description('Forgets the key of an endpoint.')
    .action(async (endpoint: string, { manifest }: { manifest: string }) => {
      await change('--remove-key', endpoint, manifest);
    });
}

function onEndpoint(key: Command, name: string): Command {
  return key
    .command(name)
    .argument('<endpoint>', "the id of one of the manifest's `agents.endpoints`")
    .option('--manifest <file or url>', "the desk's manifest, as when it starts", 'qordia.json');
}

/** Has the runtime of the desk of `manifest` do with the key of `endpoint` as `flag` says. */
async function change(
  flag: string,
  endpoint: string,
  manifest: string,
  input?: string,
): Promise<void> {
  const desk = deskManifest(manifest);
  const runtime = await findRuntime(desk.runtimeVersion);
  const args = [flag, endpoint, '--manifest', desk.manifest];
  ask(runtime.program, args, { minutes: 2, input });
}
