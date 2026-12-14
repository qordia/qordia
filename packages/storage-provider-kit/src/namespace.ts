import { createHash } from 'node:crypto';

import type { DocumentKind } from '@qordia/protocol';
import { Limit, documentKinds } from '@qordia/protocol/storage';

/** The user `subject` of the sign-in provider `issuer`, as the Rust stores know them. */
export function userKey(issuer: string, subject: string): string {
  const length = Buffer.alloc(8);
  // With its length, so no two pairs hash the same text.
  length.writeBigUInt64LE(BigInt(Buffer.byteLength(issuer)));
  return createHash('sha256').update(length).update(issuer).update(subject).digest('hex');
}

/** Whose documents are in a namespace: one user's, all of the team's, or those of one role in it. */
export type Owner = { readonly user: string } | { readonly role: string } | 'team';

/**
 * Where the documents of `owner` of one kind are on a desk, or where the service keeps when a user
 * was last `seen` there. It is the same text as a place of the Rust stores, so both servers can share
 * one database.
 */
export function namespace(desk: string, owner: Owner, kind: DocumentKind | 'seen'): string {
  if (owner === 'team') return `${desk}/team/${kind}`;
  const named = 'user' in owner ? `user.${owner.user}` : `team.${owner.role}`;
  return `${desk}/${named}/${kind}`;
}

/** The user and the desk whose namespace `text` is, as `namespace` has it, or `null` if no user's. */
export function userOf(text: string): { readonly desk: string; readonly user: string } | null {
  const [, desk, user] = /^(.*)\/user\.([0-9a-f]{64})\/[^/]+$/.exec(text) ?? [];
  return desk === undefined || user === undefined ? null : { desk, user };
}

/** How long the longest namespace is, for providers that size their columns. */
export const longestNamespace = Math.max(
  ...documentKinds.flatMap((kind) =>
    [{ user: userKey('', '') }, { role: 'r'.repeat(Limit.roleLength) }].map(
      (owner) => namespace('d'.repeat(Limit.deskLength), owner, kind).length,
    ),
  ),
);
