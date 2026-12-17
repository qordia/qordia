/**
 * The CLI's engine: the Rust that checks what the runtime checks, compiled to WebAssembly, so the
 * CLI checks a runtime's signature and reads its package as the runtime's own code would.
 */
import { readFile } from 'node:fs/promises';

import * as wasm from '../wasm/cli.js';
import { ownFile } from './own';

let loaded: Promise<typeof wasm> | undefined;

/** The engine, loaded on first use. */
export function engine(): Promise<typeof wasm> {
  loaded ??= readFile(ownFile('../wasm/cli_bg.wasm')).then((module) => {
    wasm.initSync({ module });
    return wasm;
  });
  return loaded;
}

/** The most a release of the runtime may be, as the runtime's own code says. */
export async function runtimeLimits() {
  const limits = (await engine()).runtimeLimits();
  const { files, bytes, statementBytes, signatureBytes } = limits;
  limits.free();
  return { files, bytes, statementBytes, signatureBytes };
}
