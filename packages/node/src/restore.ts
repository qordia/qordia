import type { State } from '@qordia/platform';

/** Waits for all of `steps`, and then rejects with why they failed, if any did. */
export async function settle(steps: Promise<unknown>[]): Promise<void> {
  const settled = await Promise.allSettled(steps);
  const failed = settled.flatMap((step) =>
    step.status === 'rejected' ? [step.reason as unknown] : [],
  );
  if (failed.length > 0) {
    throw new AggregateError(failed, 'not all that the program had on the desk came back');
  }
}

/**
 * `state`, whose subscriptions hear the value of their key again on `reread`: the key may have
 * changed while the program was away from the desk.
 */
export function lasting(state: State): { state: State; reread(): Promise<void> } {
  const followed = new Set<() => Promise<void>>();
  const subscribe: State['subscribe'] = async (key, handler, options) => {
    let heard = 0;
    const listener = await state.subscribe(
      key,
      (value) => {
        heard += 1;
        handler(value);
      },
      options,
    );
    const reread = async () => {
      const before = heard;
      const value = await state.get(key, options);
      // An event is newer than an answer that comes after it.
      if (heard === before) {
        handler(value);
      }
    };
    followed.add(reread);
    return {
      unsubscribe: async () => {
        followed.delete(reread);
        await listener.unsubscribe();
      },
    };
  };
  return {
    state: { ...state, subscribe },
    reread: () => settle([...followed].map((reread) => reread())),
  };
}
