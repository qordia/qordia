/**
 * The limits of the Storage Protocol (`schemas/state-api.yaml`), checks for what crosses it,
 * generated from `qordia_core::Limit` and `schemas/`, and its segments of URLs, for storage
 * services, their clients and their tests.
 *
 * @packageDocumentation
 */
import { fromBase64, toBase64 } from './base64';

export * from './generated/checks';
export { Limit } from './generated/limits';

// It keeps a byte order mark, which a key can start with.
const UTF8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

/** `text` as a segment of a URL: base64url of its UTF-8, without padding. */
export function toSegment(text: string): string {
  const base64 = toBase64(new TextEncoder().encode(text));
  return base64.replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
}

/** The text in a segment of a URL, or `undefined` unless the segment is its one spelling. */
export function fromSegment(segment: string): string | undefined {
  if (!/^[\w-]*$/.test(segment)) {
    return undefined;
  }
  try {
    const text = UTF8.decode(fromBase64(segment.replaceAll('-', '+').replaceAll('_', '/')));
    return toSegment(text) === segment ? text : undefined;
  } catch {
    return undefined;
  }
}
