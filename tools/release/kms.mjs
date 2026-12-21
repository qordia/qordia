// The release key in AWS KMS (docs/adr/0022-release-key.md), which never leaves it: what signs with
// it, through the AWS CLI that the signing job's runner has, with the credentials of the role that
// the job takes through GitHub's OpenID Connect.
import { execFileSync } from 'node:child_process';
import { createHash, createPublicKey, verify } from 'node:crypto';

import { publicJwk } from '@qordia/cli';

/** @typedef {(args: string[]) => string} Aws runs the AWS CLI with `args`, and gives what it prints */

/**
 * What signs with the KMS key `arn`, an ECC_NIST_P256 key for SIGN_VERIFY, in the region its ARN
 * names. It asks KMS to sign the SHA-256 digest of what it signs, and checks each signature against
 * the key's public part before it gives it.
 * @param {string} arn
 * @param {Aws} [aws]
 * @returns {import('@qordia/cli').Signer}
 */
export function kmsSigner(arn, aws = awsCli) {
  const key = kmsPublicKey(arn, aws);
  const ask = kms(arn, aws);
  return {
    kid: publicJwk(key).kid,
    sign: (input) => {
      const digest = createHash('sha256').update(input).digest('base64');
      const signed = ask([
        'sign',
        ...['--message-type', 'DIGEST', '--signing-algorithm', 'ECDSA_SHA_256'],
        ...['--cli-binary-format', 'base64', '--message', digest],
      ]);
      const signature = rawSignature(Buffer.from(String(signed['Signature']), 'base64'));
      if (!verify('sha256', input, { key, dsaEncoding: 'ieee-p1363' }, signature)) {
        throw new Error(`the KMS key ${arn} gave a signature that its public part does not verify`);
      }
      return signature;
    },
  };
}

/**
 * The public part of the KMS key `arn`, which must be a P-256 key.
 * @param {string} arn
 * @param {Aws} [aws]
 */
export function kmsPublicKey(arn, aws = awsCli) {
  const spki = Buffer.from(String(kms(arn, aws)(['get-public-key'])['PublicKey']), 'base64');
  const key = createPublicKey({ key: spki, format: 'der', type: 'spki' });
  if (key.asymmetricKeyDetails?.namedCurve !== 'prime256v1') {
    throw new Error(`the KMS key ${arn} is not a P-256 key (ECC_NIST_P256)`);
  }
  return key;
}

/**
 * What asks KMS, through `aws`, of the key `arn`, in the region its ARN names.
 * @param {string} arn
 * @param {Aws} aws
 * @returns {(args: string[]) => Record<string, unknown>}
 */
function kms(arn, aws) {
  const [scheme, partition, service, region = ''] = arn.split(':');
  if (scheme !== 'arn' || partition === '' || service !== 'kms' || region === '') {
    throw new Error(`QORDIA_RELEASE_KMS_KEY is not the ARN of a key in KMS: ${arn}`);
  }
  return (args) => {
    const asked = ['kms', ...args, '--key-id', arn, '--region', region, '--output', 'json'];
    /** @type {unknown} */
    const answer = JSON.parse(aws(asked));
    return /** @type {Record<string, unknown>} */ (answer);
  };
}

/**
 * The 64 bytes, r then s, of the ECDSA signature `der`, as KMS gives it (RFC 3279: a SEQUENCE of
 * two INTEGERs), as a JSON Web Signature holds it. A P-256 signature is at most 72 bytes, so each
 * length is one byte.
 * @param {Buffer} der
 */
export function rawSignature(der) {
  if (der[0] !== 0x30 || der[1] !== der.length - 2) throw new Error('not an ECDSA signature');
  const r = integer(der, 2);
  const s = integer(der, r.end);
  if (s.end !== der.length) throw new Error('not an ECDSA signature');
  return Buffer.concat([r.value, s.value]);
}

/**
 * The INTEGER at `at` in `der`, as 32 bytes, and where it ends.
 * @param {Buffer} der
 * @param {number} at
 */
function integer(der, at) {
  const length = der[at + 1] ?? 0;
  const end = at + 2 + length;
  if (der[at] !== 0x02 || end > der.length) throw new Error('not an ECDSA signature');
  let value = der.subarray(at + 2, end);
  // DER gives an INTEGER whose first bit is set a 0 before it, as it would be negative otherwise.
  if (value.length === 33 && value[0] === 0) value = value.subarray(1);
  if (value.length > 32) throw new Error('not a P-256 signature');
  return { value: Buffer.concat([Buffer.alloc(32 - value.length), value]), end };
}

/** @param {string[]} args */
function awsCli(args) {
  return execFileSync('aws', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
}
