import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { cacheFolder } from './cache';

describe("the CLI's cache", () => {
  const home = join('/', 'home', 'ada');

  it('is the folder QORDIA_CACHE_DIR names, on any system', () => {
    expect(cacheFolder({ QORDIA_CACHE_DIR: '/cache' }, 'linux', home)).toBe('/cache');
    expect(cacheFolder({ QORDIA_CACHE_DIR: '' }, 'linux', home)).toBe(
      join(home, '.cache', 'qordia'),
    );
  });

  it("is else the user's cache folder of each system", () => {
    const local = join('C:', 'Users', 'ada', 'AppData', 'Local');
    expect(cacheFolder({ LOCALAPPDATA: local }, 'win32', home)).toBe(
      join(local, 'Qordia', 'Cache'),
    );
    expect(cacheFolder({}, 'win32', home)).toBe(join(home, 'AppData', 'Local', 'Qordia', 'Cache'));
    expect(cacheFolder({}, 'darwin', home)).toBe(join(home, 'Library', 'Caches', 'Qordia'));
    expect(cacheFolder({ XDG_CACHE_HOME: '/xdg' }, 'linux', home)).toBe(join('/xdg', 'qordia'));
  });
});
