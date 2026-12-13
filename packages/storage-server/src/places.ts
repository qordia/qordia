import type { DocumentKind, DocumentScope } from '@qordia/protocol';
import { isDocumentKind, isDocumentScope } from '@qordia/protocol/storage';
import { type Entry, type StorageProvider, byUtf8, namespace } from '@qordia/storage-provider-kit';

import type { Who } from './access';
import type { Member } from './desks';
import { Refusal } from './refusal';
import { isRole } from './rules';

/** What the protocol calls the role that everyone has. */
export const EVERYONE = '*';

/** A place as a request names it. */
export interface Place {
  readonly scope: DocumentScope;
  readonly kind: DocumentKind;
  /** The role whose documents it has, `*` for those of everyone, or `null` for all the user sees. */
  readonly role: string | null;
}

/** The place that a request names. */
export function placeOf(scope: unknown, kind: unknown, role: string | null): Place {
  const known = role === null || (scope === 'team' && (role === EVERYONE || isRole(role)));
  if (!isDocumentScope(scope) || !isDocumentKind(kind) || !known) {
    throw new Refusal(400, 'invalid_input', 'there is no such place');
  }
  return { scope, kind, role };
}

const otherRole = () =>
  new Refusal(
    403,
    'permission_denied',
    'the documents are for a role that the user does not have on this desk',
  );

/**
 * Where `who` finds the documents of `place` on `desk`, best first: where two namespaces have the
 * same key, the user sees the first one's.
 */
export function readsOf(
  who: Who,
  desk: string,
  member: Member,
  { scope, kind, role }: Place,
): readonly string[] {
  if (scope === 'user') return [namespace(desk, { user: who.user }, kind)];
  const everyone = namespace(desk, 'team', kind);
  const own = (name: string) => namespace(desk, { role: name }, kind);
  if (role === null) return [...member.roles.map(own), everyone];
  if (role === EVERYONE) return [everyone];
  if (!member.roles.includes(role) && !member.manages?.includes(role)) throw otherRole();
  return [own(role)];
}

/** Where `who` changes the documents of `place` on `desk`. */
export function writesOf(
  who: Who,
  desk: string,
  member: Member,
  { scope, kind, role }: Place,
): string {
  if (scope === 'user') return namespace(desk, { user: who.user }, kind);
  if (member.manages === null) {
    throw new Refusal(403, 'permission_denied', "the team's documents are read-only");
  }
  if (role === null || role === EVERYONE) return namespace(desk, 'team', kind);
  if (!member.manages.includes(role)) throw otherRole();
  return namespace(desk, { role }, kind);
}

/** The document at `key` in the first of `namespaces` that has one. */
export async function getFirst(
  provider: StorageProvider,
  namespaces: readonly string[],
  key: string,
): ReturnType<StorageProvider['get']> {
  const found = await Promise.all(namespaces.map((at) => provider.get(at, key)));
  return found.find((stored) => stored !== null) ?? null;
}

/**
 * The first `limit` keys after `after` in any of `namespaces`, each with the ETag that `getFirst`
 * finds.
 */
export async function listFirst(
  provider: StorageProvider,
  namespaces: readonly string[],
  after: string | null,
  limit: number,
): Promise<readonly Entry[]> {
  const [first = '', ...others] = namespaces;
  if (others.length === 0) return provider.list(first, after, limit);
  const lists = await Promise.all(namespaces.map((at) => provider.list(at, after, limit)));
  const entries = new Map<string, Entry>();
  for (const entry of lists.flat()) {
    if (!entries.has(entry.key)) entries.set(entry.key, entry);
  }
  // A list that stops at `limit` has that many keys before any it leaves out, so none is missed.
  return [...entries.values()].sort((a, b) => byUtf8(a.key, b.key)).slice(0, limit);
}
