import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { MemoryProvider, namespace, userKey } from '@qordia/storage-provider-kit';

import { erase, prune } from './retention';
import { DAY, Seen } from './seen';

const ISSUER = 'https://login.example';
const DOCUMENT = JSON.stringify({ revision: { at: 1, by: 'a' }, value: 1 });

/** What `services/state-server/src/seen.rs` has too: the document of a user seen in 1970. */
const SEEN = '{"revision":{"at":86400000,"by":"service"},"value":"a"}';

const key = (subject: string) => userKey(ISSUER, subject);

/** Writes a document at `name` of a kind of `subject`'s on `desk`. */
async function write(provider: MemoryProvider, desk: string, subject: string, name = 'a') {
  await provider.put(layouts(desk, subject), name, DOCUMENT, null);
}

/** A provider with a document of alice's on the desk `trading`, where they were just seen. */
async function visited() {
  const provider = new MemoryProvider();
  await write(provider, 'trading', 'alice');
  await seenIn(provider).note('trading', key('alice'));
  return provider;
}

/** Every namespace in `provider`, in order. */
async function namespaces(provider: MemoryProvider) {
  const { found } = await provider.scan(null, 1000);
  return [...new Set(found.map((location) => location.namespace))];
}

/** A server's `Seen`, which may not fail. */
const seenIn = (provider: MemoryProvider) =>
  new Seen(provider, (line) => {
    throw new Error(line);
  });

const layouts = (desk: string, subject: string) =>
  namespace(desk, { user: key(subject) }, 'workspace');
const sightings = (desk: string, subject: string) =>
  namespace(desk, { user: key(subject) }, 'seen');

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'], now: Date.UTC(2027, 0, 1) });
});
afterEach(() => {
  vi.useRealTimers();
});
const pass = (days: number) => vi.setSystemTime(Date.now() + days * DAY);

describe('Seen', () => {
  it('keeps when a user was last there, once a day', async () => {
    const provider = new MemoryProvider();
    const put = vi.spyOn(provider, 'put');
    const [one, other] = [seenIn(provider), seenIn(provider)];
    for (const hours of [0, 1, 20]) {
      pass(hours / 24);
      for (const seen of [one, other]) await seen.note('trading', key('alice'));
    }
    expect(put).toHaveBeenCalledTimes(1);
    pass(1);
    await Promise.all([1, 2].map(() => one.note('trading', key('alice'))));
    expect(put).toHaveBeenCalledTimes(2);
  });

  it('looks again after the database fails', async () => {
    const provider = new MemoryProvider();
    const lines: string[] = [];
    const seen = new Seen(provider, (line) => lines.push(line));
    vi.spyOn(provider, 'get').mockRejectedValueOnce(new Error('down'));
    await seen.note('trading', key('alice'));
    expect(lines).toEqual(['cannot keep when a user was last seen: Error: down']);
    await seen.note('trading', key('alice'));
    expect(await namespaces(provider)).toEqual([sightings('trading', 'alice')]);
  });
});

