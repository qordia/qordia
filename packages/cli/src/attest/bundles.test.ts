import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { newFolders, writeFiles } from '../desk.fixture';
import { Refused } from '../runtime/fetch';
import { REPOSITORY } from '../runtime/resolve';
import { fromFile, fromGitHub } from './bundles';

const folder = newFolders('bundles');

describe('a file of bundles', () => {
  it('holds one a line', async () => {
    const root = folder();
    writeFiles(root, { 'lines.jsonl': '{"mediaType":"a"}\n{"mediaType":"b"}\n\n' });
    expect(await fromFile(join(root, 'lines.jsonl'))).toEqual([
      { mediaType: 'a' },
      { mediaType: 'b' },
    ]);
  });
});

const DIGEST = 'ab'.repeat(32);
const LIST = `https://api.github.com/repos/${REPOSITORY}/attestations/sha256:${DIGEST}?per_page=100`;
const BUNDLE = 'https://tmp-attestations.github.com/bundle';

/** A GitHub that answers each URL with the bytes `answers` gives it, or refuses with a status. */
function github(answers: Readonly<Record<string, string | number | Buffer>>) {
  const asked: { url: string; headers: Readonly<Record<string, string>> }[] = [];
  const get = (url: URL, _most: number, headers: Readonly<Record<string, string>> = {}) => {
    asked.push({ url: url.href, headers });
    const answer = answers[url.href];
    if (answer === undefined) return Promise.reject(new Error(`nothing is at ${url.href}`));
    if (typeof answer === 'number') return Promise.reject(new Refused(url, answer));
    return Promise.resolve(typeof answer === 'string' ? Buffer.from(answer) : answer);
  };
  return { get, asked };
}

describe("GitHub's attestations of a file", () => {
  it('gives each bundle, whole in the list or at its URL in snappy', async () => {
    const json = '{"mediaType":"b"}';
    const { get, asked } = github({
      [LIST]: JSON.stringify({
        attestations: [{ bundle: { mediaType: 'a' } }, { bundle_url: BUNDLE }],
      }),
      // One literal: the length, then a tag of the literal's length less one.
      [BUNDLE]: Buffer.from([json.length, (json.length - 1) << 2, ...Buffer.from(json)]),
    });
    expect(await fromGitHub(DIGEST, {}, get)).toEqual([{ mediaType: 'a' }, { mediaType: 'b' }]);
    expect(asked.map(({ url }) => url)).toEqual([LIST, BUNDLE]);
    expect(asked[0]?.headers).not.toHaveProperty('authorization');
  });

  it('asks with the token GH_TOKEN holds, or else GITHUB_TOKEN', async () => {
    for (const [env, token] of [
      [{ GH_TOKEN: 'one', GITHUB_TOKEN: 'two' }, 'one'],
      [{ GITHUB_TOKEN: 'two' }, 'two'],
    ] as const) {
      const { get, asked } = github({ [LIST]: '{}' });
      expect(await fromGitHub(DIGEST, env, get)).toEqual([]);
      expect(asked[0]?.headers['authorization']).toBe(`Bearer ${token}`);
    }
  });

  it('gives none while the repository has no attestation, and fails on any other refusal', async () => {
    expect(await fromGitHub(DIGEST, {}, github({ [LIST]: 404 }).get)).toEqual([]);
    await expect(fromGitHub(DIGEST, {}, github({ [LIST]: 500 }).get)).rejects.toThrow(
      `${LIST} answered 500`,
    );
  });

  it('refuses a bundle that is not on HTTPS', async () => {
    const plain = 'http://tmp-attestations.github.com/bundle';
    const list = JSON.stringify({ attestations: [{ bundle_url: plain }] });
    await expect(fromGitHub(DIGEST, {}, github({ [LIST]: list }).get)).rejects.toThrow(
      `GitHub named a bundle at ${plain}`,
    );
  });
});
