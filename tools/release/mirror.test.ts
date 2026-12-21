import { describe, expect, it } from 'vitest';

import { checkNextKey } from './mirror.mjs';

const key = (kid: string, signed?: string[]) => ({
  kty: 'EC',
  crv: 'P-256',
  kid,
  ...(signed === undefined ? {} : { 'qordia.signed': signed }),
});
const set = (...keys: ReturnType<typeof key>[]) => JSON.stringify({ keys });

describe('a tag', () => {
  it('is signed only while the keys hold the next key', () => {
    const next = [
      [set(key('k1'), key('k2')), 'k1'],
      [set(key('k0', ['0.1.0-rc.0', '0.1.0-rc.1']), key('k1'), key('k2')), 'k0'],
    ];
    for (const [keys = '', signer = ''] of next) {
      expect(() => {
        checkNextKey(keys, signer);
      }).not.toThrow();
    }
    const none = [
      [set(key('k1')), 'k1'],
      [set(key('k1'), key('k2', ['1.0.0'])), 'k1'],
      [set(key('k0', ['0.1.0-rc.0', '0.1.0-rc.1']), key('k1')), 'k1'],
    ];
    for (const [keys = '', signer = ''] of none) {
      expect(() => {
        checkNextKey(keys, signer);
      }).toThrow(`holds no key to sign with after ${signer}`);
    }
  });
});
