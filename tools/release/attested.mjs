// `node tools/release/attested.mjs <release>`: gathers the attestations of the release in
// `<release>`, from the attest jobs' artifacts `attestation-*/`, into
// `attestations/attestations.jsonl`, and checks with `gh attestation verify`, from GitHub and then
// from that file, the provenance of every file subjects.mjs lists and the SBOM of every file one
// describes. `attested.mjs --cli <release>` checks them both ways again with `qordia verify`, as
// npm installs it from the release's packages, with dependencies from the public registry: run it
// once the attestations are uploaded. `attested.mjs oci://<image>@<digest>` checks an image's
// provenance in its registry. Each must be of the release workflow of this repository at this ref
// and commit, on GitHub's runners. It needs gh, and GH_TOKEN.
import { execFile } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';

import { serveRegistry } from '../create/registry.mjs';
import { run } from '../runtime/programs.mjs';
import { releaseVersion } from './build.mjs';
import { listed, subjects } from './subjects.mjs';

const args = process.argv.slice(2);
const cli = args[0] === '--cli';
const [subject, ...rest] = cli ? args.slice(1) : args;
if (subject === undefined || rest.length > 0) {
  console.error(
    'Usage: node tools/release/attested.mjs [--cli] <release> | oci://<image>@<digest>',
  );
  process.exit(2);
}
const at = (/** @type {string} */ name) => {
  const value = process.env[name];
  if (value === undefined) throw new Error(`${name} is not set: run this in the release workflow`);
  return value;
};
const repository = at('GITHUB_REPOSITORY');
const signer = [
  '--repo',
  repository,
  '--signer-workflow',
  `${repository}/.github/workflows/release.yml`,
  '--source-ref',
  at('GITHUB_REF'),
  '--source-digest',
  at('GITHUB_SHA'),
  '--deny-self-hosted-runners',
];
/** Runs `gh attestation verify` with `args` and the signer's checks. */
function verify(/** @type {string[]} */ ...args) {
  run('gh', ['attestation', 'verify', ...args, ...signer], '.');
}

if (subject.startsWith('oci://')) {
  verify(subject);
} else if (cli) {
  const folder = resolve(subject);
  const bundles = join(folder, 'attestations', 'attestations.jsonl');
  const { attested } = subjects(folder, releaseVersion());
  const program = await installCli(join(folder, 'packages', 'npm'));
  for (const from of [[], ['--bundle', bundles]]) {
    run(
      process.execPath,
      [program, 'verify', '--source-ref', at('GITHUB_REF'), ...from, ...attested],
      '.',
    );
  }
  console.log(
    `qordia verify checked all ${String(attested.length)} files, from GitHub and ${bundles}`,
  );
} else {
  const folder = resolve(subject);
  const bundles = gather(folder);
  const { attested, sboms } = subjects(folder, releaseVersion());
  const described = new Set([...sboms.values()].flat());
  for (const from of [[], ['--bundle', bundles]]) {
    for (const file of attested) verify(file, ...from);
    for (const file of described)
      verify(file, '--predicate-type', 'https://cyclonedx.org/bom', ...from);
  }
  console.log(
    `GitHub and ${bundles} hold the attestations of all ${String(attested.length)} files`,
  );
}

/**
 * Installs `@qordia/cli` with npm from the packages in `packs`, as a release publishes them, and
 * says where its program is. No package's scripts run.
 * @param {string} packs
 */
async function installCli(packs) {
  const into = mkdtempSync(join(tmpdir(), 'qordia-verify-'));
  const registry = await serveRegistry(packs);
  try {
    await promisify(execFile)(
      'npm',
      [
        'install',
        '--prefix',
        into,
        '--no-save',
        '--omit=optional',
        '--ignore-scripts',
        '@qordia/cli',
      ],
      {
        env: { ...process.env, npm_config_registry: registry.url },
        shell: process.platform === 'win32',
      },
    );
  } finally {
    await registry.stop();
  }
  return join(into, 'node_modules', '@qordia', 'cli', 'dist', 'cli.js');
}

/**
 * Gathers the bundles in the folders `attestation-*` of `folder` into one file, one a line, and
 * says where it is.
 * @param {string} folder
 */
function gather(folder) {
  const kinds = readdirSync(folder).filter((name) => name.startsWith('attestation-'));
  if (kinds.length === 0) throw new Error(`${folder} holds no attestation-* folders`);
  const lines = kinds.flatMap((kind) =>
    listed(folder, kind, '').map((file) => `${readFileSync(file, 'utf8').trimEnd()}\n`),
  );
  mkdirSync(join(folder, 'attestations'), { recursive: true });
  const bundles = join(folder, 'attestations', 'attestations.jsonl');
  writeFileSync(bundles, lines.join(''));
  return bundles;
}
