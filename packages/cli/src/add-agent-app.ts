/**
 * `qordia add agent` without a client: an agent of the desk's own, from the templates, in a folder of
 * its own, with its entry in the manifest and the endpoint of its model.
 */
import { writeFileSync } from 'node:fs';
import { basename } from 'node:path';

import { type Added, type Desk, checkOpens, listed, newFolder, readDesk } from './adding';
import { agentEntry, appsOf, readsNothing } from './agent-entry';
import { isObject } from './files';
import { signAgain } from './sign';
import { filled, templateFolder, writeTemplate } from './templates';

/** What each template is, and how to start it. */
export const AGENT_TEMPLATES = {
  web: { is: 'a page with a chat', start: () => "Open it from the desk's launcher." },
  node: {
    is: 'a chat in the terminal, on Node.js',
    start: (name: string) => `Start it with npm start -w apps/${name}, while the desk is open.`,
  },
} as const;
export type AgentTemplate = keyof typeof AGENT_TEMPLATES;
export const DEFAULT_AGENT_TEMPLATE: AgentTemplate = 'web';

const giveKey = (endpoint: string) => `Give the desk its key: npx qordia key set ${endpoint}`;

/**
 * Who runs a new agent's model: the endpoint, the AI SDK's package for it, a model it has, and what
 * makes that ready.
 */
export const PROVIDERS = {
  ollama: {
    url: 'http://localhost:11434/v1/',
    auth: { type: 'none' },
    sdk: '@ai-sdk/openai-compatible',
    sdkVersion: '^3.0.0',
    model: 'qwen3:8b',
    ready: (_: string, model: string) => `Ollama runs it: ollama pull ${model} gets it.`,
  },
  anthropic: {
    url: 'https://api.anthropic.com/v1/',
    auth: { type: 'key', header: 'x-api-key' },
    sdk: '@ai-sdk/anthropic',
    sdkVersion: '^4.0.0',
    model: 'claude-opus-5-6',
    ready: giveKey,
  },
  openai: {
    url: 'https://api.openai.com/v1/',
    auth: { type: 'key' },
    sdk: '@ai-sdk/openai',
    sdkVersion: '^4.0.0',
    model: 'gpt-6.3-astra',
    ready: giveKey,
  },
} as const;
export type Provider = keyof typeof PROVIDERS;
export const DEFAULT_PROVIDER: Provider = 'ollama';

/**
 * Writes the agent `name` from `template` into `apps/<name>` beside the desk's manifest at
 * `manifest`, and lists it in the manifest's `apps`, with what the other apps share and mark for
 * agents, and the endpoint of `provider`, unless the desk has it, in `agents.endpoints`.
 */
export async function addAgentApp(
  name: string,
  template: AgentTemplate,
  provider: Provider,
  manifest: string,
): Promise<Added> {
  const folder = newFolder(manifest, 'apps', name, 'assistant');
  const { text, desk, id } = readDesk(manifest);
  const { url, auth, ready, ...model } = PROVIDERS[provider];
  const has = endpointsOf(desk).find((each) => each.kind === 'model' && each.url === url);
  const endpoint = has?.id ?? provider;
  const entry = await agentEntry(name, appsOf(desk));
  const page = {
    type: 'web',
    details: { url: `apps/${name}/dist/index.html` },
    window: { width: 420, height: 560 },
  };
  const added = {
    ...entry,
    ...(template === 'web' && page),
    agent: { ...entry.agent, endpoints: [endpoint] },
  };
  const withModel =
    has === undefined
      ? listed(text, desk, 'agents.endpoints', { id: provider, kind: 'model', url, auth })
      : text;
  const changed = listed(withModel, desk, 'apps', added);
  await checkOpens(manifest, changed, `with the agent ${name}`);
  const from = ['agent-common', `agent-model-${provider}`, `agent-${template}`];
  const values = {
    name,
    // Not the name alone, which may be that of a package it needs, such as `ai`.
    package: `${id}-${name}`,
    title: entry.title,
    manifest: basename(manifest),
    ...model,
  };
  writeTemplate(from.map(templateFolder), folder, filled(values));
  writeFileSync(manifest, changed);
  const notes = [
    ...signAgain(manifest),
    `Its model is ${model.model}. ${ready(endpoint, model.model)}`,
    AGENT_TEMPLATES[template].start(name),
    ...readsNothing(entry),
  ];
  return { folder, notes };
}

interface Endpoint {
  id: string;
  kind: string;
  url: string;
}

/** The endpoints of a desk, as its manifest has them. */
function endpointsOf({ agents }: Desk): Endpoint[] {
  const endpoints = isObject(agents) ? agents['endpoints'] : undefined;
  return Array.isArray(endpoints) ? (endpoints as Endpoint[]) : [];
}
