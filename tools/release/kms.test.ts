import { createHash, generateKeyPairSync, sign, verify, type KeyObject } from 'node:crypto';

import { publicJwk } from '@qordia/cli';
import { describe, expect, it } from 'vitest';

import { kmsPublicKey, kmsSigner, rawSignature } from './kms.mjs';

const ARN = 'arn:aws:kms:eu-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab';
const INPUT = Buffer.from('eyJhbGciOiJFUzI1NiJ9.eyJ2ZXJzaW9uIjoiMS4yLjMifQ');

type Pair = { privateKey: KeyObject; publicKey: KeyObject };

function made(curve = 'P-256'): Pair {
  return generateKeyPairSync('ec', { namedCurve: curve });
}

/**
 * The AWS CLI as KMS answers it for the key `pair`, which signs `signed` whatever digest it is
 * sent, so that a test can have it sign something else. It records the arguments of each call.
 */
function fakeAws({ privateKey, publicKey }: Pair, signed = INPUT) {
  const calls: string[][] = [];
  const aws = (args: string[]) => {
    calls.push(args);
    if (args[1] === 'get-public-key') {
      const spki = publicKey.export({ format: 'der', type: 'spki' });
      return JSON.stringify({ PublicKey: spki.toString('base64') });
    }
    const der = sign('sha256', signed, { key: privateKey, dsaEncoding: 'der' });
    return JSON.stringify({ Signature: der.toString('base64') });
  };
  return { aws, calls };
}

function verifies(key: KeyObject, signature: Uint8Array): boolean {
  return verify('sha256', INPUT, { key, dsaEncoding: 'ieee-p1363' }, signature);
}

describe('the release key in KMS', () => {
  it('signs the digest of what it signs, in the region of its ARN, as its key', () => {
    const pair = made();
    const { aws, calls } = fakeAws(pair);
    const signer = kmsSigner(ARN, aws);
    expect(signer.kid).toBe(publicJwk(pair.publicKey).kid);
    expect(publicJwk(kmsPublicKey(ARN, aws))).toEqual(publicJwk(pair.publicKey));
    expect(verifies(pair.publicKey, signer.sign(INPUT))).toBe(true);
    const [, , asked = []] = calls;
    const digest = createHash('sha256').update(INPUT).digest('base64');
    expect(asked).toEqual(expect.arrayContaining(['--message-type', 'DIGEST', digest]));
    expect(asked[asked.indexOf('--region') + 1]).toBe('eu-west-2');
  });

  it('gives no signature that its key does not verify', () => {
    const { aws } = fakeAws(made(), Buffer.from('something else'));
    expect(() => kmsSigner(ARN, aws).sign(INPUT)).toThrow('does not verify');
  });

  it('refuses a key that is not P-256, and what is not the ARN of a KMS key', () => {
    expect(() => kmsSigner(ARN, fakeAws(made('P-384')).aws)).toThrow('is not a P-256 key');
    const { aws } = fakeAws(made());
    for (const arn of ['alias/qordia-release-1', 'arn:aws:s3:eu-west-2:1:key/1']) {
      expect(() => kmsSigner(arn, aws)).toThrow('is not the ARN of a key in KMS');
    }
  });
});

describe("an ECDSA signature's r and s", () => {
  it('are each 32 bytes, padded or with the sign byte of DER taken off', () => {
    const { privateKey, publicKey } = made();
    for (let round = 0; round < 64; round += 1) {
      const der = sign('sha256', INPUT, { key: privateKey, dsaEncoding: 'der' });
      expect(verifies(publicKey, rawSignature(der))).toBe(true);
    }
    const short = rawSignature(Buffer.from([0x30, 6, 2, 1, 5, 2, 1, 7]));
    expect(short).toEqual(
      Buffer.concat([Buffer.alloc(31), Buffer.of(5), Buffer.alloc(31), Buffer.of(7)]),
    );
  });

  it('are refused from what is not a DER signature of P-256', () => {
    const malformed = [
      [0x31, 6, 2, 1, 5, 2, 1, 7],
      [0x30, 6, 2, 1, 5, 2, 2, 7],
      [0x30, 3, 2, 1, 5],
    ];
    for (const bytes of malformed) {
      expect(() => rawSignature(Buffer.from(bytes))).toThrow('not an ECDSA signature');
    }
    const r = [2, 33, 1, ...Array<number>(32).fill(1)];
    expect(() => rawSignature(Buffer.from([0x30, 70, ...r, ...r]))).toThrow(
      'not a P-256 signature',
    );
  });
});
