import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';

import { systemTar } from '../runtime/programs.mjs';
import { releaseVersion } from './build.mjs';
import { subjects } from './subjects.mjs';

const VERSION = releaseVersion();
const release = mkdtempSync(join(tmpdir(), 'qordia-subjects-'));
afterAll(() => {
  rmSync(release, { recursive: true, force: true });
});

/** Writes the files `names` into the folder `at` of the release, each holding its name. */
function write(at: string, ...names: string[]): void {
  mkdirSync(join(release, at), { recursive: true });
  for (const name of names) writeFileSync(join(release, at, name), name);
}

// A release whose Linux runtime failed to build, though its SBOM was written.
write(
  `signed/mirror/v${VERSION}`,
  `qordia-runtime-${VERSION}.json`,
  `qordia-runtime-${VERSION}.json.jws`,
  `qordia-runtime-win32-x64-${VERSION}.tgz`,
  `qordia-runtime-darwin-universal-${VERSION}.tgz`,
);
write('msis', `qordia-${VERSION}-x64.msi`, `qordia-${VERSION}-x64-user.msi`);
write('packages/policy', `qordia-policy-${VERSION}.zip`);
write('packages/npm', `qordia-cli-${VERSION}.tgz`, `qordia-theme-${VERSION}.tgz`);
write(
  'packages/sbom',
  'npm.cdx.json',
  'qordia-runtime-win32-x64.cdx.json',
  'qordia-runtime-darwin-universal.cdx.json',
  'qordia-runtime-linux-x64.cdx.json',
  'qordia-launcher-win32-x64.cdx.json',
);

const names = (files: Iterable<string>) => [...files].map((file) => basename(file)).sort();
const sha256 = (text: string | Buffer) => createHash('sha256').update(text).digest('hex');

describe('what a release attests', () => {
  const found = subjects(release, VERSION);

  it('is every file of the GitHub release, SHA256SUMS of them and every npm package', () => {
    const assets = [
      `qordia-runtime-${VERSION}.json`,
      `qordia-runtime-${VERSION}.json.jws`,
      `qordia-runtime-win32-x64-${VERSION}.tgz`,
      `qordia-runtime-darwin-universal-${VERSION}.tgz`,
      `qordia-policy-${VERSION}.zip`,
      `qordia-${VERSION}-x64.msi`,
      `qordia-${VERSION}-x64-user.msi`,
      `qordia-sboms-${VERSION}.tar.gz`,
    ];
    expect(names(found.assets)).toEqual(assets.sort());
    const npm = [`qordia-cli-${VERSION}.tgz`, `qordia-theme-${VERSION}.tgz`];
    expect(names(found.attested)).toEqual([...assets, 'SHA256SUMS', ...npm].sort());
  });

  it('is, for each SBOM, the files it describes, and no SBOM of no file', () => {
    const described = Object.fromEntries(
      [...found.sboms].map(([sbom, files]) => [basename(sbom), names(files)]),
    );
    const msis = [`qordia-${VERSION}-x64-user.msi`, `qordia-${VERSION}-x64.msi`];
    expect(described).toEqual({
      'npm.cdx.json': [`qordia-cli-${VERSION}.tgz`, `qordia-theme-${VERSION}.tgz`],
      'qordia-runtime-win32-x64.cdx.json': [...msis, `qordia-runtime-win32-x64-${VERSION}.tgz`],
      'qordia-runtime-darwin-universal.cdx.json': [
        `qordia-runtime-darwin-universal-${VERSION}.tgz`,
      ],
      'qordia-launcher-win32-x64.cdx.json': msis,
    });
  });

  it('fails without the SBOM of a platform that was built', () => {
    rmSync(join(release, 'packages/sbom/qordia-launcher-win32-x64.cdx.json'));
    expect(() => subjects(release, VERSION)).toThrow(
      'packages/sbom holds no qordia-launcher-win32-x64.cdx.json',
    );
  });
});

describe('what subjects.mjs writes', () => {
  // Run as the tests are collected, before the one above takes an SBOM away.
  const printed = execFileSync(process.execPath, ['tools/release/subjects.mjs', release], {
    encoding: 'utf8',
  });
  const out = join(release, 'subjects');

  it('is what each attestation is of, as sha256sum lists files, with the kinds to attest', () => {
    expect(printed.trim()).toBe(
      'kinds=["all","npm","qordia-runtime-win32-x64","qordia-launcher-win32-x64",' +
        '"qordia-runtime-darwin-universal"]',
    );
    const launcher = readFileSync(join(out, 'qordia-launcher-win32-x64.sha256'), 'utf8');
    expect(launcher).toBe(
      [`qordia-${VERSION}-x64.msi`, `qordia-${VERSION}-x64-user.msi`]
        .map((name) => `${sha256(name)}  ${name}\n`)
        .join(''),
    );
    const sums = readFileSync(join(out, 'SHA256SUMS'), 'utf8');
    expect(readFileSync(join(out, 'all.sha256'), 'utf8')).toContain(
      `${sha256(sums)}  SHA256SUMS\n`,
    );
  });

  it('is one archive of the SBOMs the release holds, which SHA256SUMS lists', () => {
    const archive = join(out, `qordia-sboms-${VERSION}.tar.gz`);
    const held = execFileSync(systemTar(), ['-tzf', archive], { encoding: 'utf8' })
      .split(/\r?\n/)
      .filter((name) => name.endsWith('.json'));
    expect(held.sort()).toEqual([
      'sboms/npm.cdx.json',
      'sboms/qordia-launcher-win32-x64.cdx.json',
      'sboms/qordia-runtime-darwin-universal.cdx.json',
      'sboms/qordia-runtime-win32-x64.cdx.json',
    ]);
    expect(readFileSync(join(out, 'SHA256SUMS'), 'utf8')).toContain(
      `${sha256(readFileSync(archive))}  qordia-sboms-${VERSION}.tar.gz\n`,
    );
  });
});
