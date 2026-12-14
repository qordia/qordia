// When each user last used each desk, which `qordia-storage-server prune` goes by.
import type { StateDocument } from '@qordia/protocol';
import { type StorageProvider, namespace } from '@qordia/storage-provider-kit';

/** A day, in ms: how exactly the service knows when a user was last there. */
export const DAY = 24 * 60 * 60_000;

/** The key of the one document where a user of a desk was last seen. Its revision has the time. */
export const KEY = 'seen';

/** How many users of desks a server remembers, so that it reads the database less often. */
const USERS = 10_000;

/** The document of when a user was last seen on a desk. */
export interface Sighting {
  /** When that was, in ms since 1970, or `null` if the document is from before a backup. */
  readonly at: number | null;
  readonly etag: string;
}

/**
 * What `provider` has in `place`, the namespace of a user on a desk for this. A backup brings back old
 * times, which its documents then have under another name of the service than its `id`.
 */
export async function lastSeen(
  provider: StorageProvider,
  place: string,
  id: string,
): Promise<Sighting | null> {
  const stored = await provider.get(place, KEY);
  if (stored === null) return null;
  const { revision, value } = JSON.parse(stored.document) as StateDocument;
  return { at: value === id ? revision.at : null, etag: stored.etag };
}

/**
 * Keeps in `place` that the user was there at `now`, over the `last` time. If another server does so
 * meanwhile, that one's stays.
 */
export async function markSeen(
  provider: StorageProvider,
  place: string,
  id: string,
  now: number,
  last: Sighting | null,
): Promise<void> {
  const document: StateDocument = { revision: { at: now, by: 'service' }, value: id };
  await provider.put(place, KEY, JSON.stringify(document), last?.etag ?? null);
}

/** Keeps in a provider when each user last used each desk, for `prune`. It writes once a day. */
export class Seen {
  readonly #provider: StorageProvider;
  readonly #log: (line: string) => void;
  /** When this server last looked, by the place. */
  readonly #looked = new Map<string, number>();

  constructor(provider: StorageProvider, log: (line: string) => void) {
    this.#provider = provider;
    this.#log = log;
  }

  /** `user` uses `desk` now. A failure is for the log alone. */
  async note(desk: string, user: string): Promise<void> {
    const place = namespace(desk, { user }, 'seen');
    const now = Date.now();
    if (now - (this.#looked.get(place) ?? 0) < DAY) return;
    if (this.#looked.size >= USERS) this.#looked.clear();
    // Before it looks, so that of requests at once only one does.
    this.#looked.set(place, now);
    try {
      const id = await this.#provider.id();
      const last = await lastSeen(this.#provider, place, id);
      if (now - (last?.at ?? 0) >= DAY) await markSeen(this.#provider, place, id, now, last);
    } catch (error) {
      this.#looked.delete(place);
      this.#log(`cannot keep when a user was last seen: ${String(error)}`);
    }
  }
}
