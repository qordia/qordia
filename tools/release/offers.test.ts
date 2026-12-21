import { describe, expect, it } from 'vitest';

import { BROAD_AFTER, offers } from './offers.mjs';

const NOW = Date.UTC(2027, 0, 30);
const DAY = BROAD_AFTER / 7;

/** Releases of `versions`, each `days` old. */
function out(...versions: [string, number][]) {
  return versions.map(([version, days]) => ({ version, published: NOW - days * DAY }));
}

/** What each file offers, by its name. */
function offered(
  releases: ReturnType<typeof out>,
  lists: { withdrawn?: string[]; held?: string[] } = {},
) {
  const files = offers(releases, { withdrawn: [], held: [], now: NOW, ...lists });
  return Object.fromEntries([...files].map(([name, offer]) => [name, offer.version]));
}

describe('the channels’ files', () => {
  const releases = out(['0.2.0', 20], ['0.3.0', 8], ['0.4.0-rc.1', 6], ['0.3.1', 2]);

  it('offer pilot the newest and broad the newest a week out, on each channel', () => {
    expect(offered(releases)).toEqual({
      stable: '0.3.1',
      'stable-broad': '0.3.0',
      beta: '0.4.0-rc.1',
      'beta-broad': '0.3.0',
    });
    const files = offers(releases, { withdrawn: [], held: [], now: NOW });
    expect(files.get('beta-broad')).toEqual({ channel: 'beta', version: '0.3.0' });
  });

  it('write no file of a channel with no release', () => {
    expect(offered(out(['0.4.0-rc.1', 1]))).toEqual({ beta: '0.4.0-rc.1' });
    expect(offered([])).toEqual({});
  });

  it('offer no version withdrawn, and broad none held', () => {
    expect(offered(releases, { held: ['0.3.0'] })).toMatchObject({
      stable: '0.3.1',
      'stable-broad': '0.2.0',
    });
    expect(offered(releases, { withdrawn: ['0.3.1'] })).toMatchObject({
      stable: '0.3.0',
      'stable-broad': '0.3.0',
    });
  });

  it('keep broad a week behind, even once the version it offered is withdrawn', () => {
    expect(offered(releases, { withdrawn: ['0.3.0'] })).toMatchObject({
      stable: '0.3.1',
      'stable-broad': '0.2.0',
    });
  });
});
