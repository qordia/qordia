/** Loading the runtime, compiled to WASM, and calling it. */
import init, { initSync } from '../wasm/agent.js';

export function now(): bigint {
  return BigInt(Date.now());
}

/** Calls the runtime, turning the text it throws into an `Error`. */
export function deskCall<T>(call: () => T): T {
  try {
    return call();
  } catch (error) {
    throw error instanceof Error ? error : new Error(String(error));
  }
}

let loaded: Promise<void> | undefined;

/** The runtime, next to this module. */
const WASM = '../wasm/agent_bg.wasm';

/** Loads the runtime once: from disk under Node, even with a DOM, and by fetch in a browser. */
export function loadRuntime(): Promise<void> {
  loaded ??= (async () => {
    if (import.meta.url.startsWith('file:')) {
      const { readFile } = await import('node:fs/promises');
      // Given the path as a literal, Vite would make this a URL on its own server.
      initSync({ module: await readFile(new URL(WASM, import.meta.url)) });
    } else {
      await init({ module_or_path: new URL('../wasm/agent_bg.wasm', import.meta.url) });
    }
  })().catch((error: unknown) => {
    loaded = undefined;
    throw error;
  });
  return loaded;
}
