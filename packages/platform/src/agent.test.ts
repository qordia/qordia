import type { Connection } from '@qordia/protocol';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { createAgent } from './agent';
import { joining } from './joining';

/** An agent's calls, over a connection that answers each with `answer`. */
function page(answer: unknown = null) {
  const invoke = vi.fn(() => Promise.resolve(answer));
  return { agent: createAgent({ invoke } as unknown as Connection, joining()), invoke };
}

afterEach(() => {
  Reflect.deleteProperty(globalThis, 'fdc3');
});

describe('agent.call', () => {
  it('waits until the page has joined the desktop agent', async () => {
    let answer!: () => void;
    const getInfo = vi.fn(() => new Promise<void>((resolve) => (answer = resolve)));
    Object.assign(globalThis, { fdc3: { getInfo } });
    const { agent, invoke } = page([]);

    const first = agent.call('find_apps');
    const second = agent.call('get_context', { contextType: 'fdc3.instrument' });
    await vi.waitFor(() => {
      expect(answer).toBeDefined();
    });
    expect(invoke).not.toHaveBeenCalled();
    answer();
    await Promise.all([first, second]);

    expect(getInfo).toHaveBeenCalledTimes(1);
    expect(invoke.mock.calls).toEqual([
      ['call_tool', { name: 'find_apps', input: {} }],
      ['call_tool', { name: 'get_context', input: { contextType: 'fdc3.instrument' } }],
    ]);
  });

  it('gives the call the trace id that it was given', async () => {
    const { agent, invoke } = page([]);
    await agent.call('find_apps', {}, { traceId: 'a'.repeat(32) });
    const args = { name: 'find_apps', input: {}, traceId: 'a'.repeat(32) };
    expect(invoke).toHaveBeenCalledWith('call_tool', args);
  });

  it('cancels a call whose signal aborts, by the id that it gave the call', async () => {
    const invoke = vi.fn((command: string) =>
      command === 'call_tool' ? new Promise(() => undefined) : Promise.resolve(null),
    );
    const agent = createAgent({ invoke } as unknown as Connection, joining());
    const gaveUp = new AbortController();
    const call = agent.call('open_app', { appId: 'chart' }, { signal: gaveUp.signal });
    await vi.waitFor(() => {
      expect(invoke).toHaveBeenCalledOnce();
    });
    gaveUp.abort(new Error('the user went on'));

    await expect(call).rejects.toThrow('the user went on');
    const [[, made], cancelled] = invoke.mock.calls as unknown as [
      [string, { callId: string }],
      unknown,
    ];
    expect(cancelled).toEqual(['cancel_tool', { callId: made.callId }]);
    const late = agent.call('open_app', {}, { signal: gaveUp.signal });
    await expect(late).rejects.toThrow('the user went on');
    expect(invoke).toHaveBeenCalledTimes(2);
  });

  it('leaves it to the desk to refuse a page that cannot join', async () => {
    Object.assign(globalThis, { fdc3: { getInfo: () => Promise.reject(new Error('timeout')) } });
    const { agent, invoke } = page('answered');

    await expect(agent.call('list_windows')).resolves.toBe('answered');

    expect(invoke).toHaveBeenCalledTimes(1);
  });
});
