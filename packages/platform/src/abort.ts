import type { Connection } from '@qordia/protocol';

/** Gives up on the call `callId` when it is called. */
export function giveUp({ invoke }: Connection, callId: string | undefined): () => Promise<unknown> {
  // The desk refuses the call as it is cancelled, or the connection is gone and so is the call.
  return () => invoke('cancel_tool', { callId }).catch(() => undefined);
}

/** `answer`, or why `signal` aborted, if that comes first: then it is told to `cancel`. */
export function unlessAborted<T>(
  answer: Promise<T>,
  signal: AbortSignal,
  cancel: () => Promise<unknown>,
): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const abort = () => {
      void cancel();
      reject(signal.reason as Error);
    };
    signal.addEventListener('abort', abort, { once: true });
    answer.then(resolve, reject).finally(() => {
      signal.removeEventListener('abort', abort);
    });
  });
}
