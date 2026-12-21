/**
 * Where a file's attestations come from: GitHub, which keeps those of Qordia's repository by each
 * file's SHA-256, or a file of bundles, one a line, as a release's `attestations.jsonl`.
 */
import { pathToFileURL } from 'node:url';

import { Refused, download } from '../runtime/fetch';
import { REPOSITORY } from '../runtime/resolve';
import { asArray, field } from './json';
import { unsnap } from './snappy';

const ATTESTATIONS = `https://api.github.com/repos/${REPOSITORY}/attestations/`;
/** The most bytes of GitHub's list of a file's attestations, of one bundle, and of a file of them. */
const MOST = 64 * 1024 * 1024;

/**
 * The bundles of the attestations GitHub keeps of the file whose SHA-256 is `digest`, asked for
 * with the token in `GH_TOKEN` or `GITHUB_TOKEN`, if one is set: GitHub answers 60 questions an
 * hour from a computer without one.
 */
export async function fromGitHub(
  digest: string,
  env: NodeJS.ProcessEnv = process.env,
  get: typeof download = download,
): Promise<unknown[]> {
  const token = env['GH_TOKEN'] ?? env['GITHUB_TOKEN'] ?? '';
  const headers = {
    accept: 'application/vnd.github+json',
    'user-agent': 'qordia-cli',
    ...(token === '' ? {} : { authorization: `Bearer ${token}` }),
  };
  const url = new URL(`${ATTESTATIONS}sha256:${digest}?per_page=100`);
  let answer;
  try {
    answer = JSON.parse((await get(url, MOST, headers)).toString('utf8')) as unknown;
  } catch (error) {
    // What GitHub answers while the repository has no attestation of any file.
    if (error instanceof Refused && error.status === 404) return [];
    throw error;
  }
  return Promise.all(
    asArray(field(answer, 'attestations')).map(async (each) => {
      const bundle = field(each, 'bundle');
      if (typeof bundle === 'object' && bundle !== null) return bundle;
      const url = new URL(String(field(each, 'bundle_url')));
      if (url.protocol !== 'https:') throw new Error(`GitHub named a bundle at ${url.href}`);
      const packed = await get(url, MOST);
      return JSON.parse(unsnap(packed, MOST).toString('utf8')) as unknown;
    }),
  );
}

/** The bundles in the file `path`, one a line. */
export async function fromFile(path: string): Promise<unknown[]> {
  const text = (await download(pathToFileURL(path), MOST)).toString('utf8');
  const lines = text.split('\n').filter((line) => line.trim() !== '');
  return lines.map((line) => JSON.parse(line) as unknown);
}
