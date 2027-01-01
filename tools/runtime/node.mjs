// `@qordia/node`, or a package on it, and the packages of ours it needs, packed as npm would fetch
// them once they are published, for the tests that install it with plain npm.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, join, relative } from 'node:path';

import { run } from './programs.mjs';

/** What a program on the bridge needs of ours. */
const PACKAGES = ['@qordia/node', '@qordia/protocol', '@qordia/sdk-fdc3', '@qordia/platform'];

/**
 * Builds and packs `root`, a package that needs only `@qordia/node` of ours, and the packages it needs
 * into the folder `packs`. Returns the tarball of each, by package name.
 * @param {string} packs
 * @param {string} [root]
 * @returns {Record<string, string>}
 */
export function packNode(packs, root = '@qordia/node') {
  run('pnpm', ['--filter-prod', `${root}...`, 'build'], '.');
  mkdirSync(packs, { recursive: true });
  run('pnpm', ['--filter-prod', `${root}...`, 'pack', '--pack-destination', packs], '.');
  const files = readdirSync(packs);
  const tarball = (/** @type {string} */ name) => {
    const prefix = `${name.slice(1).replace('/', '-')}-`;
    const file = files.find(
      (each) => each.startsWith(prefix) && /^\d/.test(each.slice(prefix.length)),
    );
    if (file === undefined) throw new Error(`pnpm packed no ${name} in ${packs}`);
    return join(packs, file);
  };
  return Object.fromEntries([root, ...PACKAGES].map((name) => [name, tarball(name)]));
}

/**
 * Installs `root`, as `packNode` packs it, with npm in the folder `folder`, as the author of a program
 * does, and copies the programs `scripts` there, which depend on `root` alone. Returns `folder`.
 * @param {string} folder
 * @param {string[]} [scripts]
 * @param {string} [root]
 */
export function installNode(folder, scripts = [], root = '@qordia/node') {
  const { [root]: tarball = '', ...ours } = packNode(join(folder, 'packs'), root);
  npmInstall(folder, [tarball], ours);
  for (const script of scripts) copyFileSync(script, join(folder, basename(script)));
  return folder;
}

/**
 * Installs the `tarballs` with npm in the folder `folder`, a project of its own. npm takes each
 * package they need from `overrides`, its tarball by its name, in place of the registry.
 * @param {string} folder
 * @param {string[]} tarballs
 * @param {Record<string, string>} overrides
 */
export function npmInstall(folder, tarballs, overrides) {
  mkdirSync(folder, { recursive: true });
  const from = (/** @type {string} */ tarball) =>
    `file:${relative(folder, tarball).replaceAll('\\', '/')}`;
  const specs = Object.entries(overrides).map(
    ([name, tarball]) => /** @type {[string, string]} */ ([name, from(tarball)]),
  );
  const project = {
    name: basename(folder),
    private: true,
    type: 'module',
    overrides: Object.fromEntries(specs),
  };
  writeFileSync(join(folder, 'package.json'), JSON.stringify(project, null, 2));
  run('npm', ['install', '--no-audit', '--no-fund', ...tarballs], folder);
}

/**
 * Packs the packages in `folders` into `packs` with npm, which prints them by name since npm 12,
 * and as a list before it.
 * @param {string[]} folders
 * @param {string} packs
 * @returns {{ name: string, tarball: string }[]}
 */
export function npmPack(folders, packs) {
  const args = ['pack', '--json', '--pack-destination', packs, ...folders];
  const json = execFileSync('npm', args, { encoding: 'utf8', shell: true });
  /** @type {unknown} */
  const packed = JSON.parse(json);
  const each = /** @type {Record<string, { name: string, filename: string }>} */ (packed);
  return Object.values(each).map(({ name, filename }) => ({
    name,
    tarball: join(packs, filename),
  }));
}
