import { describe, expect, it } from 'vitest';

import { npm } from './npm';

describe('npm', () => {
  it('runs nothing with an argument a shell may read more into', () => {
    for (const arg of ['a b', 'a&b', '%PATH%', 'a^b', 'a|b', 'a"b', '!x', '']) {
      expect(() => npm(['view', arg], '.')).toThrow('which a shell may read more into');
    }
  });
});
