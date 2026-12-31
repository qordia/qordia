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

/** A problem in a desk's manifest, at the JSON path `path`, such as `apps[1].details.url`. */
export interface Issue {
  readonly path: string;
  readonly problem: string;
  readonly fix: string;
}

/** A desk's manifest, as the runtime reads it from where it is: see {@link checkDesk}. */
export interface CheckedDesk {
  /** Each problem; while there is one, the rest are empty. */
  readonly issues: readonly Issue[];
  /** Its `platform.id`. */
  readonly id: string;
  /** Its `platform.name`. */
  readonly name: string;
  /**
   * The files, and folders ending in `/`, of this computer that it names, as `file:` URLs: of an app's
   * folder, also the `entry` that opens from it, a page or, where it is a `program`'s, that.
   */
  readonly local: readonly { path: string; url: string; entry?: string; program: boolean }[];
  /** The npm packages it names that the runtime does not hold. */
  readonly packages: readonly { path: string; name: string }[];
  /** The ids of the endpoints that its agents may not reach, as it is loaded from the network. */
  readonly unreachable: readonly string[];
  /** Whether it has native apps, whose programs only the runtime can look for. */
  readonly natives: boolean;
}

/** The desk's manifest `bytes`, read as the runtime reads it from `location`, a URL. */
export async function checkDesk(bytes: Uint8Array, location: string): Promise<CheckedDesk> {
  return JSON.parse((await engine()).checkDesk(bytes, location)) as CheckedDesk;
}

/** The paths of a desk's manifest that name a module or an extension. */
const MODULE_PATH = /^(modules|extensions)\[\d+\]\.source$/;

/** The folders of this computer that `desk` loads a module or an extension from. */
export function moduleFolders(desk: CheckedDesk): CheckedDesk['local'] {
  return desk.local.filter(({ path, url }) => MODULE_PATH.test(path) && url.endsWith('/'));
}

/** The problems of the module manifest `bytes`, read as the runtime reads it from `location`. */
export async function checkModule(bytes: Uint8Array, location: string): Promise<Issue[]> {
  return JSON.parse((await engine()).checkModule(bytes, location)) as Issue[];
}

/** A file of machine policy, read as the computer's: its problems, and what each setting does. */
export interface CheckedPolicy {
  readonly issues: readonly Issue[];
  readonly settings: readonly { name: string; description: string }[];
}

/** The machine policy `bytes`, read as the computer's policy. */
export async function checkPolicy(bytes: Uint8Array): Promise<CheckedPolicy> {
  return JSON.parse((await engine()).checkPolicy(bytes)) as CheckedPolicy;
}
