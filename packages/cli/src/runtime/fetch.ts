/**
 * Downloads for the CLI: over HTTPS through the computer's proxy, as `HTTPS_PROXY`, `HTTP_PROXY` and
 * `NO_PROXY` name it, trusting the computer's certificate authorities besides Node.js's own; over
 * HTTP only from this computer; or from a file URL. Every download has a most size, and fails when
 * nothing comes for a minute.
 */
import { readFile, stat } from 'node:fs/promises';
import http, { type IncomingMessage } from 'node:http';
import https from 'node:https';
import type { Duplex } from 'node:stream';
// Not a named import: a Node.js older than 22.15 has no getCACertificates, and would refuse to load
// the CLI at all.
import tls from 'node:tls';
import { fileURLToPath } from 'node:url';

import { loadable } from '../sign';

/** The most redirects followed: GitHub's downloads take one. */
const MOST_REDIRECTS = 5;
/** How long a download waits for a byte. */
const IDLE_MS = 60_000;
/** For each line of Node.js, its first version whose HTTPS uses the proxy and the system's certificates. */
const NODE_FLOORS: Readonly<Record<number, number>> = { 22: 21, 24: 5 };

type Answer = { readonly body: Buffer } | { readonly location: string };

/** Fails unless this Node.js uses the computer's proxy and certificates for HTTPS. */
export function checkNode(version: string = process.versions.node): void {
  const [major = 0, minor = 0] = version.split('.').map(Number);
  const floor = NODE_FLOORS[major];
  if (floor === undefined ? major > 24 : minor >= floor) return;
  throw new Error(
    `downloading needs Node.js 22.21 or later, or 24.5 or later, which go through this ` +
      `computer's proxy and trust its certificates, and this is Node.js ${version}. Install a ` +
      'newer Node.js from https://nodejs.org. For the runtime alone, @qordia/cli installed with ' +
      'its optional packages holds it',
  );
}

/** The certificate authorities HTTPS trusts: Node.js's own and the computer's. */
function trustedCertificates(): string[] {
  return [...tls.getCACertificates('default'), ...tls.getCACertificates('system')];
}

/** A download that the server answered with `status`, neither the bytes nor a redirect. */
export class Refused extends Error {
  constructor(
    url: URL,
    readonly status: number,
  ) {
    super(`${url.href} answered ${String(status)}`);
  }
}

/**
 * The bytes at `url`, at most `most` of them, asked for with `headers`, which go to `url`'s host
 * alone and not to another it redirects to. Fails when nothing comes for `idle` milliseconds.
 */
export async function download(
  url: URL,
  most: number,
  headers: Readonly<Record<string, string>> = {},
  idle = IDLE_MS,
): Promise<Buffer> {
  if (url.protocol === 'file:') return fromFile(url, most);
  let at = url;
  for (let redirects = 0; redirects <= MOST_REDIRECTS; redirects += 1) {
    const answer = await get(at, most, at.host === url.host ? headers : {}, idle);
    if ('body' in answer) return answer.body;
    const next = new URL(answer.location, at);
    if (at.protocol === 'https:' && next.protocol !== 'https:') {
      throw new Error(`${at.href} sent the download to ${next.href}, which is not HTTPS`);
    }
    at = next;
  }
  throw new Error(`${url.href} redirected more than ${String(MOST_REDIRECTS)} times`);
}

async function fromFile(url: URL, most: number): Promise<Buffer> {
  const path = fileURLToPath(url);
  if ((await stat(path)).size > most) throw tooBig(url, most);
  return readFile(path);
}

function get(
  url: URL,
  most: number,
  headers: Readonly<Record<string, string>>,
  idle: number,
): Promise<Answer> {
  // An option, as the request's `setTimeout` would not count while a proxy makes the tunnel.
  const options = { agent: agentFor(url), headers, timeout: idle };
  const client = url.protocol === 'https:' ? https : http;
  return new Promise((resolve, reject) => {
    const request = client.get(url, options, (response) => {
      answered(url, response, most).then(resolve, (error: unknown) => {
        request.destroy();
        reject(error instanceof Error ? error : new Error(String(error)));
      });
    });
    request.on('timeout', () => {
      request.destroy(new Error(`${url.host} sent nothing for ${String(idle / 1000)} s`));
    });
    request.on('error', reject);
  });
}

/** What `response` from `url` says: where to go, or at most `most` bytes. */
async function answered(url: URL, response: IncomingMessage, most: number): Promise<Answer> {
  const status = response.statusCode ?? 0;
  const { location } = response.headers;
  if (status >= 300 && status < 400 && location !== undefined) {
    response.resume();
    return { location };
  }
  if (status !== 200) {
    response.resume();
    throw new Refused(url, status);
  }
  if (Number(response.headers['content-length'] ?? 0) > most) throw tooBig(url, most);
  const chunks: Buffer[] = [];
  let size = 0;
  for await (const chunk of response) {
    const bytes = chunk as Buffer;
    size += bytes.length;
    if (size > most) throw tooBig(url, most);
    chunks.push(bytes);
  }
  return { body: Buffer.concat(chunks) };
}

let secure: https.Agent | undefined;

/**
 * How to reach `url`: HTTPS through the proxy the environment names, trusting the system's
 * certificate authorities too; HTTP only on this computer, and never through a proxy.
 */
function agentFor(url: URL): http.Agent {
  if (!loadable(url)) {
    throw new Error(`${url.href} is not HTTPS, nor HTTP on this computer, nor a file`);
  }
  if (url.protocol === 'http:') return new http.Agent();
  if (secure !== undefined) return secure;
  checkNode();
  // `proxyEnv` is newer than these typings: Node.js 22.21 and 24.5.
  const options: https.AgentOptions & { proxyEnv: NodeJS.ProcessEnv } = {
    keepAlive: true,
    proxyEnv: process.env,
    ca: trustedCertificates(),
  };
  secure = new https.Agent(options);
  closeRefusedTunnels(secure);
  return secure;
}

/**
 * Closes the connection to a proxy that refused a tunnel, such as with 407 for a missing password.
 * Node.js leaves it open, so the CLI would say why it failed and then never end: its `https`
 * leaves the socket for the request to destroy, but the agent's `createSocket` passes on only the
 * error (22.24 and 26.15).
 */
function closeRefusedTunnels(agent: https.Agent): void {
  const connect = agent.createConnection.bind(agent);
  agent.createConnection = (
    options: https.RequestOptions,
    done: (error: Error | null, socket?: Duplex) => void,
  ) =>
    connect(options, (error, socket?: Duplex) => {
      if (error !== null) socket?.destroy();
      done(error, socket);
    });
}

function tooBig(url: URL, most: number): Error {
  return new Error(`${url.href} is over ${String(most)} bytes`);
}
