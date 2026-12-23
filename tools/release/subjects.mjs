// `node tools/release/subjects.mjs <release>`: what the attestations of the release of this
// commit's version are of, from the release workflow's artifacts in `<release>`: `packages/`,
// `signed/` and `msis/` (docs/security/releases.md). It writes into `<release>/subjects/`
// `SHA256SUMS`, `all.sha256`, each SBOM in `sboms/` with `<kind>.sha256`, as sha256sum lists
// files, and the release's one archive of `sboms/`, and prints, for $GITHUB_OUTPUT, `kinds=` and
// the kinds to attest as JSON.
import { createHash } from 'node:crypto';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { tar } from '../runtime/programs.mjs';
import { releaseVersion } from './build.mjs';
import { SCOPES, msiName } from './msi.mjs';
import { NPM_SBOM, PLATFORMS, launcherSbom, runtimeSbom } from './sboms.mjs';

/**
 * The files of the release of `version` in `release`: `assets`, those of the GitHub release, which
 * hold the SBOMs in one file, `archive`, so that people choosing a file see one; `sums`, where
 * `SHA256SUMS` of them is; `attested`, those, `SHA256SUMS` and every npm package of ours but the
 * runtime's, which are assets; and `sboms`, each SBOM with the files it describes. A platform whose
 * runtime was not built, as Linux while it fails, has no SBOM in the release.
 * @param {string} release
 * @param {string} version
 */
export function subjects(release, version) {
  const published = listed(release, `signed/mirror/v${version}`, '');
  const policy = one(listed(release, 'packages/policy', '.zip'), `qordia-policy-${version}.zip`);
  const msis = listed(release, 'msis', '.msi');
  const npm = listed(release, 'packages/npm', '.tgz');
  const sbom = (/** @type {string} */ name) => join(release, 'packages/sbom', name);
  const sboms = new Map([[sbom(NPM_SBOM), npm]]);
  for (const [platform, { msi }] of Object.entries(PLATFORMS)) {
    const [runtime] = named(published, `qordia-runtime-${platform}-${version}.tgz`);
    if (runtime === undefined) continue;
    const installers =
      msi === undefined
        ? []
        : SCOPES.map((scope) => one(msis, `${msiName(version, msi, scope)}.msi`));
    sboms.set(sbom(runtimeSbom(platform)), [runtime, ...installers]);
    if (msi !== undefined) sboms.set(sbom(launcherSbom(msi)), installers);
  }
  const missing = [...sboms.keys()]
    .filter((file) => !existsSync(file))
    .map((file) => basename(file));
  if (missing.length > 0) throw new Error(`packages/sbom holds no ${missing.join(', ')}`);
  const archive = join(release, 'subjects', `qordia-sboms-${version}.tar.gz`);
  const assets = [...published, policy, ...msis, archive];
  const sums = join(release, 'subjects', 'SHA256SUMS');
  return { assets, sums, attested: [...assets, sums, ...npm], sboms, archive };
}

/**
 * The files in the folder `at` of `release` whose names end in `ending`, which must hold some.
 * @param {string} release
 * @param {string} at
 * @param {string} ending
 */
export function listed(release, at, ending) {
  const found = readdirSync(join(release, at))
    .filter((name) => name.endsWith(ending))
    .sort()
    .map((name) => join(release, at, name));
  if (found.length === 0) throw new Error(`${at} holds no ${ending || 'files'}`);
  return found;
}

/**
 * Of `files`, those named `name`.
 * @param {string[]} files
 * @param {string} name
 */
function named(files, name) {
  return files.filter((file) => basename(file) === name);
}

/**
 * Of `files`, the one named `name`, which must be there.
 * @param {string[]} files
 * @param {string} name
 */
function one(files, name) {
  const [file] = named(files, name);
  if (file === undefined) throw new Error(`the release holds no ${name}`);
  return file;
}

/** @type {Map<string, string>} Each file's SHA-256, in hex, by its path: most are listed twice. */
const digests = new Map();

/**
 * `files` as sha256sum lists them: a line each, of the hash, two spaces and the name.
 * @param {string[]} files
 */
function checksums(files) {
  const digest = (/** @type {string} */ file) => {
    const known =
      digests.get(file) ?? createHash('sha256').update(readFileSync(file)).digest('hex');
    digests.set(file, known);
    return known;
  };
  return files.map((file) => `${digest(file)}  ${basename(file)}\n`).join('');
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [release, ...rest] = process.argv.slice(2);
  if (release === undefined || rest.length > 0) {
    console.error('Usage: node tools/release/subjects.mjs <release>');
    process.exit(2);
  }
  const { assets, sums, attested, sboms, archive } = subjects(resolve(release), releaseVersion());
  const out = dirname(sums);
  const kept = join(out, 'sboms');
  mkdirSync(kept, { recursive: true });
  const kinds = ['all'];
  for (const [sbom, files] of sboms) {
    const kind = basename(sbom, '.cdx.json');
    copyFileSync(sbom, join(kept, basename(sbom)));
    writeFileSync(join(out, `${kind}.sha256`), checksums(files));
    kinds.push(kind);
  }
  tar(out, 'sboms', archive);
  writeFileSync(sums, checksums(assets));
  writeFileSync(join(out, 'all.sha256'), checksums(attested));
  console.log(`kinds=${JSON.stringify(kinds)}`);
}
