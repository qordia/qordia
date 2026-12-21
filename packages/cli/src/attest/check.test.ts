import { describe, expect, it } from 'vitest';

import {
  CYCLONEDX,
  ISSUER,
  PROVENANCE,
  RELEASE_WORKFLOW,
  SOURCE,
  type Signed,
  type Verify,
  checkAttested,
} from './check';

const DIGEST = 'a'.repeat(64);
const RUN = `${SOURCE}/actions/runs/7/attempts/1`;
/** What the certificate of a release's attestation says. */
const RELEASED: Signed = {
  issuer: ISSUER,
  subjectAlternativeName: `${RELEASE_WORKFLOW}@refs/tags/v0.2.0`,
  repository: SOURCE,
  runner: 'github-hosted',
  ref: 'refs/tags/v0.2.0',
  commit: 'c0ffee',
  run: RUN,
};

/**
 * A bundle of the statement of `predicateType` about `digest`, whose certificate says `signed`, or
 * which does not verify if `signed` is a string.
 */
function bundle(
  predicateType: string,
  signed: Partial<Signed> | string = {},
  predicate: unknown = {},
  digest = DIGEST,
) {
  const statement = {
    predicateType,
    subject: [{ name: 'f', digest: { sha256: digest } }],
    predicate,
  };
  const payload = Buffer.from(JSON.stringify(statement)).toString('base64');
  return { dsseEnvelope: { payload }, signed };
}

const verify: Verify = (each) => {
  const { signed } = each as { signed: Partial<Signed> | string };
  if (typeof signed === 'string') throw new Error(signed);
  return { ...RELEASED, ...signed };
};

const sbom = {
  specVersion: '1.5',
  metadata: { component: { name: 'qordia-shell' } },
  components: [{}, {}],
};

describe('the attestations of a file', () => {
  it('say where the Release workflow built it from a tag, and which SBOMs describe it', () => {
    const others = [bundle('https://in-toto.io/attestation/release/v0.1', 'not checked')];
    const found = checkAttested(
      DIGEST,
      [...others, bundle(PROVENANCE), bundle(CYCLONEDX, {}, sbom)],
      verify,
    );
    expect(found).toEqual({
      built: { ref: 'refs/tags/v0.2.0', commit: 'c0ffee', run: RUN },
      sboms: [{ name: 'qordia-shell', specVersion: '1.5', components: 2 }],
    });
  });

  it('are refused unless that workflow at a tag, or at the ref asked for, signed them', () => {
    const main = `${RELEASE_WORKFLOW}@refs/heads/main`;
    const other = `${SOURCE}/.github/workflows/ci.yml@refs/tags/v0.2.0`;
    for (const name of [main, other]) {
      const signed = { subjectAlternativeName: name };
      expect(() => checkAttested(DIGEST, [bundle(PROVENANCE, signed)], verify)).toThrow(
        `was signed by ${name}`,
      );
    }
    const atMain = [bundle(PROVENANCE, { subjectAlternativeName: main })];
    expect(checkAttested(DIGEST, atMain, verify, 'refs/heads/main').built.commit).toBe('c0ffee');
    expect(() => checkAttested(DIGEST, [bundle(PROVENANCE)], verify, 'refs/tags/v0.3.0')).toThrow(
      `not by ${RELEASE_WORKFLOW}@refs/tags/v0.3.0`,
    );
  });

  it('are refused unless they verify, signed in Qordia’s repository on GitHub’s runners', () => {
    const refusals: [Partial<Signed> | string, string][] = [
      ['the signature does not match', 'does not verify: the signature does not match'],
      [{ issuer: 'https://elsewhere' }, "was not signed with GitHub's identity"],
      [{ repository: 'https://github.com/someone/qordia' }, 'built in https://github.com/someone'],
      [{ runner: 'self-hosted' }, 'built on a runner self-hosted'],
    ];
    for (const [signed, why] of refusals) {
      expect(() => checkAttested(DIGEST, [bundle(PROVENANCE, signed)], verify)).toThrow(why);
    }
  });

  it('need a provenance that names this file', () => {
    const others = [bundle(PROVENANCE, {}, {}, 'b'.repeat(64)), bundle(CYCLONEDX, {}, sbom)];
    expect(() => checkAttested(DIGEST, others, verify)).toThrow('no attestation names it');
    expect(() => checkAttested(DIGEST, [{ dsseEnvelope: { payload: '!' } }], verify)).toThrow(
      'no attestation names it',
    );
  });
});
