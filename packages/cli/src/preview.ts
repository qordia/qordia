/**
 * `qordia theme preview`: serves, on this computer only, a gallery of Qordia's own modules in a
 * theme, in each mode a desk shows.
 */
import { existsSync, readFileSync } from 'node:fs';
import { type IncomingMessage, type ServerResponse, createServer } from 'node:http';
import type { AddressInfo, Server as NetServer } from 'node:net';
import { basename, resolve } from 'node:path';

import { resolveFolder } from '@qordia/theme/engine';

import { type Npm, npm } from './npm';
import type { ModeVariables } from './preview/frame';
import { MODES, SCENES } from './preview/scenes';
import { issueLines, readTheme } from './theme';

/** What the command found, and once it serves the gallery, where, and how to stop it. */
export interface Preview {
  readonly text: string;
  readonly url?: string;
  close(): Promise<void>;
}

/** A page the server gives: its content type, what it holds, and how long a browser may keep it. */
interface Page {
  readonly type: string;
  readonly body: string | Buffer;
  readonly cache: string;
}

/**
 * The frames' script and the runtime it runs, which the CLI's build puts beside it. The script
 * loads the runtime from `../wasm/agent_bg.wasm`, as `@qordia/testing` does, so the server gives it
 * at `/wasm/`.
 */
const SCRIPT = new URL('./preview/page.js', import.meta.url);
const RUNTIME = new URL('./agent_bg.wasm', import.meta.url);

/** What the pages may load: only this server's files, so no script of anyone else's runs. */
const POLICY = [
  "default-src 'self'",
  "script-src 'self' 'wasm-unsafe-eval'",
  "style-src 'self' 'unsafe-inline'",
  "img-src 'self' data:",
  "frame-ancestors 'self'",
  "base-uri 'none'",
  "form-action 'none'",
].join('; ');

/**
 * Checks the theme in `folder` as `qordia theme validate` does, then serves the gallery of it on
 * 127.0.0.1 at `port`, by default one that is free. A theme that does not load is not served. A
 * folder with a `package.json` is read as npm would install it, by the files `run` says npm packs.
 */
export async function previewTheme(
  folder: string,
  { port = 0, run = npm }: { port?: number; run?: Npm } = {},
): Promise<Preview> {
  const { files, report } = await readTheme(folder, run);
  const lines = issueLines(report);
  if (report.errors.length > 0) {
    lines.push('The desk would not load the theme, so there is nothing to preview.');
    return { text: lines.join('\n'), close: () => Promise.resolve() };
  }
  const resolved = MODES.map(async ({ id, look }) => {
    const { variables } = await resolveFolder(
      folder,
      { mode: id, dark: look.dark === true },
      files,
    );
    return [id, variables] as const;
  });
  const variables: ModeVariables = Object.fromEntries(await Promise.all(resolved));
  const routes = pages(basename(resolve(folder)), variables);
  const server = createServer((request, response) => {
    respond(routes, request, response);
  });
  const url = `http://127.0.0.1:${String(await listen(server, port))}/`;
  lines.push(`Previewing the theme in ${folder} at ${url}. Press Ctrl+C to stop.`);
  const close = () =>
    new Promise<void>((done) => {
      server.closeAllConnections();
      server.close(() => {
        done();
      });
    });
  return { text: lines.join('\n'), url, close };
}

/**
 * The server's pages, by path: nothing else is served. Browsers may keep the CLI's own script and
 * runtime, which every frame loads, but not the pages of this theme, which may change by the next
 * run on the same port.
 */
function pages(name: string, variables: ModeVariables): ReadonlyMap<string, Page> {
  const html = 'text/html; charset=utf-8';
  const fresh = (path: string, type: string, body: string) =>
    [path, { type, body, cache: 'no-store' }] as const;
  const built = (path: string, type: string, at: URL) =>
    existsSync(at)
      ? [[path, { type, body: readFileSync(at), cache: 'max-age=3600' }] as const]
      : [];
  return new Map<string, Page>([
    fresh('/', html, gallery(name)),
    fresh('/frame.html', html, FRAME),
    fresh('/theme.json', 'application/json', JSON.stringify(variables)),
    ...built('/preview.js', 'text/javascript; charset=utf-8', SCRIPT),
    ...built('/wasm/agent_bg.wasm', 'application/wasm', RUNTIME),
  ]);
}

/**
 * Answers `request` from `routes`, only when it asks for the address it came to, as a page this
 * server gave does, so that no other site's page can read the server through a name it points at
 * 127.0.0.1.
 */
function respond(
  routes: ReadonlyMap<string, Page>,
  request: IncomingMessage,
  response: ServerResponse,
): void {
  const path = new URL(request.url ?? '/', 'http://localhost').pathname;
  const host = `127.0.0.1:${String(request.socket.localPort)}`;
  const found = request.headers.host === host ? routes.get(path) : undefined;
  if (request.method !== 'GET' && request.method !== 'HEAD') {
    response.writeHead(405, { allow: 'GET, HEAD' }).end();
  } else if (found === undefined) {
    response.writeHead(404).end();
  } else {
    response.writeHead(200, {
      'content-type': found.type,
      'content-security-policy': POLICY,
      'x-content-type-options': 'nosniff',
      'cache-control': found.cache,
    });
    response.end(request.method === 'HEAD' ? undefined : found.body);
  }
}

/** Has `server` listen on 127.0.0.1 at `port`, and gives the port it listens at. */
export function listen(server: NetServer, port: number): Promise<number> {
  return new Promise((done, failed) => {
    server.once('error', failed);
    server.listen(port, '127.0.0.1', () => {
      done((server.address() as AddressInfo).port);
    });
  });
}

const FRAME = `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<title>Qordia theme preview</title>
<script type="module" src="/preview.js"></script>
`;

/** The gallery of the theme `name`: a row for each scene, with a frame for each mode. */
function gallery(name: string): string {
  const head = MODES.map(({ title }) => `<th scope="col">${title}</th>`).join('');
  const rows = SCENES.map(({ id, title, width, height }) => {
    const frames = MODES.map((mode) => {
      const src = `/frame.html?scene=${id}&amp;mode=${mode.id}`;
      const label = `${title}, ${mode.title.toLowerCase()}`;
      const size = `width="${String(width)}" height="${String(height)}"`;
      return `<td><iframe src="${src}" title="${label}" ${size} loading="lazy"></iframe></td>`;
    });
    return `<tr><th scope="row">${title}</th>${frames.join('')}</tr>`;
  });
  return `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<title>${escape(name)}: Qordia theme preview</title>
<style>
  body { font: 14px/1.4 system-ui, sans-serif; margin: 24px; }
  th, td { padding: 8px; text-align: left; vertical-align: top; }
  iframe { border: 1px solid #8888; display: block; }
</style>
<h1>${escape(name)} in Qordia's modules</h1>
<p>Each module runs on a desk in your browser, with the theme's tokens in each mode. The theme's
fonts, logo, icons, sounds, splash and backdrop show only on a desk.</p>
<table>
<tr><td></td>${head}</tr>
${rows.join('\n')}
</table>
`;
}

function escape(text: string): string {
  const entities: Record<string, string> = {
    '&': '&amp;',
    '<': '&lt;',
    '>': '&gt;',
    '"': '&quot;',
  };
  return text.replace(/[&<>"]/g, (character) => entities[character] ?? character);
}
