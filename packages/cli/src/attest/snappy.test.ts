import { describe, expect, it } from 'vitest';

import { unsnap } from './snappy';

const MOST = 1024;
const text = (bytes: number[]) => unsnap(Uint8Array.from(bytes), MOST).toString('latin1');

describe('a snappy block', () => {
  it('gives its literals and its copies of what came before', () => {
    // A literal of 3, then a copy of 6 from 3 back, with a one-byte offset.
    expect(text([9, 0b10_00, 97, 98, 99, 0b010_01, 3])).toBe('abcabcabc');
    // A copy of 6 from 2 back with a two-byte offset, then one with a four-byte offset.
    expect(text([10, 0b1_00, 97, 98, 0b101_10, 2, 0, 0b1_11, 1, 0, 0, 0])).toBe('ababababbb');
  });

  it('gives a literal whose length follows its tag', () => {
    const bytes = Array.from({ length: 100 }, (_, at) => 65 + (at % 26));
    expect(text([100, 60 << 2, 99, ...bytes])).toBe(String.fromCharCode(...bytes));
  });

  it('refuses one that is broken or bigger than allowed', () => {
    for (const broken of [
      [3, 0b10_00, 97, 98],
      [9, 0b10_00, 97, 98, 99, 0b010_01, 4],
      [4, 0b10_00, 97, 98, 99],
      [0x80],
      [],
    ]) {
      expect(() => text(broken), JSON.stringify(broken)).toThrow('not a snappy block');
    }
    expect(() => unsnap(Uint8Array.from([0x80, 0x10]), MOST)).toThrow('2048 bytes is too big');
  });
});
