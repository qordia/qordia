import type { Listener } from '@finos/fdc3-standard';

/**
 * Calls `handler` with what `read` answers, then with each value `listen` hears, and resolves with
 * the listener. It listens before it reads, so no change is missed in between. Stops listening if
 * `read` fails.
 */
export async function follow<T>(
  listen: (heard: (value: T) => void) => Promise<Listener>,
  read: () => Promise<T>,
  handler: (value: T) => void,
): Promise<Listener> {
  // An event is newer than an answer that comes after it.
  let heard = false as boolean;
  const listener = await listen((value) => {
    heard = true;
    handler(value);
  });
  try {
    const value = await read();
    if (!heard) {
      handler(value);
    }
  } catch (error) {
    await listener.unsubscribe();
    throw error;
  }
  return listener;
}
