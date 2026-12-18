import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { start, untilOneEnds, type Started } from './process';

const NODE = process.execPath;
const FOREVER = ['-e', 'setInterval(() => undefined, 1_000)'];

describe('the programs the CLI starts', () => {
  it('gives the exit code of one that ends, which ran in the environment given', async () => {
    const env = { ...process.env, QORDIA_CODE: '3' };
    const exits = ['-e', 'process.exit(Number(process.env.QORDIA_CODE))'];
    const started = start(NODE, exits, { env, stdio: 'ignore' });
    expect(await started.ended).toBe(3);
    // One that ended is left as it is.
    await started.stop();
  });

  it('stops one that runs, as Ctrl+C would', async () => {
    const started = start(NODE, FOREVER, { stdio: 'ignore' });
    await started.stop();
    expect(await started.ended).toBe(1);
    // Once it is stopped, there is nothing more to stop.
    await started.stop();
  });

  it('fails for a program that is not there', async () => {
    const missing = start(join(tmpdir(), 'qordia-no-such-program'), [], { stdio: 'ignore' });
    await expect(missing.ended).rejects.toThrow(/ENOENT/);
    await missing.stop();
  });

  it('waits until one ends, gives its exit code, and stops the others', async () => {
    const running = start(NODE, FOREVER, { stdio: 'ignore' });
    const ending = start(NODE, ['-e', 'process.exit(2)'], { stdio: 'ignore' });
    expect(await untilOneEnds([running, ending])).toBe(2);
    expect(await running.ended).toBe(1);
  });

  it('hears Ctrl+C until the others have stopped, as npx may pass it on again', async () => {
    const signals = ['SIGINT', 'SIGTERM'] as const;
    const before = signals.map((signal) => process.listenerCount(signal));
    const heard = () =>
      signals.map((signal, at) => process.listenerCount(signal) - (before[at] ?? 0));
    let whileStopping: number[] = [];
    const ending: Started = { ended: Promise.resolve(2), stop: () => Promise.resolve() };
    const stopping: Started = {
      ended: new Promise<number>(() => undefined),
      stop: () => {
        whileStopping = heard();
        return Promise.resolve();
      },
    };
    expect(await untilOneEnds([ending, stopping])).toBe(2);
    expect(whileStopping).toEqual([1, 1]);
    expect(heard()).toEqual([0, 0]);
  });
});
