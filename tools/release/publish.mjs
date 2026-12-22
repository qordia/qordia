// `node tools/release/publish.mjs <artifacts> [--dry-run]`: publishes the release of this commit's
// version from the artifacts of the release workflow in `<artifacts>`: `packages/`, `signed/`,
// `msis/`, `subjects/` and `attestations/` (docs/adr/0021-releases-and-updates.md). In this
// order, each step skipping what is done, so that a failed run is run again: the GitHub release as
// a draft, with every file uploaded again while it is one, `SHA256SUMS` and `attestations.jsonl`
// too, and `notes.md` above GitHub's notes; the runtime's npm packages; the release published; then
// the other packages, the CLI and create-qordia last, once npm serves every package before them, so
// no CLI is on npm before what it needs. Then, once npm serves those too, the site's workflow, which
// writes the channels' files, as a release a workflow publishes starts no other workflow. A run of
// another build than npm has of this version ends before it changes anything.
//
// It needs only Node.js, npm and gh. `--dry-run`, as a pull request's run does, checks every file
// is there, has npm check each package, and says what it would run on GitHub.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';

import { poll } from '../runtime/devtools.mjs';
import { run, systemTar } from '../runtime/programs.mjs';
import { releaseVersion } from './build.mjs';
import { listed, subjects } from './subjects.mjs';

const [artifacts, flag, ...rest] = process.argv.slice(2);
if (artifacts === undefined || rest.length > 0 || (flag !== undefined && flag !== '--dry-run')) {
  console.error('Usage: node tools/release/publish.mjs <artifacts> [--dry-run]');
  process.exit(2);
}
const dry = flag === '--dry-run';
const folder = resolve(artifacts);
const version = releaseVersion();
const tag = `v${version}`;
const repository = process.env['GITHUB_REPOSITORY'] ?? 'qordia/qordia';
// A pre-release, such as 0.1.0-rc.1, is a pre-release on GitHub, and goes to npm's `next` (npmTag).
const prerelease = version.includes('-');

const runtimes = listed(folder, 'signed/packages', '.tgz');
const others = listed(folder, 'packages/npm', '.tgz');
const last = ['qordia-cli', 'create-qordia'].map((name) => {
  const file = others.find((path) => basename(path) === `${name}-${version}.tgz`);
  if (file === undefined) throw new Error(`packages/npm holds no ${name}-${version}.tgz`);
  return file;
});
const { assets, sums } = subjects(folder, version);
const bundles = join(folder, 'attestations', 'attestations.jsonl');

if (!dry) {
  checkTrusted([...runtimes, ...others]);
  [...runtimes, ...others].forEach(onNpm);
}
const release = dry ? undefined : releaseOf();
if (release === undefined) {
  const kind = prerelease ? '--prerelease' : '--latest';
  const title = `Qordia ${version}`;
  const notes = join(folder, 'notes.md');
  const template = readFileSync(new URL('notes.md', import.meta.url), 'utf8');
  writeFileSync(notes, template.replaceAll('<version>', version));
  github([
    'release',
    'create',
    tag,
    '--draft',
    '--verify-tag',
    kind,
    '--notes-file',
    notes,
    '--generate-notes',
    '--title',
    title,
  ]);
}
if (release === undefined || release.isDraft) {
  github(['release', 'upload', tag, ...assets, sums, bundles, '--clobber']);
}
runtimes.forEach(publish);
github(['release', 'edit', tag, '--draft=false']);
const libraries = others.filter((file) => !last.includes(file));
libraries.forEach(publish);
await served([...runtimes, ...libraries]);
last.forEach(publish);
await served(last);
github(['workflow', 'run', 'site.yml', '--ref', 'main']);
console.log(`${dry ? 'Tried' : 'Published'} Qordia ${version}`);

/**
 * Waits until npm serves the packages in the tarballs `files`: npm adds a version a minute or more
 * after `npm publish` returns, and not in the order they were published.
 * @param {string[]} files
 */
async function served(files) {
  if (dry) return;
  for (const spec of files.map(npmName)) {
    const own = spec.slice(spec.lastIndexOf('@') + 1);
    const check = () => Promise.resolve(npmView(spec, 'version')?.trim() === own || undefined);
    await poll(check, 10 * 60_000, `npm did not serve ${spec}`, 15_000);
  }
}

/**
 * Publishes the npm package in the tarball `file` with the tag of the release, unless npm has its
 * version already, as a package with no changeset since the last release keeps its version.
 * @param {string} file
 */
