import { homedir } from 'node:os';
import { join } from 'node:path';

/**
 * Where the CLI keeps what it downloads: `QORDIA_CACHE_DIR`, or else the user's cache folder on
 * this system.
 */
export function cacheFolder(
  env: NodeJS.ProcessEnv = process.env,
  system: NodeJS.Platform = process.platform,
  home: string = homedir(),
): string {
  const chosen = env['QORDIA_CACHE_DIR'];
  if (chosen !== undefined && chosen !== '') return chosen;
  if (system === 'win32') {
    return join(env['LOCALAPPDATA'] ?? join(home, 'AppData', 'Local'), 'Qordia', 'Cache');
  }
  if (system === 'darwin') return join(home, 'Library', 'Caches', 'Qordia');
  return join(env['XDG_CACHE_HOME'] ?? join(home, '.cache'), 'qordia');
}
