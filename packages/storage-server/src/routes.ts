import type { IncomingMessage, ServerResponse } from 'node:http';

import { Limit } from '@qordia/protocol/storage';
import type { Location, StorageProvider } from '@qordia/storage-provider-kit';

import type { Who } from './access';
import { type DeskRoles, type Member, memberOf } from './desks';
import type { Streams } from './events';
import { type Place, getFirst, listFirst, placeOf, readsOf, writesOf } from './places';
import { Refusal, json, notFound } from './refusal';
import { deskOf, documentOf, expected, ifMatch, keyOf } from './rules';
import type { Seen } from './seen';

/** How long a provider may take to answer, in ms. */
const PATIENCE = 30_000;

/** What requests are answered with. */
export interface Service {
  readonly provider: StorageProvider;
  /** The roles of each desk, by its id. */
  readonly desks: ReadonlyMap<string, DeskRoles>;
  readonly streams: Streams;
  readonly seen: Seen;
}

/** A request to a place, by a user. */
interface Asked {
  readonly service: Service;
  readonly who: Who;
  readonly desk: string;
  readonly member: Member;
  readonly place: Place;
  readonly request: IncomingMessage;
  readonly response: ServerResponse;
}

const quoted = (etag: string) => `"${etag}"`;
const stale = () => new Refusal(412, 'conflict', 'the document has changed since it was read');

/** What `work` gives, or 503 if the provider takes too long. */
async function within<T>(work: Promise<T>): Promise<T> {
  let timer: NodeJS.Timeout | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => {
      reject(new Refusal(503, 'timeout', 'the database takes too long'));
    }, PATIENCE);
  });
  try {
    return await Promise.race([work, late]);
  } finally {
    clearTimeout(timer);
  }
}

function only(request: IncomingMessage, method: string): void {
  if (request.method !== method) throw new Refusal(405, 'invalid_input', 'no such method here');
}

/** Answers the request of `who` for the path `parts`, below `/`. */
export async function route(
  service: Service,
  who: Who,
  url: URL,
  request: IncomingMessage,
  response: ServerResponse,
): Promise<void> {
  const parts = url.pathname.split('/').slice(1);
  const [v1, desk, scope, kind, key] = parts;
  if (v1 === 'v1' && parts.length === 2 && desk === 'capabilities') {
    only(request, 'GET');
    const id = await within(service.provider.id());
    json(response, 200, { id, live: true, teamRoles: service.desks.size > 0 });
    return;
  }
  if (v1 !== 'v1' || parts.length < 3 || parts.length > 5)
    throw notFound('there is no such endpoint');
  if (parts.length === 3 && scope === 'events') {
    only(request, 'GET');
    service.streams.open(who, deskOf(desk), response);
    return;
  }
  const named = deskOf(desk);
  const asked = {
    service,
    who,
    desk: named,
    member: memberOf(service.desks.get(named), who.claims),
    place: placeOf(scope, kind, url.searchParams.get('role')),
    request,
    response,
  };
  if (parts.length === 4) {
    only(request, 'GET');
    await list(asked, url.searchParams.get('after'));
    return;
  }
  await document(asked, keyOf('the key', key));
}

async function list({ service, who, desk, member, place, response }: Asked, after: string | null) {
  const from = after === null ? null : keyOf('`after`', after);
  const rows = Limit.documentsPerPage + 1;
  const namespaces = readsOf(who, desk, member, place);
  // A desk lists the user's documents each time it syncs. The answer does not wait for this.
  if (place.scope === 'user') void service.seen.note(desk, who.user);
  const entries = await within(listFirst(service.provider, namespaces, from, rows));
  const page = entries.slice(0, Limit.documentsPerPage);
  const next = entries.length > page.length ? { next: page.at(-1)?.key } : {};
  const documents = page.map(({ key, etag }) => ({ key, etag: quoted(etag) }));
  json(response, 200, { documents, ...next });
}

async function document(asked: Asked, key: string) {
  const { service, who, desk, member, place, request, response } = asked;
  const { provider, streams } = service;
  if (request.method === 'GET') {
    const namespaces = readsOf(who, desk, member, place);
    const stored = await within(getFirst(provider, namespaces, key));
    if (stored === null) throw notFound();
    response.writeHead(200, { 'content-type': 'application/json', etag: quoted(stored.etag) });
    response.end(stored.document);
    return;
  }
  if (request.method !== 'PUT' && request.method !== 'DELETE') {
    throw new Refusal(405, 'invalid_input', 'no such method here');
  }
  const at = { namespace: writesOf(who, desk, member, place), key };
  const headers: Record<string, string> = {};
  if (request.method === 'PUT') {
    headers['etag'] = quoted(await write(provider, request, at));
  } else {
    await remove(provider, request, at);
  }
  response.writeHead(204, headers).end();
  const { scope, kind } = place;
  streams.changed(scope === 'team' ? null : who.user, desk, { scope, kind });
}

/** Writes the document of `request`, and returns its ETag. */
async function write(
  provider: StorageProvider,
  request: IncomingMessage,
  { namespace, key }: Location,
): Promise<string> {
  const known = expected(request);
  const text = await documentOf(request);
  if (known === null) {
    const all = await within(provider.list(namespace, null, Limit.documentsPerPlace));
    if (all.length >= Limit.documentsPerPlace) {
      throw new Refusal(413, 'limit_exceeded', 'the place has as many documents as it may');
    }
  }
  const put = await within(provider.put(namespace, key, text, known));
  if (put === 'conflict') throw stale();
  return put.etag;
}

async function remove(
  provider: StorageProvider,
  request: IncomingMessage,
  { namespace, key }: Location,
): Promise<void> {
  const deleted = await within(provider.delete(namespace, key, ifMatch(request)));
  if (deleted === 'conflict') throw stale();
}
