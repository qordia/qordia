import { afterEach, describe, expect, it, vi } from 'vitest';

import { type FakeDesk, Trial, states } from './desk.fixture';

const trial = new Trial();

afterEach(async () => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  await trial.end();
});

/** Has `desk` end the connection of its latest program, as when its user says no. */
function refuse(desk: FakeDesk): void {
  desk.programs.at(-1)?.socket.close(4403, 'the user did not allow it');
}

const REFUSED = { code: 'permission_denied', message: 'the user did not allow it' };

describe('connectAgent', () => {
  it('joins as an agent and asks for nothing until it is used', async () => {
    const desk = await trial.desk();
    desk.calls['list_tools'] = { result: [] };
    const program = await trial.joinAsAgent(desk);
    await program.agent.tools();

    const { heard, path } = desk.program(0);
    expect(path).toBe('/agent');
    expect(heard.map(({ type }) => type)).toEqual(['qordiaCallRequest']);

    const fdc3 = await program.fdc3();
    expect(await program.fdc3()).toBe(fdc3);
    await fdc3.joinUserChannel('fdc3.channel.1');
    await desk.heard(desk.program(0), 'joinUserChannelRequest');
  });

  it('ends once the user refuses it, and so does what it waited for', async () => {
    const desk = await trial.desk();
    desk.silent = true;
    const program = await trial.joinAsAgent(desk);
    const seen = states(program);
    const started = program.fdc3();
    await desk.heard(desk.program(0), 'getCurrentChannelRequest');
    refuse(desk);

    await expect(started).rejects.toMatchObject(REFUSED);
    expect(seen).toEqual(['closed']);
  });

  it('rejects what waits for the desk once its user stops the agent, and all after that', async () => {
    const desk = await trial.desk();
    const program = await trial.joinAsAgent(desk);
    const fdc3 = await program.fdc3();
    desk.silent = true;
    const waiting = fdc3.getUserChannels();
    await desk.heard(desk.program(0), 'getUserChannelsRequest');
    refuse(desk);

    await expect(waiting).rejects.toMatchObject(REFUSED);
    await expect(fdc3.getUserChannels()).rejects.toMatchObject(REFUSED);
  });
});

describe('connect, for an agent', () => {
  it('rejects with the refusal of its user, and does not join again', async () => {
    const desk = await trial.desk();
    desk.silent = true;
    const joining = trial.join(desk);
    await vi.waitFor(() => desk.heard(desk.program(0), 'getCurrentChannelRequest'));
    refuse(desk);
    await expect(joining).rejects.toMatchObject(REFUSED);

    desk.silent = false;
    const program = await trial.join(desk);
    const seen = states(program);
    refuse(desk);
    await vi.waitFor(() => {
      expect(seen).toEqual(['closed']);
    });
  });

  it('sends what waited until its user let it in again', async () => {
    vi.spyOn(console, 'debug').mockImplementation(() => undefined);
    const desk = await trial.desk();
    desk.approvalWaitMs = 120_000;
    const program = await trial.join(desk);
    const seen = states(program);
    await program.fdc3.joinUserChannel('fdc3.channel.1');
    await desk.crash();
    await vi.waitFor(() => {
      expect(seen).toEqual(['reconnecting']);
    });
    const waited = program.fdc3.broadcast({ type: 'fdc3.nothing' });
    vi.useFakeTimers({ toFake: ['Date'], now: Date.now() + 60_000 });
    await desk.open();
    await waited;
    await desk.heard(desk.program(1), 'broadcastRequest');
  });
});
