import type { Connection } from '@qordia/protocol';

/** Gives up on the call `callId` when it is called. */
export function giveUp({ invoke }: Connection, callId: string | undefined): () => Promise<unknown> {
  // The desk refuses the call as it is cancelled, or the connection is gone and so is the call.
  return () => invoke('cancel_tool', { callId }).catch(() => undefined);
}
