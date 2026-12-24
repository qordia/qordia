import { createHash } from 'node:crypto';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { newFolders, writeFiles } from '../desk.fixture';
import { Refused } from '../runtime/fetch';
import { ISSUER, PROVENANCE, RELEASE_WORKFLOW, SOURCE, type Signed } from './check';
import { downloaded, signedBy, verifier } from './verify';

const folder = newFolders('verify');
const TAG = 'refs/tags/v0.2.0';
// 146 bytes: from 128, a DER length takes a byte that says how many bytes follow it.
const RUN = `${SOURCE}/actions/runs/${'1'.repeat(100)}`;

/** The extension `1.3.6.1.4.1.57264.1.<n>` of a certificate Fulcio issued, holding `text`. */
function fulcio(n: number, text: string) {
  const bytes = Buffer.from(text);
  const length = bytes.length < 0x80 ? [bytes.length] : [0x81, bytes.length];
  return {
    oid: { id: [1, 3, 6, 1, 4, 1, 57264, 1, n] },
    value: Buffer.from([12, ...length, ...bytes]),
  };
}

const RELEASED = {
  subjectAlternativeName: `${RELEASE_WORKFLOW}@${TAG}`,
  extensions: { issuer: ISSUER },
  oids: [
    fulcio(11, 'github-hosted'),
    fulcio(12, SOURCE),
    fulcio(13, 'c0ffee'),
    fulcio(14, TAG),
    fulcio(21, RUN),
  ],
};

const NOTHING: Signed = {
  issuer: undefined,
  subjectAlternativeName: undefined,
  runner: undefined,
  repository: undefined,
  commit: undefined,
  ref: undefined,
  run: undefined,
};

describe("what a Fulcio certificate's identity says", () => {
  it('names the workflow, runner, repository, commit, ref and run that signed', () => {
    expect(signedBy(RELEASED)).toStrictEqual({
      issuer: ISSUER,
      subjectAlternativeName: `${RELEASE_WORKFLOW}@${TAG}`,
      runner: 'github-hosted',
      repository: SOURCE,
      commit: 'c0ffee',
      ref: TAG,
      run: RUN,
    });
  });

  it('says nothing of what it lacks, or holds as other than text', () => {
    const octets = { ...fulcio(13, 'c0ffee'), value: Buffer.from([4, 1, 0]) };
    expect(signedBy({ oids: [octets] })).toStrictEqual(NOTHING);
    expect(signedBy(undefined)).toStrictEqual(NOTHING);
  });
});

describe("a download of Sigstore's keys, as fetch gives it", () => {
  const ROOT = 'https://tuf.example/2.root.json';

  it('holds the bytes, or the status the server refused it with', async () => {
    const given = await downloaded(ROOT, (url) => Promise.resolve(Buffer.from(url.href)));
    expect([given.status, await given.text()]).toEqual([200, ROOT]);
    const refused = await downloaded(ROOT, (url) => Promise.reject(new Refused(url, 404)));
    expect(refused.status).toBe(404);
  });

  it('fails as the download does', async () => {
    const none = downloaded(ROOT, () => Promise.reject(new Error('no route')));
    await expect(none).rejects.toThrow('no route');
  });
});

describe('a check of files by their attestations', () => {
  it('gives where a file was built, from a file of bundles', async () => {
    const root = folder();
    const digest = createHash('sha256').update('the installer').digest('hex');
    const statement = { predicateType: PROVENANCE, subject: [{ digest: { sha256: digest } }] };
    const payload = Buffer.from(JSON.stringify(statement)).toString('base64');
    writeFiles(root, {
      'qordia.msi': 'the installer',
      'attestations.jsonl': `${JSON.stringify({ dsseEnvelope: { payload } })}\n`,
    });
    const check = await verifier({ bundles: join(root, 'attestations.jsonl'), ref: TAG }, () =>
      Promise.resolve(() => signedBy(RELEASED)),
    );
    expect(await check(join(root, 'qordia.msi'))).toEqual({
      digest,
      built: { ref: TAG, commit: 'c0ffee', run: RUN },
      sboms: [],
    });
  });
});
