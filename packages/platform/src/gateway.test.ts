import { type Connection, QordiaError } from '@qordia/protocol';
import { describe, expect, it, vi } from 'vitest';

import { createGateway } from './gateway';

const URL = 'https://api.anthropic.com/v1/messages';

type Answers = Record<string, (args: Record<string, unknown>) => unknown>;

/** A gateway whose desk answers each command as `answers` does, and the commands it was given. */
function gatewayOf(answers: Answers) {
  const calls: [string, Record<string, unknown>][] = [];
  const invoke = async (command: string, args: Record<string, unknown>) => {
    calls.push([command, args]);
    return Promise.resolve((await answers[command]?.(args)) ?? null);
  };
  const joined = () => Promise.resolve();
  const { fetch } = createGateway({ invoke } as unknown as Connection, joined);
  const given = (command: string) => calls.filter(([it]) => it === command).map(([, args]) => args);
  return { fetch, given };
}

/** Answers `gateway_read` with each of `parts`, and then with the end. */
function reads(...parts: string[]) {
  const left = parts.map((part) => btoa(part));
  return () => left.shift() ?? null;
}

const begins =
  (status: number, ...headers: [string, string][]) =>
  () => ({ status, headers });

const refuses =
  (code: string, details = {}) =>
  () => {
    throw QordiaError.from({ code, message: 'no', details });
  };

describe('gateway.fetch', () => {
  it('sends a request, and gives its reply as it is read', async () => {
    const { fetch, given } = gatewayOf({
      gateway_send: begins(200, ['content-type', 'text/plain'], ['x-a', '1'], ['x-a', '2']),
      gateway_read: reads('one ', 'two'),
    });

    const response = await fetch(URL, { method: 'POST', body: 'é', headers: { 'X-Beta': 'b' } });

    expect(given('gateway_send')).toMatchObject([
      { method: 'POST', url: URL, body: btoa('Ã©'), headers: { 'x-beta': 'b' } },
    ]);
    expect(response.status).toBe(200);
    expect(response.headers.get('x-a')).toBe('1, 2');
    expect(given('gateway_read')).toEqual([]);
    expect(await response.text()).toBe('one two');
    const [sent] = given('gateway_send');
    expect(given('gateway_read')).toEqual(Array(3).fill({ callId: sent?.['callId'] }));
    expect(given('cancel_tool')).toEqual([]);
  });

  it('writes a long body in parts', async () => {
    const { fetch, given } = gatewayOf({ gateway_send: begins(204) });
    const part = 512 * 1024;
    const body = 'a'.repeat(part) + 'b'.repeat(part) + 'c';

    const response = await fetch(URL, { method: 'POST', body });

    const parts = [...given('gateway_write'), ...given('gateway_send')];
    expect(parts.map((it) => atob(it['body'] as string)).join('')).toBe(body);
    expect(parts).toHaveLength(3);
    expect(response.body).toBeNull();
    expect(given('gateway_read')).toHaveLength(1);
  });

  it.each([
    ['permission_denied', 403, { reason: 'denied' }, 'denied'],
    ['unauthenticated', 403, {}, 'unauthenticated'],
    ['limit_exceeded', 429, { reason: 'tooManyRequests' }, 'tooManyRequests'],
  ])('gives %s of the desk as a response', async (code, status, details, reason) => {
    const { fetch } = gatewayOf({ gateway_send: refuses(code, details) });

    const response = await fetch(URL);

    expect(response.status).toBe(status);
    expect(response.headers.get('qordia-refused')).toBe(reason);
    expect(response.headers.get('x-should-retry')).toBe('false');
    expect(await response.json()).toEqual({ error: { type: code, message: 'no', reason } });
  });

  it('rejects when a server cannot be reached, and leaves no body with the desk', async () => {
    const { fetch, given } = gatewayOf({ gateway_send: refuses('unavailable') });

    await expect(fetch(URL)).rejects.toBeInstanceOf(TypeError);

    expect(given('cancel_tool')).toHaveLength(1);
  });

  it('follows no redirect', async () => {
    const redirects = begins(307, ['location', 'https://elsewhere.example/']);
    const { fetch, given } = gatewayOf({ gateway_send: redirects });

    await expect(fetch(URL)).rejects.toBeInstanceOf(TypeError);
    expect(given('cancel_tool')).toHaveLength(1);

    const response = await fetch(URL, { redirect: 'manual' });
    expect(response.status).toBe(307);
    expect(response.headers.get('location')).toBe('https://elsewhere.example/');
    expect(given('gateway_send')).toHaveLength(2);
  });
});

describe('a caller of gateway.fetch that gives up', () => {
  // Kept, as an IPC keeps the calls that wait: Node collects a request that nothing holds, with its signal.
  const waiting: ((answer: unknown) => void)[] = [];
  const never = () => new Promise((resolve) => waiting.push(resolve));

  it('cancels its request before the reply begins', async () => {
    const waits = gatewayOf({ gateway_send: never });
    const early = new AbortController();
    const reply = waits.fetch(URL, { signal: early.signal });
    await vi.waitFor(() => {
      expect(waits.given('gateway_send')).toHaveLength(1);
    });
    early.abort(new Error('changed my mind'));
    await expect(reply).rejects.toThrow('changed my mind');
    expect(waits.given('cancel_tool')).toHaveLength(1);
  });

  it('cancels its request while the reply goes on', async () => {
    const streams = gatewayOf({ gateway_send: begins(200), gateway_read: never });
    const late = new AbortController();
    const response = await streams.fetch(URL, { signal: late.signal });
    const text = response.text();
    late.abort(new Error('enough'));
    await expect(text).rejects.toThrow('enough');
    expect(streams.given('cancel_tool')).toHaveLength(1);
  });

  it('sends nothing for a signal that has aborted, and stops when its reader does', async () => {
    const { fetch, given } = gatewayOf({ gateway_send: begins(200), gateway_read: reads('one') });

    await expect(fetch(URL, { signal: AbortSignal.abort(new Error('late')) })).rejects.toThrow();
    expect(given('gateway_send')).toEqual([]);

    const response = await fetch(URL);
    await response.body?.cancel();
    expect(given('cancel_tool')).toHaveLength(1);
  });
});
