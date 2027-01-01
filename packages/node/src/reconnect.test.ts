import type { Context } from '@finos/fdc3-standard';
import { setTimeout as after } from 'node:timers/promises';

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { Trial, USER_CHANNELS, states } from './desk.fixture';
import type { ConnectionState } from './link';

const INSTRUMENT: Context = { type: 'fdc3.instrument', id: { ticker: 'MSFT' } };

/** The states that a connection goes through as it drops and comes back. */
const DROP = ['reconnecting', 'connected'] as const;

const trial = new Trial();

beforeEach(() => {
  vi.spyOn(console, 'debug').mockImplementation(() => undefined);
});

afterEach(async () => {
  await trial.end();
  vi.restoreAllMocks();
});

/** Waits until the connection, which went through the states `seen`, went through `states` and no others. */
function reaches(seen: readonly ConnectionState[], ...states: ConnectionState[]): Promise<void> {
  return vi.waitFor(
    () => {
      expect(seen).toEqual(states);
    },
    { timeout: 10_000 },
  );
}

describe('a dropped connection', () => {
  it('joins the desk again once it starts again, with what the program had', async () => {
    const desk = await trial.desk();
    const program = await trial.join(desk, { appId: 'prices' });
    const seen = states(program);
    const { fdc3, state } = program;
    await fdc3.joinUserChannel('fdc3.channel.1');
    await fdc3.addContextListener('fdc3.instrument', () => undefined);
    await fdc3.getOrCreateChannel('prices.ticks');
    await state.subscribe('limit', () => undefined);

    await desk.crash();
    await reaches(seen, 'reconnecting');
    await expect(state.get('limit')).rejects.toMatchObject({ code: 'unavailable' });
    const waited = fdc3.broadcast(INSTRUMENT);
    await after(700);
    desk.apps = { prices: 'secret-2' };
    await desk.open();

    await reaches(seen, 'reconnecting', 'connected');
    await waited;
    await fdc3.broadcast(INSTRUMENT);
    const again = desk.program(1).heard;
    const types = again.map((message) => message.type);
    const first = (type: string) => types.indexOf(type);
    expect(again[0]?.['payload']).toMatchObject({ command: 'watch_events' });
    expect(first('joinUserChannelRequest')).toBeGreaterThan(0);
    expect(first('getOrCreateChannelRequest')).toBeGreaterThan(0);
    expect(first('addContextListenerRequest')).toBeGreaterThan(
      Math.max(first('joinUserChannelRequest'), first('getOrCreateChannelRequest')),
    );
    expect(first('broadcastRequest')).toBeGreaterThan(first('addContextListenerRequest'));
    const made = again[types.lastIndexOf('broadcastRequest')];
    expect(made?.meta['source']).toEqual({ appId: 'prices', instanceId: 'prices-2' });
  }, 15_000);
});

