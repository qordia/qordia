import { ok } from 'node:assert/strict';
import { randomUUID } from 'node:crypto';

import type { Capabilities, DocumentPage } from '@qordia/protocol';
import {
  Limit,
  documentKinds,
  isCapabilities,
  isDocumentPage,
  isStateDocument,
} from '@qordia/protocol/storage';

import { type Answer, type Request, call, etagOf, expect, path } from './http';

/** A storage service to check, and the access tokens of two of its users. */
export interface ServiceUnderTest {
  /** Its URL, such as `https://storage.example.com`, without `/v1`. */
  readonly url: string;
  readonly token: string;
  /** Another user's token. */
  readonly otherToken: string;
  /** Tokens that it must refuse, such as expired ones or those for another service. */
  readonly badTokens?: readonly string[];
  /** A desk with roles, for a service with `teamRoles`. Neither user above has one there. */
  readonly team?: TeamUnderTest | undefined;
}

/** A desk with roles, and the access tokens of two more of its users. */
export interface TeamUnderTest {
  /** Its `platform.id`. The checks write documents of the team there, and remove them. */
  readonly desk: string;
  /** A role that it grants. */
  readonly role: string;
  /** The token of a user with that role, who may not write the team's documents. */
  readonly member: string;
  /** The token of a user without it, who may. */
  readonly admin: string;
}

/** What a check found. */
export interface Result {
  readonly name: string;
  readonly outcome: 'passed' | 'failed' | 'skipped';
  /** Why it failed. */
  readonly error?: string;
}

/** What a check has. */
export interface Context extends Required<ServiceUnderTest> {
  /** A desk of the check's own, so checks never see each other's documents. */
  readonly desk: string;
  /** Calls the service with the first user's token, unless `request` has another. */
  call(method: string, at: string, request?: Request): Promise<Answer>;
}

export type Check = (context: Context) => Promise<void>;

/** A document with a revision of the desk `conformance`. */
export const document = (value: unknown) =>
  JSON.stringify({ revision: { at: 1, by: 'conformance' }, value });

/** Creates the document at `at`, as the user of `token`, and returns its ETag. */
export async function create(
  context: Context,
  at: string,
  body = document(1),
  token = context.token,
): Promise<string> {
  const answer = await context.call('PUT', at, { token, headers: { 'if-none-match': '*' }, body });
  expect(answer, 204);
  return etagOf(answer);
}

/** The revision and value of the document in `answer`, which is all that services keep. */
export function kept(answer: Answer) {
  expect(answer, 200);
  const found: unknown = JSON.parse(answer.text);
  ok(isStateDocument(found), `${answer.text.slice(0, 200)} is no document`);
  return { revision: found.revision, value: found.value };
}

/** Orders keys as a list does. */
export const byUtf8 = (a: string, b: string) => Buffer.compare(Buffer.from(a), Buffer.from(b));

/** The page in `answer`. */
export function pageOf(answer: Answer): DocumentPage {
  expect(answer, 200);
  const page: unknown = JSON.parse(answer.text);
  ok(isDocumentPage(page), `${answer.text.slice(0, 200)} is no page`);
  return page;
}

/** Does `work` for each item, a few at a time. */
export async function each<T>(items: readonly T[], work: (item: T) => Promise<unknown>) {
  const batch = 16;
  for (let start = 0; start < items.length; start += batch) {
    await Promise.all(items.slice(start, start + batch).map(work));
  }
}

/** What the service at `url` says it can do. */
async function capabilitiesOf(url: string, token: string): Promise<Partial<Capabilities>> {
  const answer = await call(url, 'GET', 'v1/capabilities', { token });
  try {
    const found: unknown = JSON.parse(answer.text);
    return isCapabilities(found) ? found : {};
  } catch {
    // Its check of capabilities says why.
    return {};
  }
}

/** Removes the documents of both users on the desk of `context`. */
async function empty(context: Context): Promise<void> {
  const pages = Limit.documentsPerPlace / Limit.documentsPerPage + 1;
  for (const token of [context.token, context.otherToken]) {
    for (const kind of documentKinds) {
      const place = path(context.desk, 'user', kind);
      for (let page = 0; page < pages; page += 1) {
        const found = pageOf(await context.call('GET', place, { token }));
        const kept: string[] = [];
        await each(found.documents, async ({ key, etag }) => {
          const headers = { 'if-match': etag };
          const at = path(context.desk, 'user', kind, key);
          const answer = await context.call('DELETE', at, { token, headers });
          if (answer.status !== 204) kept.push(key);
        });
        // Another page would be the same, if this one stays.
        if (found.next === undefined || kept.length > 0) break;
      }
    }
  }
}

/** Checks for every service, or for one that says it can do what they need. */
export interface Group {
  readonly checks: Readonly<Record<string, Check>>;
  readonly needs?: 'live' | 'teamRoles';
}

/**
 * Runs the checks of `groups` on `service`, each on a desk of its own, and removes what they wrote.
 */
export async function run(service: ServiceUnderTest, groups: readonly Group[]): Promise<Result[]> {
  const { token, otherToken, badTokens = [], team } = service;
  const url = service.url.replace(/(?<!\/)\/+$/, '');
  const can = await capabilitiesOf(url, token);
  const all = groups.flatMap(({ checks, needs }) =>
    Object.entries(checks).map(([name, check]) => {
      return { name, check, due: needs === undefined || can[needs] === true };
    }),
  );
  const results: Result[] = [];
  const run = randomUUID();
  for (const [index, { name, check, due }] of all.entries()) {
    if (!due) {
      results.push({ name, outcome: 'skipped' });
      continue;
    }
    const context: Context = {
      url,
      token,
      otherToken,
      badTokens,
      team,
      desk: `conformance-${run}-${String(index)}`,
      call: (method, at, request = {}) => call(url, method, at, { token, ...request }),
    };
    try {
      await check(context);
      results.push({ name, outcome: 'passed' });
    } catch (error) {
      results.push({ name, outcome: 'failed', error: String(error) });
    } finally {
      await empty(context).catch(() => undefined);
    }
  }
  return results;
}
