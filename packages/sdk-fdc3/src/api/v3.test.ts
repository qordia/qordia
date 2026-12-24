import type { Context } from '@finos/fdc3-context';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { answer } from '../core/agent.fixture';
import { QordiaMessaging } from '../core/messaging';
import { createDesktopAgent } from './v3';

const INSTRUMENT = { type: 'fdc3.instrument', id: { ticker: 'AAPL' } };

/**
 * An agent that answers each request at once and, right after it answers
 * `addContextListenerRequest`, broadcasts on that channel, all inside one `send`. The
 * agent's messages all arrive before the app runs again.
 */
function eagerAgent(messaging: () => QordiaMessaging) {
  const payloads = {
    getCurrentChannelRequest: { channel: null },
    addEventListenerRequest: { listenerUUID: 'e1' },
    getOrCreateChannelRequest: { channel: { id: 'trades', type: 'app' } },
    addContextListenerRequest: { listenerUUID: 'l1' },
  };
  return (json: string) => {
    answer(json, payloads, (message) => {
      messaging().receive(message);
    });
    if (json.includes('"addContextListenerRequest"')) {
      const event = { eventUuid: 'ev1', timestamp: new Date() };
      const broadcast = { channelId: 'trades', context: INSTRUMENT };
      messaging().receive({ type: 'broadcastEvent', meta: event, payload: broadcast } as never);
    }
  };
}

interface Sdk {
  QordiaMessaging: typeof QordiaMessaging;
  createDesktopAgent: typeof createDesktopAgent;
}

async function listenOnTrades(
  sdk: Sdk = { QordiaMessaging, createDesktopAgent },
): Promise<Context[]> {
  const heard: Context[] = [];
  const messaging: QordiaMessaging = new sdk.QordiaMessaging(
    { appId: 'chart', instanceId: 'c1' },
    eagerAgent(() => messaging),
  );
  const fdc3 = sdk.createDesktopAgent(messaging, () => Promise.resolve());
  await fdc3.connect();
  const trades = await fdc3.getOrCreateChannel('trades');
  await trades.addContextListener(null, (context) => heard.push(context));
  await vi.waitFor(
    () => {
      expect(heard).toHaveLength(1);
    },
    { timeout: 1000 },
  );
  return heard;
}

describe('waiting for the agent', () => {
  it("gives the desk's user more time to approve what an agent asks", async () => {
    vi.useFakeTimers();
    const messaging = new QordiaMessaging({ appId: 'chart', instanceId: 'c1' }, () => undefined);
    const waits = [0, 60_000].map(async (approvalWaitMs) => {
      const start = Date.now();
      const fdc3 = createDesktopAgent(messaging, () => Promise.resolve(), approvalWaitMs);
      await expect(fdc3.getUserChannels()).rejects.toThrow('ApiTimeout');
      return Date.now() - start;
    });
    await vi.runAllTimersAsync();
    vi.useRealTimers();

    expect(await Promise.all(waits)).toEqual([10_000, 70_000]);
  });
});

describe('delivery from the agent', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('reaches a listener added by the response just before', async () => {
    expect(await listenOnTrades()).toEqual([INSTRUMENT]);
  });

  it('still flows when the app fakes its timers', async () => {
    vi.useFakeTimers();
    expect(await listenOnTrades()).toEqual([INSTRUMENT]);
  });

  it('still flows when the timers were faked before the SDK loaded', async () => {
    vi.useFakeTimers();
    vi.resetModules();
    const sdk = { ...(await import('../core/messaging')), ...(await import('./v3')) };
    expect(await listenOnTrades(sdk)).toEqual([INSTRUMENT]);
  });
});
