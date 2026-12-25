import { createInterface } from 'node:readline/promises';
import { Writable } from 'node:stream';
import { text } from 'node:stream/consumers';

import type { Command } from 'commander';

import { deskManifest } from '../desk';
import { ask } from '../runtime/ask';
import { findRuntime } from '../runtime/find';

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

/** The key that somebody types, unseen, once `question` asks for it, or that a pipe gives. */
async function typed(question: string): Promise<string> {
  if (!process.stdin.isTTY) return text(process.stdin);
  const unseen = new Writable({
    write: (_chunk, _encoding, done) => {
      done();
    },
  });
  const lines = createInterface({ input: process.stdin, output: unseen, terminal: true });
  const stop = new AbortController();
  lines.once('SIGINT', () => {
    stop.abort();
  });
  process.stderr.write(question);
  try {
    return await lines.question('', { signal: stop.signal });
  } catch (error) {
    throw stop.signal.aborted ? new Error('no key was given') : error;
  } finally {
    lines.close();
    process.stderr.write('\n');
  }
}
