import { readFileSync } from 'node:fs';

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { list, listing } from './registry.mjs';

type Sent = { url: string; body?: unknown; authorization: string | null };

/** The registry and GitHub, which answer each path that `answers` has, and 404 for any other. */
function fake(answers: Record<string, unknown>) {
  const sent: Sent[] = [];
  vi.stubGlobal('fetch', (url: string, { body, headers }: RequestInit = {}) => {
    const authorization = new Headers(headers).get('authorization');
    sent.push({ url, authorization, ...(body && { body: JSON.parse(body as string) as unknown }) });
    const found = Object.entries(answers).find(([path]) => url.includes(path));
    const response = Response.json(found?.[1] ?? {}, { status: found ? 200 : 404 });
    Object.defineProperty(response, 'url', { value: url });
    return Promise.resolve(response);
  });
  return sent;
}

const VALID = { '/v0.1/validate': { valid: true, issues: null } };

describe('the MCP Registry', () => {
  beforeEach(() => {
    vi.spyOn(console, 'log').mockReturnValue();
    vi.stubEnv('ACTIONS_ID_TOKEN_REQUEST_URL', 'https://github.test/token?api-version=2');
    vi.stubEnv('ACTIONS_ID_TOKEN_REQUEST_TOKEN', 'asks');
  });

  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    vi.unstubAllEnvs();
  });

  it('lists the package at its version, with the options that its program takes', () => {
    const npm = JSON.parse(readFileSync('packages/mcp-server/package.json', 'utf8')) as Parameters<
      typeof listing
    >[0];
    const { name, description, version, packages } = listing(npm);
    expect(name).toBe('io.github.qordia/mcp-server');
    expect(description.length).toBeLessThanOrEqual(100);
    expect(packages[0]).toMatchObject({ identifier: '@qordia/mcp-server', version });
    const program = readFileSync('packages/mcp-server/src/cli.ts', 'utf8');
    const listed = packages.flatMap((each) => each.packageArguments.map((option) => option.name));
    expect(new Set(listed)).toEqual(new Set(program.match(/--[a-z][a-z-]*/g)));
  });

  it('takes the listing with the identity of the workflow', async () => {
    const sent = fake({
      ...VALID,
      'https://github.test/token': { value: 'identity' },
      '/v0.1/auth/github-oidc': { registry_token: 'may-publish' },
      '/v0.1/publish': {},
    });
    await list(false);
    expect(sent.at(-3)).toMatchObject({
      url: 'https://github.test/token?api-version=2&audience=https%3A%2F%2Fregistry.modelcontextprotocol.io',
      authorization: 'bearer asks',
    });
    expect(sent.at(-2)?.body).toEqual({ oidc_token: 'identity' });
    expect(sent.at(-1)).toMatchObject({
      url: 'https://registry.modelcontextprotocol.io/v0.1/publish',
      authorization: 'Bearer may-publish',
      body: { name: 'io.github.qordia/mcp-server' },
    });
  });

  it('gets nothing but a question in a dry run, or once it has the version', async () => {
    const dry = fake(VALID);
    await list(true);
    expect(dry).toHaveLength(1);
    const again = fake({ ...VALID, '/v0.1/servers/io.github.qordia%2Fmcp-server/versions/': {} });
    await list(false);
    expect(again.some(({ url }) => url.endsWith('/publish'))).toBe(false);
  });

  it('ends the run when it refuses the listing or the workflow', async () => {
    fake({ '/v0.1/validate': { valid: false, issues: [{ path: 'description' }] } });
    await expect(list(true)).rejects.toThrow('refuses the listing: [{"path":"description"}]');
    fake({ ...VALID, 'https://github.test/token': { value: 'identity' } });
    await expect(list(false)).rejects.toThrow('/v0.1/auth/github-oidc: 404');
  });
});
