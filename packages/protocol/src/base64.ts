/** `bytes` as Base64: how calls carry them. `Uint8Array.toBase64` is not in Node.js 22 or 24. */
export function toBase64(bytes: Uint8Array): string {
  let text = '';
  // In steps, as a call takes only so many arguments. `apply` takes the bytes as they are, where a
  // spread goes over them one by one.
  for (let at = 0; at < bytes.length; at += 0x8000) {
    const step = bytes.subarray(at, at + 0x8000);
    text += String.fromCharCode.apply(null, step as unknown as number[]);
  }
  return btoa(text);
}

/** The bytes that `text` has as Base64. */
export function fromBase64(text: string): Uint8Array<ArrayBuffer> {
  const binary = atob(text);
  const bytes = new Uint8Array(binary.length);
  for (let at = 0; at < binary.length; at += 1) {
    bytes[at] = binary.charCodeAt(at);
  }
  return bytes;
}
