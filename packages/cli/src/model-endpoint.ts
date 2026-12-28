/** An agent and its model's endpoint in a desk's manifest, as each command that adds an agent writes them. */
import type { AgentEndpoint, EndpointModel } from '@qordia/protocol';

import { type Desk, checkOpens, listed, readDesk } from './adding';
import { agentEntry, appsOf, readsNothing } from './agent-entry';
import { runtimeVersionIn } from './desk';
import { editedJson, isObject } from './files';
import { ownVersion } from './own';
import { signAgain } from './sign';

const giveKey = (endpoint: string) => `Give the desk its key: npx qordia key set ${endpoint}`;

/** Who runs a new agent's model: the endpoint, a model it has, and what makes that ready. */
export const PROVIDERS = {
  ollama: {
    url: 'http://localhost:11434/v1/',
    auth: { type: 'none' },
    model: { name: 'qwen3:8b', api: 'openai-chat-completions' },
    ready: (_: string, model: string) => `Ollama runs it: ollama pull ${model} gets it.`,
  },
  anthropic: {
    url: 'https://api.anthropic.com/v1/',
    auth: { type: 'key', header: 'x-api-key' },
    model: { name: 'claude-opus-5-6', api: 'anthropic-messages' },
    ready: giveKey,
  },
  openai: {
    url: 'https://api.openai.com/v1/',
    auth: { type: 'key' },
    model: { name: 'gpt-6.3-astra', api: 'openai-responses' },
    ready: giveKey,
  },
} as const satisfies Record<
  string,
  Pick<AgentEndpoint, 'url' | 'auth'> & {
    model: EndpointModel;
    ready: (endpoint: string, model: string) => string;
  }
>;
export type Provider = keyof typeof PROVIDERS;
export const DEFAULT_PROVIDER: Provider = 'ollama';

/**
 * The text of the desk's `manifest` with the agent `name` in its `apps`, with what the other apps share
 * and mark for agents, and with the endpoint of `provider`, unless the desk has it, in
 * `agents.endpoints`. `program` is what the entry says of the agent's program, and `start` how to start
 * it, for the notes. Throws if the desk would not open.
 */
export async function withAgent(
  manifest: string,
  name: string,
  provider: Provider,
  program: object,
  start: string,
) {
  const { text, desk, id } = readDesk(manifest);
  const model = withModel(text, desk, provider);
  const entry = await agentEntry(name, appsOf(desk));
  const agent = { ...entry.agent, endpoints: [model.id] };
  const changed = listed(model.text, desk, 'apps', { ...entry, ...program, agent });
  await checkOpens(manifest, changed, `with the agent ${name}`);
  const notes = [...signAgain(manifest), ...model.notes, start, ...readsNothing(entry)];
  return { text: changed, id, title: entry.title, notes };
}

/**
 * The manifest's `text`, which holds `desk`, with the endpoint of `provider` and the model that agents
 * ask for there, unless the desk has them. Gives the endpoint's id too, and notes on its model.
 */
function withModel(
  text: string,
  desk: Desk,
  provider: Provider,
): { text: string; id: string; notes: string[] } {
  const { url, auth, model, ready } = PROVIDERS[provider];
  const endpoints = endpointsOf(desk);
  const at = endpoints.findIndex((each) => each.kind === 'model' && each.url === url);
  const has = endpoints[at];
  const id = has?.id ?? provider;
  const { name } = has?.model ?? model;
  const note = `Its model is ${name}. ${ready(id, name)}`;
  if (has?.model !== undefined) return { text, id, notes: [note] };
  const notes = [note, ...runsOnOther(text)];
  if (has === undefined) {
    const endpoint = { id, kind: 'model', url, auth, model };
    return { text: listed(text, desk, 'agents.endpoints', endpoint), id, notes };
  }
  return { text: editedJson(text, ['agents', 'endpoints', at, 'model'], model), id, notes };
}

/** The endpoints of a desk, as its manifest has them. */
function endpointsOf({ agents }: Desk): AgentEndpoint[] {
  const endpoints = isObject(agents) ? agents['endpoints'] : undefined;
  return Array.isArray(endpoints) ? (endpoints as AgentEndpoint[]) : [];
}

/**
 * A note if the desk of the manifest `text` runs on another version of the runtime than this CLI's,
 * whose checks passed it: an older one refuses an endpoint that names its model.
 */
function runsOnOther(text: string): string[] {
  const own = ownVersion();
  const version = runtimeVersionIn(text);
  if (version === undefined || version === own) return [];
  return [
    `The desk runs on the runtime ${version}, and this CLI checked it for ${own}. If the desk does ` +
      `not open now, set its runtime.version to ${own}.`,
  ];
}
