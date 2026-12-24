/**
 * `qordia verify`: whether files are Qordia's, as their attestations say
 * (docs/security/releases.md). Sigstore's trusted keys and logs come from its TUF repository, which
 * the CLI keeps in its cache.
 */
import { createHash } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { join } from 'node:path';

import type { ObjectIdentifierValuePair, Signer } from '@sigstore/verify';

import { cacheFolder } from '../runtime/cache';
import { Refused, checkNode, download } from '../runtime/fetch';
import { fromFile, fromGitHub } from './bundles';
import { checkAttested, type Signed, type Verify } from './check';

/** The most bytes of a file of Sigstore's TUF repository: tuf-js's own most of its largest. */
const MOST = 5_000_000;
/** How long each try waits for a byte of one: @sigstore/tuf's own most for a whole try. */
const IDLE_MS = 5_000;

export type Verified = ReturnType<typeof checkAttested> & { readonly digest: string };

/**
 * A check of a file's attestations, from the file `bundles` or else from GitHub: that Qordia's
 * Release workflow built it at `ref`, or at a tag `v<version>` if none. `checker` gives what
 * checks each bundle, Sigstore's by default.
 */
export async function verifier(
  {
    bundles,
    ref,
  }: {
    bundles?: string | undefined;
    ref?: string | undefined;
  },
  checker: () => Promise<Verify> = sigstore,
): Promise<(file: string) => Promise<Verified>> {
  const [verify, held] = await Promise.all([
    checker(),
    bundles === undefined ? undefined : fromFile(bundles),
  ]);
  return async (file) => {
    const digest = await sha256(file);
    const found = held ?? (await fromGitHub(digest));
    return { digest, ...checkAttested(digest, found, verify, ref) };
  };
}

async function sha256(file: string): Promise<string> {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(file)) hash.update(chunk as Buffer);
  return hash.digest('hex');
}

/** Sigstore's check of a bundle, with its trusted keys and logs. */
async function sigstore(): Promise<Verify> {
  // First, as tuf-js would say only that it could not refresh.
  checkNode();
  const [{ getTrustedRoot }, { Verifier, toSignedEntity, toTrustMaterial }, { bundleFromJSON }] =
    await Promise.all([
      import('@sigstore/tuf'),
      import('@sigstore/verify'),
      import('@sigstore/bundle'),
    ]);
  // Its only client is the global `fetch`, which uses the computer's proxy only if Node.js was
  // started to.
  const own = globalThis.fetch;
  globalThis.fetch = (from) => downloaded(from);
  const root = await getTrustedRoot({ cachePath: join(cacheFolder(), 'sigstore') }).finally(() => {
    globalThis.fetch = own;
  });
  const verifier = new Verifier(toTrustMaterial(root), { tlogThreshold: 1, ctlogThreshold: 1 });
  return (bundle) => signedBy(verifier.verify(toSignedEntity(bundleFromJSON(bundle))).identity);
}

/** What `fetch` gives for `from`, by {@link download}: through the computer's proxy. */
export async function downloaded(
  from: string | URL | Request,
  get: typeof download = download,
): Promise<Response> {
  try {
    const bytes = await get(new URL(new Request(from).url), MOST, {}, IDLE_MS);
    return new Response(new Uint8Array(bytes));
  } catch (error) {
    // Such as the 404 that says no root is newer.
    if (error instanceof Refused) return new Response(null, { status: error.status });
    throw error;
  }
}

/** What the certificate of a signer whose identity Sigstore gives as `identity` says. */
export function signedBy(identity: Signer['identity']): Signed {
  const oids = identity?.oids ?? [];
  return {
    issuer: identity?.extensions?.issuer,
    subjectAlternativeName: identity?.subjectAlternativeName,
    runner: fulcio(oids, 11),
    repository: fulcio(oids, 12),
    commit: fulcio(oids, 13),
    ref: fulcio(oids, 14),
    run: fulcio(oids, 21),
  };
}

/**
 * The extension `1.3.6.1.4.1.57264.1.<n>` of a certificate Sigstore's Fulcio issued, which holds
 * a DER UTF8String: a tag 12, then its length, in a byte or, from 128, in the bytes that byte counts.
 */
function fulcio(oids: readonly ObjectIdentifierValuePair[], n: number): string | undefined {
  const id = `1.3.6.1.4.1.57264.1.${String(n)}`;
  const value = oids.find((each) => each.oid?.id.join('.') === id)?.value;
  if (value?.[0] !== 12) return undefined;
  const length = value[1] ?? 0;
  return value.subarray(length < 0x80 ? 2 : 2 + (length & 0x7f)).toString('utf8');
}
