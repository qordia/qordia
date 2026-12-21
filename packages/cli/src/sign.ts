/**
 * Signed desks: keys, and the detached JSON Web Signature (RFC 7515, appendix F) over the bytes
 * of a desk's manifest that machine policy checks (ADR 0011). ES256 only.
 */
import {
  createHash,
  createPrivateKey,
  createPublicKey,
  generateKeyPairSync,
  sign,
  type KeyObject,
} from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { basename } from 'node:path';

/**
 * What signs with a P-256 key: the `kid` of its public part, as {@link publicJwk} gives it, and the
 * ES256 signature of the bytes it is given, 64 bytes, r then s. The key may be in a file, or in a
 * key service that never gives it out.
 */
export interface Signer {
  kid: string;
  sign: (input: Uint8Array) => Uint8Array;
}

/** The header parameter that names where a signed desk may load from. */
const PLACE = 'qordia.url';

const LOOPBACK = ['localhost', '127.0.0.1', '[::1]'];

/**
 * Writes a new P-256 key to `path`, which must not exist yet, and returns its public part as an
 * entry of the `ManifestSigningKeys` policy holds it: a JSON Web Key on one line.
 */
export function writeKey(path: string): string {
  const key = generateKeyPairSync('ec', { namedCurve: 'P-256' }).privateKey;
  const pem = key.export({ type: 'pkcs8', format: 'pem' });
  try {
    writeFileSync(path, pem, { flag: 'wx', mode: 0o600 });
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error;
    const exists = `${path} exists already: give a new file, so that no key is lost`;
    throw new Error(exists, { cause: error });
  }
  return JSON.stringify(publicJwk(key));
}

/** The file beside the desk's manifest at `manifest` that holds its signature. */
export function signatureOf(manifest: string): string {
  return `${manifest}.jws`;
}

/** What to tell whoever changed the desk's manifest at `manifest`, if it is signed. */
export function signAgain(manifest: string): string[] {
  if (!existsSync(signatureOf(manifest))) return [];
  return ['Sign the manifest again with `qordia manifest sign`: its signature no longer matches.'];
}

/**
 * Writes `<manifest>.jws`, the signature of the file `manifest` by the key in the file `key`, for a
 * desk that loads from `place`, and returns its path.
 */
export function signDesk(key: string, place: string, manifest: string): string {
  const where = checkPlace(place, basename(manifest));
  const signed = signDetached(pemSigner(readFileSync(key)), PLACE, where, readFileSync(manifest));
  const jws = signatureOf(manifest);
  writeFileSync(jws, signed);
  return jws;
}

/** What signs with the P-256 private key in `pem`. */
export function pemSigner(pem: string | Buffer): Signer {
  return keySigner(readKey(pem));
}

/** What signs with `key`, a P-256 private key. */
export function keySigner(key: KeyObject): Signer {
  return {
    kid: publicJwk(key).kid,
    sign: (input) => sign('sha256', input, { key, dsaEncoding: 'ieee-p1363' }),
  };
}

/**
 * The detached JSON Web Signature of `payload` by `signer`, as one line: its protected header names
 * the key and gives `value` as the parameter `critical`, which it marks critical, so that what
 * checks a signature of another kind refuses it.
 */
export function signDetached(
  signer: Signer,
  critical: string,
  value: string,
  payload: Uint8Array,
): string {
  const header = { alg: 'ES256', kid: signer.kid, [critical]: value, crit: [critical] };
  const encoded = Buffer.from(JSON.stringify(header)).toString('base64url');
  const input = Buffer.from(`${encoded}.${Buffer.from(payload).toString('base64url')}`);
  const signature = Buffer.from(signer.sign(input));
  if (signature.length !== 64) throw new Error('ES256 signatures are 64 bytes');
  return `${encoded}..${signature.toString('base64url')}\n`;
}

/**
 * `place` as the runtime reads it, if it would, for the manifest file `name`: an https URL, http on
 * this computer, or a file URL, with no user, query or fragment, nor an encoded / or \ in its
 * path, that is a folder, ending in /, or the URL of `name` itself.
 */
export function checkPlace(place: string, name: string): string {
  const url = URL.canParse(place) ? new URL(place) : undefined;
  if (url === undefined || !loadable(url) || !plain(url)) {
    throw new Error(
      `\`${place}\` is not an https URL, http on localhost, or a file URL, with no user, query ` +
        'or fragment, nor an encoded / or \\ in its path',
    );
  }
  if (!url.pathname.endsWith('/') && new URL(name, url).href !== url.href) {
    throw new Error(`\`${place}\` is neither a folder, ending in /, nor the URL of ${name}`);
  }
  return url.href;
}

/** Whether a desk or a download may come from `url`: HTTPS, a file, or HTTP on this computer. */
export function loadable({ protocol, hostname }: URL): boolean {
  const local = protocol === 'http:' && LOOPBACK.includes(hostname);
  return protocol === 'https:' || protocol === 'file:' || local;
}

function plain({ username, password, href, pathname }: URL): boolean {
  const user = username !== '' || password !== '';
  return !user && !/[?#]/.test(href) && !/%2f|%5c/i.test(pathname);
}

/** The private key in `pem`, if it is one that signs desks: P-256. */
function readKey(pem: string | Buffer): KeyObject {
  const key = privateKey(pem);
  if (key?.asymmetricKeyDetails?.namedCurve !== 'prime256v1') {
    throw new Error(
      'the key is not a P-256 private key in PEM, as `qordia manifest keygen` writes',
    );
  }
  return key;
}

function privateKey(pem: string | Buffer): KeyObject | undefined {
  try {
    return createPrivateKey(pem);
  } catch {
    return undefined;
  }
}

/** The public JSON Web Key of `key`, or of its public part, its `kid` its thumbprint (RFC 7638). */
export function publicJwk(key: KeyObject): Record<'kty' | 'crv' | 'kid' | 'x' | 'y', string> {
  const { x, y } = (key.type === 'public' ? key : createPublicKey(key)).export({ format: 'jwk' });
  if (x === undefined || y === undefined) throw new Error('the key is not an elliptic-curve key');
  const members = JSON.stringify({ crv: 'P-256', kty: 'EC', x, y });
  const kid = createHash('sha256').update(members).digest('base64url');
  return { kty: 'EC', crv: 'P-256', kid, x, y };
}
