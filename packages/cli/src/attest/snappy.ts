/**
 * Snappy's block format, in which GitHub serves an attestation's bundle: the length as a varint,
 * then literals and copies of bytes that came before
 * (https://github.com/google/snappy/blob/main/format_description.txt).
 */

/** The bytes `input` holds compressed, at most `most` of them. */
export function unsnap(input: Uint8Array, most: number): Buffer {
  const [length, start] = varint(input);
  if (length > most) throw new Error(`a snappy block of ${String(length)} bytes is too big`);
  const out = Buffer.alloc(length);
  let at = start;
  let written = 0;
  while (at < input.length) [at, written] = element(input, at, out, written);
  if (written !== length) throw broken();
  return out;
}

/**
 * Writes the literal or copy at `at` of `input` into `out`, after the `written` bytes there, and
 * says where the next starts and how many bytes are written then.
 */
function element(input: Uint8Array, at: number, out: Buffer, written: number): [number, number] {
  const tag = byte(input, at);
  if ((tag & 3) === 0) {
    const [size, from] = literal(input, tag, at + 1);
    if (from + size > input.length || written + size > out.length) throw broken();
    out.set(input.subarray(from, from + size), written);
    return [from + size, written + size];
  }
  const [size, offset, next] = copy(input, tag, at + 1);
  if (offset === 0 || offset > written || written + size > out.length) throw broken();
  for (let i = 0; i < size; i += 1) out[written + i] = out[written + i - offset] ?? 0;
  return [next, written + size];
}

/** The varint at the start of `input`, at most 32 bits, and where what follows it starts. */
function varint(input: Uint8Array): [number, number] {
  let value = 0;
  for (let at = 0; at < 5; at += 1) {
    const next = byte(input, at);
    value += (next & 0x7f) * 2 ** (7 * at);
    if ((next & 0x80) === 0) return [value, at + 1];
  }
  throw broken();
}

/** The size of the literal whose tag is `tag`, and where its bytes start: `at`, or after it. */
function literal(input: Uint8Array, tag: number, at: number): [number, number] {
  const short = tag >> 2;
  if (short < 60) return [short + 1, at];
  const extra = short - 59;
  return [little(input, at, extra) + 1, at + extra];
}

/** The size and offset of the copy whose tag is `tag`, and where the next element starts. */
function copy(input: Uint8Array, tag: number, at: number): [number, number, number] {
  const kind = tag & 3;
  if (kind === 1) return [((tag >> 2) & 7) + 4, ((tag >> 5) << 8) | byte(input, at), at + 1];
  const extra = kind === 2 ? 2 : 4;
  return [(tag >> 2) + 1, little(input, at, extra), at + extra];
}

/** The little-endian number of `count` bytes at `at`. */
function little(input: Uint8Array, at: number, count: number): number {
  let value = 0;
  for (let i = 0; i < count; i += 1) value += byte(input, at + i) * 2 ** (8 * i);
  return value;
}

function byte(input: Uint8Array, at: number): number {
  const value = input[at];
  if (value === undefined) throw broken();
  return value;
}

function broken(): Error {
  return new Error('not a snappy block');
}
