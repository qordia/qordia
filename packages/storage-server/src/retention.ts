// `qordia-storage-server prune` and `erase`: deleting what users left. See
// docs/storage-operations.md.
import { Limit } from '@qordia/protocol/storage';
import { type StorageProvider, namespace, userKey, userOf } from '@qordia/storage-provider-kit';

import { DAY, KEY, lastSeen, markSeen } from './seen';

/** How often `erase` looks for documents, the last time to see that there are none. */
const PASSES = 4;

/** How much was deleted. */
export interface Deleted {
  readonly documents: number;
  /** Users of desks: one who used two counts twice. */
  readonly users: number;
}

/** A user of a desk, and the namespaces that have their documents, but for `seen`. */
interface Kept {
  readonly user: string;
  readonly places: Set<string>;
}

/** The users of desks that `provider` has anything of, by the namespace of when they were `seen`. */
async function users(provider: StorageProvider): Promise<Map<string, Kept>> {
  const found = new Map<string, Kept>();
  let cursor: string | null = null;
  // Each page moves on, as `checkProvider` checks.
  do {
    const page: Awaited<ReturnType<StorageProvider['scan']>> = await provider.scan(
      cursor,
      Limit.documentsPerPage,
    );
    for (const { namespace: place } of page.found) {
      const whose = userOf(place);
      if (whose === null) continue;
      const { desk, user } = whose;
      const seen = namespace(desk, { user }, 'seen');
      const kept = found.get(seen) ?? { user, places: new Set() };
      if (place !== seen) kept.places.add(place);
      found.set(seen, kept);
    }
    cursor = page.cursor;
  } while (cursor !== null);
  return found;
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
  const deleted = { documents: 0, users: 0 };
  for (const [seen, { places }] of await users(provider)) {
    const last = await lastSeen(provider, seen, id);
    if (last?.at == null) {
      await markSeen(provider, seen, id, now, last);
      continue;
    }
    if (now - last.at < days * DAY) continue;
    // First, as this fails for a user who is back by now.
    if ((await provider.delete(seen, KEY, last.etag)) !== 'deleted') continue;
    deleted.documents += await empty(provider, places);
    deleted.users += 1;
  }
  return deleted;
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
  const key = userKey(issuer, subject);
  const desks = new Set<string>();
  let documents = 0;
  for (let pass = 0; pass < PASSES; pass += 1) {
    const theirs = [...(await users(provider))].filter(([, { user }]) => user === key);
    if (theirs.length === 0) return { documents, users: desks.size };
    for (const [seen, { places }] of theirs) {
      documents += await empty(provider, places);
      await empty(provider, [seen]);
      desks.add(seen);
    }
  }
  throw new Error('the user still writes documents: disable their account, then run this again');
}
