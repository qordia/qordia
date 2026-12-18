import { createRequire } from 'node:module';
import { dirname } from 'node:path';

import { ownVersion, trustedKeys } from '../own';
import { cacheFolder } from './cache';
import { runtimePlatform, type RuntimePlatform } from './platform';
import { RELEASES, resolveRuntime, type Runtime } from './resolve';

/**
 * The runtime `version` for this computer, by default the CLI's own, as the CLI's users have it:
 * its cache, the npm package of its platform beside the CLI, and its releases or the mirror
 * `QORDIA_RUNTIME_MIRROR` names. With `hashes`, each file of a runtime in the cache is hashed too.
 */
export function findRuntime(
  version: string = ownVersion(),
  { hashes = false }: { hashes?: boolean } = {},
): Promise<Runtime> {
  const platform = runtimePlatform(process.platform, process.arch);
  const mirror = process.env['QORDIA_RUNTIME_MIRROR'] ?? '';
  return resolveRuntime({
    version,
    platform,
    cache: cacheFolder(),
    keys: trustedKeys(),
    mirror: mirror === '' ? RELEASES : mirror.replace(/\/?$/, '/'),
    installed: installed(platform),
    hashes,
    say: (line) => {
      console.error(line);
    },
  });
}

/** The folder of the npm package of `platform`'s runtime, where Node.js finds it from the CLI. */
function installed(platform: RuntimePlatform): string | undefined {
  try {
    return dirname(
      createRequire(import.meta.url).resolve(`@qordia/runtime-${platform}/package.json`),
    );
  } catch {
    return undefined;
  }
}
