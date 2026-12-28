/**
 * `qordia add agent` without a client: an agent of the desk's own, from the templates, in a folder of
 * its own, with its entry in the manifest and the endpoint of its model.
 */
import { writeFileSync } from 'node:fs';
import { basename } from 'node:path';

import { type Added, newFolder } from './adding';
import { type Provider, withAgent } from './model-endpoint';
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

/** The AI SDK's package for each provider, which a new agent's code uses. */
const SDKS: Record<Provider, { sdk: string; sdkVersion: string }> = {
  ollama: { sdk: '@ai-sdk/openai-compatible', sdkVersion: '^3.0.0' },
  anthropic: { sdk: '@ai-sdk/anthropic', sdkVersion: '^4.0.0' },
  openai: { sdk: '@ai-sdk/openai', sdkVersion: '^4.0.0' },
};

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
  const page = {
    type: 'web',
    details: { url: `apps/${name}/dist/index.html` },
    window: { width: 420, height: 560 },
  };
  const program = template === 'web' ? page : {};
  const start = AGENT_TEMPLATES[template].start(name);
  const { text, id, title, notes } = await withAgent(manifest, name, provider, program, start);
  const from = ['agent-common', `agent-model-${provider}`, `agent-${template}`];
  const values = {
    name,
    // Not the name alone, which may be that of a package it needs, such as `ai`.
    package: `${id}-${name}`,
    title,
    manifest: basename(manifest),
    ...SDKS[provider],
  };
  writeTemplate(from.map(templateFolder), folder, filled(values));
  writeFileSync(manifest, text);
  return { folder, notes };
}
