import { expect, it } from 'vitest';

import { fromBase64, toBase64 } from './base64';

it('gives back the bytes it was given, however many', () => {
  const bytes = Uint8Array.from({ length: 100_000 }, (_, at) => at % 256);

  expect(fromBase64(toBase64(bytes))).toEqual(bytes);
  expect(toBase64(new Uint8Array([251, 255]))).toBe('+/8=');
  expect(toBase64(new Uint8Array())).toBe('');
});
