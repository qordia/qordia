// `node tools/release/publish.mjs <artifacts> [--dry-run]`: publishes the release of this commit's
// version from the artifacts of the release workflow in `<artifacts>`: `packages/`, `signed/` and
// `msis/` (docs/adr/0021-releases-and-updates.md). In this order, each step skipping what is done,
// so that a failed run is run again: the GitHub release as a draft with every file, the runtime's
// npm packages, the release published, then the other packages, the CLI and create-qordia last. So
// no CLI is on npm before the runtime it fetches. Then the site's workflow, which writes the
// channels' files, as a release a workflow publishes starts no other workflow.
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

if (dry || !ran('gh', ['release', 'view', tag, '--repo', repository])) {
  const sums = join(folder, 'SHA256SUMS');
  writeFileSync(sums, assets.map((file) => `${sha256(file)}  ${basename(file)}\n`).join(''));
  const kind = prerelease ? '--prerelease' : '--latest';
  const title = `Qordia ${version}`;
  const draft = ['--draft', '--verify-tag', kind, '--generate-notes', '--title', title];
  github(['release', 'create', tag, ...assets, sums, ...draft]);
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
 * version already.
 * @param {string} file
 */
function publish(file) {
  const tar = execFileSync(systemTar(), ['-xOzf', file, 'package/package.json'], {
    encoding: 'utf8',
  });
  /** @type {unknown} */
  const parsed = JSON.parse(tar);
  const { name } = /** @type {{ name: string }} */ (parsed);
  if (!dry && ran('npm', ['view', `${name}@${version}`, 'version'])) {
    console.log(`${name}@${version} is on npm already`);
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
 * Whether the program `program` ends well with `args`, saying nothing.
 * @param {string} program
 * @param {string[]} args
 */
function ran(program, args) {
  try {
    execFileSync(program, args, { stdio: 'ignore', shell: process.platform === 'win32' });
    return true;
  } catch {
    return false;
  }
}

/**
 * The SHA-256 of the file `file`, in hex.
 * @param {string} file
 */
function sha256(file) {
  return createHash('sha256').update(readFileSync(file)).digest('hex');
}
