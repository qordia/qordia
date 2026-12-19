// `node tools/release/publish.mjs <artifacts> [--dry-run]`: publishes the release of this commit's
// version from the artifacts of the release workflow in `<artifacts>`: `packages/`, `signed/` and
// `msis/` (docs/adr/0021-releases-and-updates.md). In this order, each step skipping what is done,
// so that a failed run is run again: the GitHub release as a draft, with every file uploaded again
// while it is one; the runtime's npm packages; the release published; then the other packages, the
// CLI and create-qordia last. So no CLI is on npm before the runtime it fetches. Then the site's
// workflow, which writes the channels' files, as a release a workflow publishes starts no other
// workflow. A run of another build than npm has of this version ends before it changes anything.
//
// It needs only Node.js, npm and gh. `--dry-run`, as a pull request's run does, checks every file
// is there, has npm check each package, and says what it would run on GitHub.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';

import { run, systemTar } from '../runtime/programs.mjs';
import { releaseVersion } from './build.mjs';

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
// A pre-release, such as 0.1.0-rc.1, goes to npm's `next` and is a pre-release on GitHub.
const prerelease = version.includes('-');

const runtimes = files('signed/packages', '.tgz');
const others = files('packages/npm', '.tgz');
const last = ['qordia-cli', 'create-qordia'].map((name) => {
  const file = others.find((path) => basename(path) === `${name}-${version}.tgz`);
  if (file === undefined) throw new Error(`packages/npm holds no ${name}-${version}.tgz`);
  return file;
});
const assets = [
  ...files(`signed/mirror/${tag}`, ''),
  ...files('msis', '.msi'),
  ...files('packages/sbom', '.cdx.json'),
];

if (!dry) runtimes.forEach(onNpm);
const release = dry ? undefined : releaseOf();
if (release === undefined) {
  const kind = prerelease ? '--prerelease' : '--latest';
  const title = `Qordia ${version}`;
  github([
    'release',
    'create',
    tag,
    '--draft',
    '--verify-tag',
    kind,
    '--generate-notes',
    '--title',
    title,
  ]);
}
if (release === undefined || release.isDraft) {
  const sums = join(folder, 'SHA256SUMS');
  writeFileSync(sums, assets.map((file) => `${sha256(file)}  ${basename(file)}\n`).join(''));
  github(['release', 'upload', tag, ...assets, sums, '--clobber']);
}
runtimes.forEach(publish);
github(['release', 'edit', tag, '--draft=false']);
others.filter((file) => !last.includes(file)).forEach(publish);
last.forEach(publish);
github(['workflow', 'run', 'site.yml', '--ref', 'main']);
console.log(`${dry ? 'Tried' : 'Published'} Qordia ${version}`);

/**
 * The files in the artifacts' folder `at` whose names end in `ending`, which must hold some.
 * @param {string} at
 * @param {string} ending
 */
function files(at, ending) {
  const found = readdirSync(join(folder, at))
    .filter((name) => name.endsWith(ending))
    .map((name) => join(folder, at, name));
  if (found.length === 0) throw new Error(`${at} holds no ${ending || 'files'}`);
  return found;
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
  const tagged = ['--access', 'public', '--tag', prerelease ? 'next' : 'latest'];
  run('npm', ['publish', file, ...tagged, ...(dry ? ['--dry-run'] : [])], folder);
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
  const listed = JSON.parse(execFileSync('gh', args, { encoding: 'utf8' }));
  const releases = /** @type {{ tagName: string, isDraft: boolean }[]} */ (listed);
  return releases.find(({ tagName }) => tagName === tag);
}

/**
 * Whether npm has the package in the tarball `file` at its version. Fails if npm's is not this
 * file but another build's, which what this run publishes must not stand beside.
 * @param {string} file
 */
function onNpm(file) {
  const spec = npmName(file);
  let held;
  try {
    held = execFileSync('npm', ['view', spec, 'dist.integrity'], {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'pipe'],
      shell: process.platform === 'win32',
    });
  } catch (error) {
    if (String(/** @type {{ stderr?: unknown }} */ (error).stderr).includes('E404')) return false;
    throw error;
  }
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
 * The SHA-256 of the file `file`, in hex.
 * @param {string} file
 */
function sha256(file) {
  return createHash('sha256').update(readFileSync(file)).digest('hex');
}
