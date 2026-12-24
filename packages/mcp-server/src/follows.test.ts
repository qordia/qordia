import type { DesktopAgent } from '@finos/fdc3-standard';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { Follows } from './follows';

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

/** An agent that takes a while to listen, and refuses a second request meanwhile, as the desk does. */
function busyAgent() {
  let asked = 0;
  const unsubscribe = vi.fn(() => Promise.resolve());
  const handlers = new Map<string, () => void>();
  const listen = async (key: string, handler: () => void) => {
    asked += 1;
    if (asked > 1) throw new Error('another approval waits');
    await vi.advanceTimersByTimeAsync(10);
    asked -= 1;
    handlers.set(key, handler);
    return { unsubscribe };
  };
  const channel = (id: string) => ({
    addContextListener: (_: null, handler: () => void) => listen(id, handler),
    addEventListener: vi.fn((type: string, handler: () => void) =>
      listen(`${id} ${type}`, handler),
    ),
  });
  const channels = new Map(['red', 'blue'].map((id) => [id, channel(id)]));
  const fdc3 = { getOrCreateChannel: (id: string) => Promise.resolve(channels.get(id)) };
  return { fdc3: fdc3 as unknown as DesktopAgent, channels, handlers, unsubscribe };
}

describe('Follows', () => {
  it('asks the desk for one thing at a time, and again for what failed', async () => {
    const { fdc3, channels, handlers, unsubscribe } = busyAgent();
    channels.get('red')?.addEventListener.mockRejectedValueOnce(new Error('timed out'));
    const follows = new Follows(vi.fn());
    follows.begin('a', ['red', 'blue']);
    await vi.advanceTimersByTimeAsync(0);
    follows.use(fdc3);
    await vi.waitFor(() => {
      expect([...handlers.keys()]).toEqual(['red', 'blue', 'blue contextCleared']);
    });
    expect(unsubscribe).toHaveBeenCalledOnce();

    follows.begin('b', ['red']);
    await vi.waitFor(() => {
      expect(handlers.has('red contextCleared')).toBe(true);
    });
    follows.end('a');
    await vi.waitFor(() => {
      expect(unsubscribe).toHaveBeenCalledTimes(3);
    });
  });

  it('tells of a change every 5 s at most, over all channels, the last ones included', async () => {
    const { fdc3, handlers } = busyAgent();
    const changed = vi.fn();
    const follows = new Follows(changed);
    follows.use(fdc3);
    follows.begin('a', ['red']);
    await vi.waitFor(() => {
      expect(changed).toHaveBeenCalledExactlyOnceWith('red');
    });
    for (let row = 0; row < 60; row += 1) handlers.get('red')?.();
    await vi.advanceTimersByTimeAsync(4_900);
    expect(changed).toHaveBeenCalledOnce();
    await vi.advanceTimersByTimeAsync(20_000);
    expect(changed).toHaveBeenCalledTimes(2);

    follows.begin('b', ['blue']);
    await vi.waitFor(() => {
      expect(changed).toHaveBeenCalledWith('blue');
    });
    for (let row = 0; row < 60; row += 1) {
      for (const channel of ['red', 'blue']) handlers.get(channel)?.();
      await vi.advanceTimersByTimeAsync(1_000);
    }
    expect(changed.mock.calls.length).toBeLessThanOrEqual(3 + 60_000 / 5_000 + 1);
  });
});
