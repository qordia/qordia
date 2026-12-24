import type { Context } from '@finos/fdc3-standard';
import { QordiaError } from '@qordia/protocol';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { Trial, states } from './desk.fixture';
import { connect } from './index';

const INSTRUMENT: Context = { type: 'fdc3.instrument', id: { ticker: 'MSFT' } };

const trial = new Trial();

afterEach(async () => {
  await trial.end();
  vi.restoreAllMocks();
});

function event(type: string, payload: Record<string, unknown>): Record<string, unknown> {
  return { type, meta: { eventUuid: crypto.randomUUID(), timestamp: new Date() }, payload };
}

describe('connect', () => {
  it('joins as its app and shares contexts with the desk both ways', async () => {
    const desk = await trial.desk();
    const { fdc3 } = await trial.join(desk);
    const program = desk.program(0);
    await fdc3.joinUserChannel('fdc3.channel.1');
    const heard: Context[] = [];
    await fdc3.addContextListener('fdc3.instrument', (context) => heard.push(context));

    await fdc3.broadcast(INSTRUMENT);
    const sent = await desk.heard(program, 'broadcastRequest');
    desk.send(
      program,
      event('broadcastEvent', { channelId: 'fdc3.channel.1', context: INSTRUMENT }),
    );

    expect(sent['payload']).toEqual({ channelId: 'fdc3.channel.1', context: INSTRUMENT });
    expect(sent.meta['source']).toEqual({ appId: 'prices', instanceId: 'prices-1' });
    await vi.waitFor(() => {
      expect(heard).toEqual([INSTRUMENT]);
    });
  });

  it('handles an intent raised from a desktop app', async () => {
    const desk = await trial.desk();
    const { fdc3 } = await trial.join(desk);
    const program = desk.program(0);
    const price: Context = { type: 'qordia.price', id: { ticker: 'MSFT' }, value: 412 };
    await fdc3.addIntentListener('GetPrice', () => Promise.resolve(price));

    const raised = event('intentEvent', {
      intent: 'GetPrice',
      context: INSTRUMENT,
      originatingApp: { appId: 'blotter', instanceId: 'blotter-1' },
      raiseIntentRequestUuid: 'raise-1',
    });
    desk.send(program, raised);

    const result = await desk.heard(program, 'intentResultRequest');
    expect(result['payload']).toMatchObject({
      intentResult: { context: price },
      raiseIntentRequestUuid: 'raise-1',
    });
  });
});

describe('connect, when it cannot join', () => {
  it('is refused with a typed error for a secret the desk does not know', async () => {
    const desk = await trial.desk();
    desk.apps = { prices: 'another secret' };

    const refused = trial.join(desk);

    await expect(refused).rejects.toBeInstanceOf(QordiaError);
    await expect(refused).rejects.toMatchObject({
      code: 'unauthenticated',
      message: 'the desk knows no such secret',
    });
  });

  it('looks for the desk in the folder that the runtime uses', async () => {
    await expect(connect({ appId: 'qordia.test.nobody', timeout: 0 })).rejects.toMatchObject({
      code: 'unavailable',
      message: 'no running desk has the app qordia.test.nobody',
    });
  });

  it('leaves the desk again when FDC3 cannot start', async () => {
    const desk = await trial.desk();
    desk.refusals['getCurrentChannelRequest'] = 'AccessDenied';

    await expect(trial.join(desk)).rejects.toMatchObject({
      code: 'internal',
      message: 'FDC3 could not start: AccessDenied',
    });

    await desk.heard(desk.program(0), 'WSCPGoodbye');
  });

  it('says that no desk with its app runs, once it has looked for long enough', async () => {
    const desk = await trial.desk(false);

    const missing = trial.join(desk, { appId: 'prices', timeout: 600 });

    await expect(missing).rejects.toMatchObject({
      code: 'unavailable',
      message: 'no running desk has the app prices',
    });
  });
});

describe('a program on the desk', () => {
  it("calls the desk for its state and user, and rejects with the browser SDK's errors", async () => {
    const desk = await trial.desk();
    desk.calls['get_state'] = { result: 42 };
    const denied = { code: 'permission_denied' as const, message: 'no tokens for api://x' };
    desk.calls['get_token'] = { error: { ...denied, details: {} } };
    const { state, auth } = await trial.join(desk);

    expect(await state.get('limit')).toBe(42);
    const token = auth.getToken(['api://x/.default']);

    await expect(token).rejects.toBeInstanceOf(QordiaError);
    await expect(token).rejects.toMatchObject(denied);
    const call = await desk.heard(desk.program(0), 'qordiaCallRequest');
    expect(call['payload']).toEqual({ command: 'get_state', args: { key: 'limit' } });
  });

  it("uses the desk's tools as an agent", async () => {
    const desk = await trial.desk();
    desk.calls['call_tool'] = { result: { apps: [{ appId: 'blotter' }] } };
    const { agent } = await trial.join(desk);

    expect(await agent.call('find_apps')).toEqual({ apps: [{ appId: 'blotter' }] });

    const call = await desk.heard(desk.program(0), 'qordiaCallRequest');
    expect(call['payload']).toEqual({
      command: 'call_tool',
      args: { name: 'find_apps', input: {} },
    });
  });

  it('learns who signed in, and hears when they sign out', async () => {
    const desk = await trial.desk();
    desk.calls['get_user'] = { result: { name: 'Ana' } };
    const { auth } = await trial.join(desk);
    const signedOut = vi.fn();
    const changed = vi.fn();
    await auth.onSignOut(signedOut);
    await auth.onSessionChange(changed);

    const user = await auth.getUser();
    const session = { type: 'session.changed', state: 'signedOut' };
    desk.send(desk.program(0), { type: 'qordiaEvent', meta: {}, payload: session });

    expect(user).toEqual({ name: 'Ana' });
    await vi.waitFor(() => {
      expect(signedOut).toHaveBeenCalledOnce();
    });
    expect(changed).toHaveBeenCalledWith('signedOut');
  });
});

describe('a program hearing from the desk', () => {
  it('ignores what it cannot read, and a connection handler that fails', async () => {
    const report = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const desk = await trial.desk();
    const program = await trial.join(desk);
    program.onConnectionChange(() => {
      throw new Error('handler failed');
    });
    const seen = states(program);

    desk.program(0).socket.send('not JSON');
    desk.program(0).socket.send('{"no":"type"}');
    expect(await program.state.get('limit')).toBeNull();
    await program.close();

    expect(seen).toEqual(['closed']);
    expect(report).toHaveBeenCalledOnce();
  });

  it('hears of the state it follows', async () => {
    const desk = await trial.desk();
    const { state } = await trial.join(desk);
    const values: unknown[] = [];
    await state.subscribe('limit', (value) => values.push(value));

    const changed = { type: 'state.changed', scope: 'app', key: 'limit', value: 7 };
    desk.send(desk.program(0), { type: 'qordiaEvent', meta: {}, payload: changed });

    await vi.waitFor(() => {
      expect(values).toEqual([null, 7]);
    });
  });

  it('leaves the desk for good when it closes', async () => {
    const desk = await trial.desk();
    const program = await trial.join(desk);
    const seen = states(program);

    await program.close();

    expect(seen).toEqual(['closed']);
    await desk.heard(desk.program(0), 'WSCPGoodbye');
    await expect(program.state.get('limit')).rejects.toMatchObject({ code: 'unavailable' });
  });
});