describe('prune', () => {
  it('deletes the documents of users not seen on a desk for the days', async () => {
    const provider = new MemoryProvider();
    const seen = seenIn(provider);
    await write(provider, 'trading', 'alice', 'a');
    await write(provider, 'trading', 'alice', 'b');
    await write(provider, 'trading', 'bob');
    await write(provider, 'sales', 'alice');
    await provider.put(namespace('trading', 'team', 'workspace'), 'a', DOCUMENT, null);
    await seen.note('trading', key('alice'));
    await seen.note('trading', key('bob'));
    await seen.note('sales', key('alice'));
    pass(29);
    await seen.note('trading', key('bob'));
    await seen.note('sales', key('alice'));
    expect(await prune(provider, 30)).toEqual({ documents: 0, users: 0 });
    pass(1);
    expect(await prune(provider, 30)).toEqual({ documents: 2, users: 1 });
    const left = [
      layouts('sales', 'alice'),
      layouts('trading', 'bob'),
      sightings('sales', 'alice'),
      sightings('trading', 'bob'),
      namespace('trading', 'team', 'workspace'),
    ];
    expect(await namespaces(provider)).toEqual(left.sort());
  });

  it('starts the days of users it has never seen', async () => {
    const provider = new MemoryProvider();
    await write(provider, 'trading', 'alice');
    expect(await prune(provider, 30)).toEqual({ documents: 0, users: 0 });
    pass(29);
    expect(await prune(provider, 30)).toEqual({ documents: 0, users: 0 });
    pass(1);
    expect(await prune(provider, 30)).toEqual({ documents: 1, users: 1 });
    expect(await namespaces(provider)).toEqual([]);
  });

  it('goes by what the Rust service keeps', async () => {
    const provider = new MemoryProvider();
    vi.spyOn(provider, 'id').mockResolvedValue('a');
    await write(provider, 'trading', 'alice');
    await provider.put(sightings('trading', 'alice'), 'seen', SEEN, null);
    expect(await prune(provider, 30)).toEqual({ documents: 1, users: 1 });
    expect(await namespaces(provider)).toEqual([]);
  });

  it('starts the days again once a restored backup has a new name', async () => {
    const provider = await visited();
    pass(30);
    vi.spyOn(provider, 'id').mockResolvedValue('another');
    expect(await prune(provider, 30)).toEqual({ documents: 0, users: 0 });
    pass(30);
    expect(await prune(provider, 30)).toEqual({ documents: 1, users: 1 });
  });
});

describe('prune, cut short or late', () => {
  it('leaves the documents of a user who comes back while it runs', async () => {
    const provider = await visited();
    pass(30);
    const remove = provider.delete.bind(provider);
    vi.spyOn(provider, 'delete').mockImplementationOnce(async (...which) => {
      await seenIn(provider).note('trading', key('alice'));
      return remove(...which);
    });
    expect(await prune(provider, 30)).toEqual({ documents: 0, users: 0 });
    const left = [sightings('trading', 'alice'), layouts('trading', 'alice')];
    expect(await namespaces(provider)).toEqual(left);
  });

  it('starts the days again for what a run that fails leaves', async () => {
    const provider = await visited();
    await write(provider, 'trading', 'alice', 'b');
    pass(30);
    const remove = provider.delete.bind(provider);
    const spy = vi.spyOn(provider, 'delete').mockImplementationOnce(remove);
    spy.mockRejectedValueOnce(new Error('down'));
    await expect(prune(provider, 30)).rejects.toThrow('down');
    expect(await namespaces(provider)).toEqual([layouts('trading', 'alice')]);
    expect(await prune(provider, 30)).toEqual({ documents: 0, users: 0 });
    pass(30);
    expect(await prune(provider, 30)).toEqual({ documents: 2, users: 1 });
  });
});

describe('erase', () => {
  it('deletes all that one user has, on every desk', async () => {
    const provider = new MemoryProvider();
    // A desk may have a slash in its name, and one like a user's.
    const odd = `x/user.${key('alice')}`;
    for (const desk of ['trading', 'sales', odd]) await write(provider, desk, 'alice');
    for (const desk of ['trading', odd]) await write(provider, desk, 'bob');
    await seenIn(provider).note('trading', key('alice'));
    expect(await erase(provider, ISSUER, 'alice')).toEqual({ documents: 3, users: 3 });
    expect(await namespaces(provider)).toEqual([layouts('trading', 'bob'), layouts(odd, 'bob')]);
    const none = { documents: 0, users: 0 };
    expect(await erase(provider, 'https://other.example', 'bob')).toEqual(none);
  });

  it('deletes what changes while it runs, and fails if that goes on', async () => {
    const provider = new MemoryProvider();
    const at = layouts('trading', 'alice');
    const remove = provider.delete.bind(provider);
    const edits = async (...which: Parameters<typeof remove>) => {
      await provider.put(at, 'a', DOCUMENT, which[2]);
      return remove(...which);
    };
    await write(provider, 'trading', 'alice');
    const spy = vi.spyOn(provider, 'delete').mockImplementationOnce(edits);
    expect(await erase(provider, ISSUER, 'alice')).toEqual({ documents: 1, users: 1 });
    await write(provider, 'trading', 'alice');
    spy.mockImplementation(edits);
    await expect(erase(provider, ISSUER, 'alice')).rejects.toThrow('disable their account');
  });
});
