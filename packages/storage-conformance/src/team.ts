import { deepEqual, equal, ok } from 'node:assert/strict';
import { randomUUID } from 'node:crypto';

import { Limit, toSegment } from '@qordia/protocol/storage';

import { type Answer, etagOf, expect, path } from './http';
import {
  type Check,
  type Context,
  type TeamUnderTest,
  byUtf8,
  create,
  document,
  each,
  kept,
  pageOf,
} from './service';

/** What a check of the team's documents has. */
interface TeamContext extends Context, TeamUnderTest {
  /** A key of the check's own in the team's places: `name`, made unique. */
  key(name: string): string;
  /** Asks with `token` to write 1 at `key` for `role`, or without naming one. */
  put(key: string, role: string | undefined, token: string): Promise<Answer>;
  /** Writes `value` at `key` for `role`, as the admin, and returns the ETag. */
  publish(key: string, role: string, value: unknown): Promise<string>;
}

type TeamCheck = (context: TeamContext) => Promise<void>;

/** The role that everyone has. */
const EVERYONE = '*';
const KIND = 'workspace';

/** The team's documents on `desk`, or the one at `key`, for `role`. */
function at(desk: string, role?: string, key?: string): string {
  const place = path(desk, 'team', KIND, key);
  return role === undefined ? place : `${place}?role=${role}`;
}

/** The keys that `token` finds in the team's place for `role`, a page at a time, with their ETags. */
async function listed(context: TeamContext, token: string, role?: string) {
  const entries: (readonly [string, string])[] = [];
  const from = at(context.desk, role);
  let next = '';
  for (let page = 0; page <= 2 * (Limit.documentsPerPlace / Limit.documentsPerPage); page += 1) {
    const found = pageOf(await context.call('GET', `${from}${next}`, { token }));
    entries.push(...found.documents.map(({ key, etag }) => [key, etag] as const));
    if (found.next === undefined) return entries;
    next = `${role === undefined ? '?' : '&'}after=${toSegment(found.next)}`;
  }
  throw new Error("the list of the team's documents has no end");
}

const CHECKS: Readonly<Record<string, TeamCheck>> = {
  "gives everyone the team's documents, and a role's only to who has it": async (context) => {
    const { desk, role, member, token } = context;
    const [all, theirs] = [context.key('all'), context.key('theirs')];
    await context.publish(all, EVERYONE, 'all');
    await context.publish(theirs, role, 'theirs');
    for (const anyone of [member, token]) {
      for (const asked of [undefined, EVERYONE]) {
        const read = await context.call('GET', at(desk, asked, all), { token: anyone });
        equal(kept(read).value, 'all');
      }
    }
    for (const asked of [undefined, role]) {
      const read = await context.call('GET', at(desk, asked, theirs), { token: member });
      equal(kept(read).value, 'theirs');
    }
    expect(await context.call('GET', at(desk, undefined, theirs)), 404, 'not_found');
    expect(await context.call('GET', at(desk, EVERYONE, theirs)), 404, 'not_found');
    expect(await context.call('GET', at(desk, role, theirs)), 403, 'permission_denied');
    expect(await context.call('GET', at(desk, role)), 403, 'permission_denied');
    const keys = async (who: string) => (await listed(context, who)).map(([key]) => key);
    ok((await keys(member)).includes(theirs), 'the list leaves out what the user may read');
    const others = await keys(token);
    ok(others.includes(all) && !others.includes(theirs), "the list has another role's documents");
  },

  "puts a role's document before everyone's": async (context) => {
    const { desk, role, member } = context;
    const both = context.key('both');
    const general = await context.publish(both, EVERYONE, 'all');
    const special = await context.publish(both, role, 'theirs');
    const read = await context.call('GET', at(desk, undefined, both), { token: member });
    deepEqual([kept(read).value, etagOf(read)], ['theirs', special]);
    const others = await context.call('GET', at(desk, undefined, both));
    deepEqual([kept(others).value, etagOf(others)], ['all', general]);
    const entries = (await listed(context, member)).filter(([key]) => key === both);
    deepEqual(entries, [[both, special]], 'the list has another document than the one read');
  },

  "lists a role's documents among everyone's, a page at a time": async (context) => {
    // More than a page together, though neither place fills one.
    const numbers = [...Array(Limit.documentsPerPage - 56).keys()];
    const etags = new Map<string, string>();
    for (const role of [EVERYONE, context.role]) {
      await each(numbers, async (n) => {
        const key = context.key(`${String(n)} ${role === EVERYONE ? 'all' : 'theirs'}`);
        etags.set(key, await context.publish(key, role, n));
      });
    }
    const found = (await listed(context, context.member)).filter(([key]) => etags.has(key));
    const sorted = [...etags].sort(([a], [b]) => byUtf8(a, b));
    deepEqual(found, sorted);
  },

  "lets only an admin write the team's documents": async (context) => {
    const { desk, role, admin, member, token } = context;
    const key = context.key('written');
    for (const asked of [undefined, EVERYONE, role]) {
      for (const other of [member, token]) {
        expect(await context.put(key, asked, other), 403, 'permission_denied');
      }
    }
    expect(await context.put(key, 'conformance-none', admin), 403, 'permission_denied');
    expect(await context.put(key, 'No%2FRole', admin), 400, 'invalid_input');

    const etag = await context.publish(key, EVERYONE, 1);
    const remove = { headers: { 'if-match': etag } };
    for (const other of [member, token]) {
      const refused = await context.call('DELETE', at(desk, EVERYONE, key), {
        ...remove,
        token: other,
      });
      expect(refused, 403, 'permission_denied');
    }
    expect(await context.call('DELETE', at(desk, EVERYONE, key), { ...remove, token: admin }), 204);
    // Without a role, for everyone.
    const again = etagOf(await context.put(key, undefined, admin));
    equal(etagOf(await context.call('GET', at(desk, EVERYONE, key))), again);
  },
};

/** Runs `check` on the team's documents of a desk with roles, and removes what it may have written. */
async function run(context: Context, check: TeamCheck): Promise<void> {
  const { team } = context;
  ok(team, 'a service with `teamRoles` needs a desk with roles to check them on');
  const { admin, desk } = team;
  const run = randomUUID();
  const written = new Map<string, readonly [string, string]>();
  const noted = (key: string, role: string | undefined) => {
    const place = role ?? EVERYONE;
    written.set(`${place} ${key}`, [place, key]);
    return at(desk, role, key);
  };
  const put: TeamContext['put'] = (key, role, token) => {
    const create = { headers: { 'if-none-match': '*' }, body: document(1) };
    return context.call('PUT', noted(key, role), { ...create, token });
  };
  const publish: TeamContext['publish'] = (key, role, value) =>
    create(context, noted(key, role), document(value), admin);
  const key = (name: string) => `conformance ${run} ${name}`;
  try {
    await check({ ...context, ...team, key, put, publish });
  } finally {
    await each([...written.values()], async ([role, key]) => {
      const found = await context.call('GET', at(desk, role, key), { token: admin });
      const etag = found.headers.get('etag');
      if (etag === null) return;
      const headers = { 'if-match': etag };
      await context.call('DELETE', at(desk, role, key), { token: admin, headers });
    });
  }
}

/** Checks of the team's documents by role, for services with `teamRoles`. */
export const TEAM: Readonly<Record<string, Check>> = Object.fromEntries(
  Object.entries(CHECKS).map(([name, check]) => [name, (context: Context) => run(context, check)]),
);
