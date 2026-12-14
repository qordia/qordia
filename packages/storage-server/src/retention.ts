// `qordia-storage-server prune` and `erase`: deleting what users left. See
// docs/storage-operations.md.
import { Limit } from '@qordia/protocol/storage';
import { type StorageProvider, userKey } from '@qordia/storage-provider-kit';

import { DAY, KEY, lastSeen, markSeen } from './seen';

/** The namespace of a user's documents on a desk: `<desk>/user.<key>/<kind>`, as `namespace` has it. */
const OWNED = /^(.*\/user\.([0-9a-f]{64}))\/[^/]+$/;

/** How often `erase` looks for documents, the last time to see that there are none. */
const PASSES = 4;

/** How much was deleted. */
export interface Deleted {
  readonly documents: number;
  /** Users of desks: one who used two counts twice. */
  readonly users: number;
}

/** The namespaces that `provider` has of users, by the start that those of one user on a desk share. */
async function namespacesByUser(provider: StorageProvider): Promise<Map<string, Set<string>>> {
  const users = new Map<string, Set<string>>();
  let cursor: string | null = null;
  // Each page moves on, as `checkProvider` checks.
  do {
    const page: Awaited<ReturnType<StorageProvider['scan']>> = await provider.scan(
      cursor,
      Limit.documentsPerPage,
    );
    for (const { namespace } of page.found) {
      const user = OWNED.exec(namespace)?.[1];
      if (user === undefined) continue;
      users.set(user, (users.get(user) ?? new Set()).add(namespace));
    }
    cursor = page.cursor;
  } while (cursor !== null);
  return users;
}

/** Deletes the documents in `places`, but any that change meanwhile, and returns how many. */
async function empty(provider: StorageProvider, places: Iterable<string>): Promise<number> {
  let deleted = 0;
  for (const place of places) {
    for (const { key, etag } of await provider.list(place, null, Limit.documentsPerPlace)) {
      if ((await provider.delete(place, key, etag)) === 'deleted') deleted += 1;
    }
  }
  return deleted;
}

/**
 * Deletes from `provider` the documents of each user of a desk whom the service has not seen there
 * for `days` days. For one it has never seen, as from before it kept that, the days start now. So they
 * do for what a run that is cut short leaves of a user.
 */
export async function prune(provider: StorageProvider, days: number): Promise<Deleted> {
  const [now, id] = [Date.now(), await provider.id()];
  let [documents, users] = [0, 0];
  for (const [user, places] of await namespacesByUser(provider)) {
    const seen = `${user}/seen`;
    const last = await lastSeen(provider, seen, id);
    if (last?.at == null) {
      await markSeen(provider, seen, id, now, last);
      continue;
    }
    if (now - last.at < days * DAY) continue;
    // First, as this fails for a user who is back by now.
    if ((await provider.delete(seen, KEY, last.etag)) !== 'deleted') continue;
    places.delete(seen);
    documents += await empty(provider, places);
    users += 1;
  }
  return { documents, users };
}

/**
 * Deletes from `provider` all the documents of the user `subject` of the sign-in provider `issuer`. It
 * fails if a desk of theirs goes on writing.
 */
export async function erase(
  provider: StorageProvider,
  issuer: string,
  subject: string,
): Promise<Deleted> {
  const theirs = `/user.${userKey(issuer, subject)}`;
  const users = new Set<string>();
  let documents = 0;
  for (let pass = 0; pass < PASSES; pass += 1) {
    const found = [...(await namespacesByUser(provider))].filter(([user]) => user.endsWith(theirs));
    if (found.length === 0) return { documents, users: users.size };
    for (const [user, places] of found) {
      const seen = `${user}/seen`;
      places.delete(seen);
      documents += await empty(provider, places);
      await empty(provider, [seen]);
      users.add(user);
    }
  }
  throw new Error('the user still writes documents: disable their account, then run this again');
}
