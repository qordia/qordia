import { expect, it, vi } from 'vitest';

import { unlessAborted } from './abort';

const never = new Promise<string>(() => undefined);

it('is the work as it is, until the signal aborts', async () => {
  const stop = new AbortController();
  const cancel = vi.fn(() => Promise.resolve());

  await expect(unlessAborted(Promise.resolve('done'), stop.signal, cancel)).resolves.toBe('done');
  stop.abort(new Error('enough'));
  expect(cancel).not.toHaveBeenCalled();
  await expect(unlessAborted(Promise.resolve('done'), undefined)).resolves.toBe('done');
});

it('rejects with why the signal aborts, or did before, and cancels once', async () => {
  const stop = new AbortController();
  const cancel = vi.fn(() => Promise.resolve());

  const waiting = unlessAborted(never, stop.signal, cancel);
  stop.abort(new Error('enough'));
  await expect(waiting).rejects.toThrow('enough');
  expect(cancel).toHaveBeenCalledTimes(1);
  await expect(unlessAborted(never, stop.signal)).rejects.toThrow('enough');
});