describe('the program of a native app', () => {
  it('joins the desk again without naming its app, and the next desk as any other program', async () => {
    const desk = await trial.desk();
    const env = {
      QORDIA_BRIDGE_URL: desk.url,
      QORDIA_BRIDGE_SECRET: 'secret-1',
      QORDIA_APP_ID: 'prices',
    };
    const seen = states(await trial.join(desk, {}, env));
    desk.program(0).socket.terminate();
    await reaches(seen, 'reconnecting', 'connected');
    await desk.crash();
    desk.apps = { prices: 'secret-2' };
    await desk.open();
    await reaches(seen, 'reconnecting', 'connected', 'reconnecting', 'connected');
  }, 15_000);

  it('follows the user channel that the user put it on while it was away', async () => {
    const desk = await trial.desk();
    desk.instanceOf = () => 'prices-1';
    const program = await trial.join(desk);
    const seen = states(program);
    const { fdc3 } = program;
    const heard = vi.fn();
    await fdc3.addContextListener('fdc3.instrument', heard);
    const changed = vi.fn();
    await fdc3.addEventListener('userChannelChanged', ({ details }) => {
      changed(details);
    });
    for (const [nth, channel] of [...USER_CHANNELS, null].entries()) {
      desk.channel = channel;
      desk.program(nth).socket.terminate();
      const drops = Array.from({ length: nth + 1 }, () => DROP);
      await reaches(seen, ...drops.flat());
      const currentChannelId = channel?.id ?? null;
      expect(changed.mock.calls).toHaveLength(nth + 1);
      expect(changed).toHaveBeenLastCalledWith({ currentChannelId });
      const again = desk.program(nth + 1);
      const types = again.heard.map(({ type }) => type);
      expect(types).not.toContain('joinUserChannelRequest');
      // Its listener asks for the context of that channel, and of no other.
      const asked = again.heard.filter(({ type }) => type === 'getCurrentContextRequest');
      expect(asked.map((request) => request['payload'])).toEqual(
        channel === null ? [] : [{ channelId: channel.id, contextType: 'fdc3.instrument' }],
      );
      for (const { id: channelId } of USER_CHANNELS) {
        const payload = { channelId, context: { ...INSTRUMENT, name: channelId } };
        desk.send(again, { type: 'broadcastEvent', meta: {}, payload });
      }
    }
    await after(100);
    expect(heard.mock.calls.map(([context]) => (context as Context).name)).toEqual(
      USER_CHANNELS.map(({ id }) => id),
    );
  }, 15_000);

  it('does not take its place back from a newer connection', async () => {
    const desk = await trial.desk();
    const seen = states(await trial.join(desk));
    desk.program(0).socket.close(4409, 'it joined again');
    await reaches(seen, 'closed');
  });
});

describe('a connection that comes back', () => {
  it("gives a listener its channel's context once as it listens again", async () => {
    const desk = await trial.desk();
    const program = await trial.join(desk, { appId: 'prices' });
    const seen = states(program);
    await program.fdc3.joinUserChannel('fdc3.channel.1');
    const heard = vi.fn();
    await program.fdc3.addContextListener('fdc3.instrument', heard);

    await desk.crash();
    desk.context = INSTRUMENT;
    await desk.open();

    await reaches(seen, 'reconnecting', 'connected');
    await vi.waitFor(() => {
      expect(heard).toHaveBeenCalled();
    });
    await after(100);
    expect(heard).toHaveBeenCalledOnce();
  });

  it('comes back even when not all that the program had can', async () => {
    const report = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    const desk = await trial.desk();
    const program = await trial.join(desk, { appId: 'prices' });
    const seen = states(program);
    await program.fdc3.joinUserChannel('fdc3.channel.1');
    await program.fdc3.addIntentListener('GetPrice', () => undefined);

    await desk.crash();
    desk.refusals['joinUserChannelRequest'] = 'NoChannelFound';
    await desk.open();

    await reaches(seen, 'reconnecting', 'connected');
    expect(report).toHaveBeenCalledOnce();
    await desk.heard(desk.program(1), 'addIntentListenerRequest');
  });

  it('gives what the program follows the value that it has now', async () => {
    const desk = await trial.desk();
    const program = await trial.join(desk, { appId: 'prices' });
    const seen = states(program);
    desk.calls['get_state'] = { result: 5 };
    const values: unknown[] = [];
    await program.state.subscribe('limit', (value) => values.push(value));

    await desk.crash();
    desk.calls['get_state'] = { result: 7 };
    await desk.open();

    await reaches(seen, 'reconnecting', 'connected');
    expect(values).toEqual([5, 7]);
  });
});

describe('a dropped connection that ends the program', () => {
  it('ends a program that the runtime started, which it starts again itself', async () => {
    const desk = await trial.desk();
    const env = { QORDIA_BRIDGE_URL: desk.url, QORDIA_BRIDGE_SECRET: 'secret-1' };
    const seen = states(await trial.join(desk, {}, env));

    await desk.crash();

    await reaches(seen, 'closed');
  });

  it('ends a program that asked not to join again', async () => {
    const desk = await trial.desk();
    const program = await trial.join(desk, { appId: 'prices', reconnect: false });
    const seen = states(program);
    desk.unanswered.add('get_state');
    const asked = expect(program.state.get('limit')).rejects.toMatchObject({ code: 'unavailable' });
    await desk.heard(desk.program(0), 'qordiaCallRequest');

    await desk.crash();

    await reaches(seen, 'closed');
    await asked;
  });
});
