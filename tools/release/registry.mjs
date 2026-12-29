// `node tools/release/registry.mjs [--dry-run]`: lists this commit's version of @qordia/mcp-server
// in the MCP Registry (https://registry.modelcontextprotocol.io), once npm serves it, unless it is
// listed already, so that a failed run is run again. The registry takes the identity of the GitHub
// workflow that runs this, which needs `id-token: write`, and no key. `--dry-run`, as a pull
// request's run does, only has the registry check the listing.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const REGISTRY = 'https://registry.modelcontextprotocol.io';
const PACKAGE = 'packages/mcp-server/package.json';

/**
 * @typedef {object} McpPackage What a listing takes from the package's `package.json`.
 * @property {string} name
 * @property {string} mcpName The listing's name, which the registry checks that npm has too.
 * @property {string} version
 * @property {string} homepage
 * @property {{ directory: string }} repository
 */

/**
 * The listing of the package, as the registry's `server.json`.
 * @param {McpPackage} npm
 */
export function listing({ name, mcpName, version, homepage, repository }) {
  return {
    $schema: 'https://static.modelcontextprotocol.io/schemas/2025-12-11/server.schema.json',
    name: mcpName,
    title: 'Qordia desk',
    // At most 100 characters.
    description:
      'Let Claude, VS Code or Cursor work on your Qordia desk: its apps and shared data.',
    version,
    websiteUrl: homepage,
    icons: [{ src: 'https://qordia.app/icon.svg', mimeType: 'image/svg+xml', sizes: ['any'] }],
    repository: {
      url: 'https://github.com/qordia/qordia',
      source: 'github',
      subfolder: repository.directory,
    },
    packages: [
      {
        registryType: 'npm',
        identifier: name,
        version,
        runtimeHint: 'npx',
        transport: { type: 'stdio' },
        packageArguments: [
          {
            type: 'named',
            name: '--app',
            description:
              "The id of the agent in the desk's qordia.json. `npx qordia add agent claude --client " +
              "other`, in the desk's folder, adds one called claude.",
            placeholder: 'claude',
            isRequired: true,
          },
          {
            type: 'named',
            name: '--desk',
            description: "The desk's platform.id, if more than one desk has the agent.",
            placeholder: 'my-desk',
          },
        ],
      },
    ],
  };
}

/**
 * Lists the package, or if `dry` only has the registry check the listing.
 * @param {boolean} dry
 */
export async function list(dry) {
  /** @type {unknown} */
  const npm = JSON.parse(readFileSync(PACKAGE, 'utf8'));
  const server = listing(/** @type {McpPackage} */ (npm));
  const what = `${server.name} ${server.version}`;
  const checked = await ask('/v0.1/validate', server);
  if (checked['valid'] !== true) {
    throw new Error(`the registry refuses the listing: ${JSON.stringify(checked['issues'])}`);
  }
  if (dry) {
    console.log(`The registry would take ${what}`);
    return;
  }
  const path = `${encodeURIComponent(server.name)}/versions/${encodeURIComponent(server.version)}`;
  const held = await fetch(`${REGISTRY}/v0.1/servers/${path}`);
  if (held.ok) {
    console.log(`${what} is in the registry already`);
    return;
  }
  if (held.status !== 404) throw new Error(`${held.url}: ${String(held.status)}`);
  const signedIn = await ask('/v0.1/auth/github-oidc', { oidc_token: await identity() });
  await ask('/v0.1/publish', server, String(signedIn['registry_token']));
  console.log(`Listed ${what}`);
}

/** The token by which GitHub tells the registry which workflow this is. */
async function identity() {
  const url = process.env['ACTIONS_ID_TOKEN_REQUEST_URL'];
  const token = process.env['ACTIONS_ID_TOKEN_REQUEST_TOKEN'];
  if (url === undefined || token === undefined) {
    throw new Error('GitHub gives this run no identity: it needs a workflow with id-token: write');
  }
  const response = await fetch(`${url}&audience=${encodeURIComponent(REGISTRY)}`, {
    headers: { authorization: `bearer ${token}` },
  });
  return String((await answer(response))['value']);
}

/**
 * What the registry answers to `body` at `path`.
 * @param {string} path
 * @param {object} body
 * @param {string} [token]
 */
async function ask(path, body, token) {
  const response = await fetch(`${REGISTRY}${path}`, {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      ...(token !== undefined && { authorization: `Bearer ${token}` }),
    },
    body: JSON.stringify(body),
  });
  return answer(response);
}

/** @param {Response} response */
async function answer(response) {
  if (!response.ok) {
    throw new Error(`${response.url}: ${String(response.status)} ${await response.text()}`);
  }
  /** @type {unknown} */
  const parsed = await response.json();
  return /** @type {Record<string, unknown>} */ (parsed);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [flag, ...rest] = process.argv.slice(2);
  if (rest.length > 0 || (flag !== undefined && flag !== '--dry-run')) {
    console.error('Usage: node tools/release/registry.mjs [--dry-run]');
    process.exit(2);
  }
  await list(flag === '--dry-run');
}
