/**
 * `qordia mcp`: a desk, by default the one in the folder it starts in, served to an AI coding tool
 * over MCP on standard input and output. Its tools call what the CLI's commands call, never what prints, since standard
 * output is the connection.
 */
import { existsSync, realpathSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { McpServer } from '@modelcontextprotocol/server';
import { SEARCH } from '@qordia/site/sections';
import { serveStdio } from '@modelcontextprotocol/server/stdio';
import { z } from 'zod';

import { AGENT_TEMPLATES, DEFAULT_AGENT_TEMPLATE, addAgentApp } from './add-agent-app';
import { addExtension } from './add-extension';
import { addApp, addModule } from './add-web';
import type { Added } from './adding';
import { DEFAULT_FRAMEWORK, FRAMEWORKS } from './create';
import { deskFile } from './desk';
import { type Docs, loadDocs, readSchema, schemaNames } from './docs';
import { isInside } from './files';
import { DEFAULT_PROVIDER, PROVIDERS, type Provider } from './model-endpoint';
import { ownVersion } from './own';
import { validation } from './validate';

/** The most characters of a search, and of a docs address. */
const MOST_QUERY = 256;
const MOST_URL = 2048;

const INSTRUCTIONS =
  "Tools for the Qordia desk in this folder: check its manifest as the runtime does, read Qordia's " +
  'schemas and docs of this version, and add an app, an agent, a module or an extension from the ' +
  'templates. ' +
  'Run validate after every change to a manifest.';

const READ_ONLY = { readOnlyHint: true, idempotentHint: true, openWorldHint: false } as const;

/** Serves the desk in the folder `root` over standard input and output. */
export function serveDesk(root: string): void {
  let docs: Docs | undefined;
  const loaded = () => (docs ??= loadDocs());
  serveStdio(() => deskServer(root, loaded));
}

/** The server of the desk in `root`, whose tools read the docs `docs` gives. */
export function deskServer(root: string, docs: () => Docs): McpServer {
  const server = new McpServer(
    { name: 'qordia', version: ownVersion() },
    { instructions: INSTRUCTIONS },
  );
  validateTool(server, root);
  schemaTool(server);
  searchTool(server, docs);
  readTool(server, docs);
  addTool(server, root);
  return server;
}

/**
 * `given`, a path in the desk's folder `root`, made absolute. Refuses a path outside it, and one
 * that a link in it leads out of.
 */
export function inDesk(root: string, given: string): string {
  const path = resolve(root, given);
  const linkedOut = existsSync(path) && !isInside(realpathSync(root), realpathSync(path));
  if (!isInside(root, path) || linkedOut) {
    throw new Error(`${given} is outside the desk's folder, ${root}, the only one this works in`);
  }
  return path;
}

/** A tool's answer: `text`. */
function told(text: string) {
  return { content: [{ type: 'text' as const, text }] };
}

/** A tool's answer: `text`, and what it means as data. */
function answer<T extends Record<string, unknown>>(text: string, structuredContent: T) {
  return { ...told(text), structuredContent };
}

function validateTool(server: McpServer, root: string): void {
  const config = {
    title: 'Check the desk',
    description:
      "Checks the desk's manifest, qordia.json, and the manifests of the modules in its folders, as " +
      'the runtime does, or with policy, a file of machine policy instead. Each problem names its ' +
      'file, line and column, its fix and its docs. The text is what `qordia validate` prints.',
    inputSchema: z.object({
      manifest: z.string().default('qordia.json').describe("The desk's manifest"),
      policy: z.string().optional().describe('A file of machine policy, such as policy.json'),
    }),
    outputSchema: z.object({
      ok: z.boolean(),
      problems: z.array(z.string()).describe('Each problem, a paragraph for each file'),
      settings: z.array(z.string()).describe('What each setting of the policy does'),
    }),
    annotations: READ_ONLY,
  };
  server.registerTool('validate', config, async ({ manifest, policy }) => {
    const { ok, problems, settings, text } = await validation({
      manifest: inDesk(root, manifest),
      policy: policy === undefined ? undefined : inDesk(root, policy),
    });
    return answer(text, { ok, problems, settings });
  });
}

function schemaTool(server: McpServer): void {
  const [first, ...rest] = schemaNames();
  if (first === undefined) throw new Error('this qordia CLI has no schemas: install it again');
  const config = {
    title: 'A schema',
    description:
      'The JSON Schema of a file of Qordia: platform-manifest.v1 for qordia.json, ' +
      'module-manifest.v1 for qordia-module.json, policy.v1 for machine policy, theme.v1 for a ' +
      "theme's qordia-theme.json, and the others by name.",
    inputSchema: z.object({ name: z.enum([first, ...rest]) }),
    annotations: READ_ONLY,
  };
  server.registerTool('schema', config, ({ name }) => told(readSchema(name)));
}

function searchTool(server: McpServer, docs: () => Docs): void {
  const hit = z.object({
    title: z.string(),
    page: z.string().describe('The page, and the sections the section is in'),
    url: z.string(),
    text: z.string().describe("The section's Markdown, its start if it is long"),
  });
  const config = {
    title: 'Search the docs',
    description:
      "Searches Qordia's docs of this version, as qordia.app's search does, and gives the " +
      `${String(SEARCH.hits)} sections that fit best. read_doc gives the whole page of one.`,
    inputSchema: z.object({ query: z.string().min(1).max(MOST_QUERY) }),
    outputSchema: z.object({ results: z.array(hit) }),
    annotations: READ_ONLY,
  };
  server.registerTool('search_docs', config, ({ query }) => {
    const results = docs().search(query);
    return answer(JSON.stringify(results), { results });
  });
}

function readTool(server: McpServer, docs: () => Docs): void {
  const config = {
    title: 'Read a page of the docs',
    description:
      "The Markdown of a page of Qordia's docs of this version, by its address, such as " +
      'https://qordia.app/docs/manifest#apps or /docs/manifest: the addresses search_docs, ' +
      'validate and https://qordia.app/llms.txt give.',
    inputSchema: z.object({ url: z.string().min(1).max(MOST_URL) }),
    annotations: READ_ONLY,
  };
  server.registerTool('read_doc', config, ({ url }) => told(docs().read(url)));
}

const PART = z.object({
  kind: z.enum(['app', 'agent', 'module', 'extension']),
  name: z.string().describe('Its id and folder: lowercase letters, digits and hyphens'),
  template: z
    .enum(Object.keys({ ...FRAMEWORKS, ...AGENT_TEMPLATES }) as [string, ...string[]])
    .optional()
    .describe(
      `An app's framework: ${Object.keys(FRAMEWORKS).join(', ')}, ${DEFAULT_FRAMEWORK} if none. Or ` +
        `what an agent is, a web page or a node program: ${DEFAULT_AGENT_TEMPLATE} if none`,
    ),
  provider: z
    .enum(Object.keys(PROVIDERS) as [Provider, ...Provider[]])
    .optional()
    .describe(`Who runs an agent's model: ${DEFAULT_PROVIDER} if none`),
});

function addTool(server: McpServer, root: string): void {
  const config = {
    title: 'Add to the desk',
    description:
      "Writes a new app, agent, module or extension into a new folder of the desk, from Qordia's " +
      'templates, and lists it in qordia.json, as `qordia add` does. It never writes over a file, ' +
      'and installs nothing: run npm install after it. Extensions are in Node.js.',
    inputSchema: PART,
    outputSchema: z.object({ folder: z.string(), notes: z.array(z.string()) }),
    annotations: {
      readOnlyHint: false,
      destructiveHint: false,
      idempotentHint: false,
      openWorldHint: false,
    },
  };
  server.registerTool('add', config, async (part) => {
    const { kind, name } = part;
    const { manifest } = deskFile(join(root, 'qordia.json'));
    const added = await addPart(part, manifest);
    const notes = [...added.notes, "Run npm install in the desk's folder: this installed nothing."];
    return answer([`Added the ${kind} ${name} in ${added.folder}.`, ...notes].join('\n'), {
      folder: added.folder,
      notes,
    });
  });
}

/** Adds the part to the desk of `manifest`, as `qordia add` does. */
async function addPart(
  { kind, name, template, provider }: z.infer<typeof PART>,
  manifest: string,
): Promise<Added> {
  if (provider !== undefined && kind !== 'agent') throw new Error(`no ${kind} has a provider`);
  if (kind === 'app') {
    return addApp(name, templateOf(kind, template, FRAMEWORKS, DEFAULT_FRAMEWORK), manifest);
  }
  if (kind === 'agent') {
    const picked = templateOf(kind, template, AGENT_TEMPLATES, DEFAULT_AGENT_TEMPLATE);
    return addAgentApp(name, picked, provider ?? DEFAULT_PROVIDER, manifest);
  }
  if (template !== undefined) throw new Error(`a ${kind} takes no template`);
  return kind === 'module' ? addModule(name, manifest) : addExtension(name, 'node', manifest);
}

/** The template `given` for a part of `kind`, one of `templates`, or `usual` if none is. */
function templateOf<T extends string>(
  kind: string,
  given: string | undefined,
  templates: Readonly<Record<T, unknown>>,
  usual: T,
): T {
  if (given === undefined) return usual;
  if (given in templates) return given as T;
  throw new Error(`an ${kind}'s template is one of ${Object.keys(templates).join(', ')}`);
}
