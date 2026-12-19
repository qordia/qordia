/** The platforms the runtime is built for, as its releases and npm packages name them. */
import type { RuntimeRelease } from '@qordia/protocol';

/** The keys `T` names, without its index signature, which holds what a later release may add. */
type NamedKeys<T> = keyof {
  [K in keyof T as string extends K ? never : number extends K ? never : K]: T[K];
};

/** A platform the runtime is built for: `win32-x64`, `win32-arm64`, `darwin-universal` or `linux-x64`. */
export type RuntimePlatform = NamedKeys<RuntimeRelease['platforms']>;

/** The computers each platform's runtime runs on: Node.js's `os`, and its `cpu` if it matters. */
const RUNS_ON: Readonly<Record<RuntimePlatform, { os: string; cpu?: string }>> = {
  'win32-x64': { os: 'win32', cpu: 'x64' },
  'win32-arm64': { os: 'win32', cpu: 'arm64' },
  // One app for both of Apple's processors.
  'darwin-universal': { os: 'darwin' },
  'linux-x64': { os: 'linux', cpu: 'x64' },
};

/**
 * The runtime's platform for Node.js's `platform` and `arch`, such as `process.platform`. Throws for
 * a computer the runtime is not built for.
 */
export function runtimePlatform(platform: string, arch: string): RuntimePlatform {
  for (const [name, { os, cpu }] of Object.entries(RUNS_ON)) {
    if (os === platform && (cpu === undefined || cpu === arch)) return name as RuntimePlatform;
  }
  throw new Error(
    `the Qordia runtime is not built for ${platform}-${arch}: it runs on Windows (x64 or Arm64), ` +
      'macOS and Linux (x64)',
  );
}