function publish(file) {
  if (!dry && onNpm(file)) {
    console.log(`${npmName(file)} is on npm already`);
    return;
  }
  const tagged = ['--access', 'public', '--tag', npmTag(file)];
  run('npm', ['publish', file, ...tagged, ...(dry ? ['--dry-run'] : [])], folder);
}

/**
 * The npm tag to publish the package in the tarball `file` with: `latest`, which `npx` takes, or
 * `next` for a pre-release once npm has a stable version of the package. Until then a pre-release
 * is `latest` too, as npm made the first one, so that `npx` takes the newest.
 * @param {string} file
 */
function npmTag(file) {
  if (!prerelease) return 'latest';
  const latest = npmView(packageName(file), 'dist-tags.latest')?.trim();
  return latest !== undefined && !latest.includes('-') ? 'next' : 'latest';
}

/**
 * Runs gh with `args` on the repository, or in a dry run says it would.
 * @param {string[]} args
 */
function github(args) {
  const all = [...args, '--repo', repository];
  if (dry) {
    console.log(
      `Would run: gh ${all.map((arg) => (arg.startsWith(folder) ? basename(arg) : arg)).join(' ')}`,
    );
  } else {
    run('gh', all, folder);
  }
}

/**
 * The GitHub release of the tag, drafts too, if there is one. Any failure of gh ends the run, which
 * would otherwise make a second draft of the tag.
 */
function releaseOf() {
  const args = [
    'release',
    'list',
    '--repo',
    repository,
    '--limit',
    '100',
    '--json',
    'tagName,isDraft',
  ];
  /** @type {unknown} */
  const parsed = JSON.parse(execFileSync('gh', args, { encoding: 'utf8' }));
  const releases = /** @type {{ tagName: string, isDraft: boolean }[]} */ (parsed);
  return releases.find(({ tagName }) => tagName === tag);
}

/**
 * Whether npm has the package in the tarball `file` at its version. Fails if npm's is not this
 * file but another build's of this release's version, which what this run publishes must not stand
 * beside.
 * @param {string} file
 */
function onNpm(file) {
  const spec = npmName(file);
  const held = npmView(spec, 'dist.integrity');
  if (held === undefined) return false;
  // A package with no changeset since an earlier release keeps that release's version, and npm has
  // that release's build: packed again, its `workspace:` dependencies name newer versions.
  if (!spec.endsWith(`@${version}`)) return true;
  const integrity = `sha512-${createHash('sha512').update(readFileSync(file)).digest('base64')}`;
  if (held.trim() !== integrity) {
    throw new Error(
      `npm has ${spec} from another build. Run again only the failed jobs of the run that ` +
        'published it.',
    );
  }
  return true;
}

/**
 * Fails, before anything is published, if npm has not the package of one of the tarballs `files`:
 * npm trusts the workflow only for a package it has, so a new one's first version is published by
 * hand (docs/security/releases.md).
 * @param {string[]} files
 */
function checkTrusted(files) {
  const names = files.map(packageName);
  const missing = names.filter((name) => npmView(name, 'name') === undefined);
  if (missing.length === 0) return;
  throw new Error(
    `npm has no ${missing.join(', ')}: publish the first version of a new package by hand and ` +
      'have it trust this workflow (docs/security/releases.md), then run this again',
  );
}

/**
 * What npm says of the `field` of `spec`, or undefined if it has no such package or version.
 * @param {string} spec
 * @param {string} field
 */
function npmView(spec, field) {
  try {
    return execFileSync('npm', ['view', spec, field], {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'pipe'],
      shell: process.platform === 'win32',
    });
  } catch (error) {
    if (String(/** @type {{ stderr?: unknown }} */ (error).stderr).includes('E404'))
      return undefined;
    throw error;
  }
}

/**
 * The npm package in the tarball `file`, as `<name>@<version>`.
 * @param {string} file
 */
function npmName(file) {
  const tar = execFileSync(systemTar(), ['-xOzf', file, 'package/package.json'], {
    encoding: 'utf8',
  });
  /** @type {unknown} */
  const parsed = JSON.parse(tar);
  const { name, version: own } = /** @type {{ name: string, version: string }} */ (parsed);
  return `${name}@${own}`;
}

/**
 * The name of the npm package in the tarball `file`.
 * @param {string} file
 */
function packageName(file) {
  return npmName(file).replace(/@[^@]+$/, '');
}
