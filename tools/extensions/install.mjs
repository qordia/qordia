// The extensions that `pnpm test:extensions` installs with npm beside its desk's manifest, as their
// users would: the three templates, the Rust and .NET ones built and then packed for npm with
// `qordia extension pack`, as their release workflows pack them, and a spy in the desk's folder
// that tells the test its secret. The test builds the CLI first.
import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';

import { notRun } from '../runtime/launch.mjs';
import { npmInstall, packNode } from '../runtime/node.mjs';
import { qordia, run } from '../runtime/programs.mjs';

/** Where the templates are built, kept between runs. */
const BUILT = resolve('target/extension-templates');

/**
 * An extension the test installed: its package, its id, and the file of its program.
 * @typedef {{ source: string, id: string, program: string }} Installed
 */

/**
 * A package that npm packed: its name and its tarball.
 * @typedef {{ name: string, tarball: string }} Packed
 */

/** @typedef {{ node?: string, bin?: Record<string, string> }} Program */

/**
 * Installs the templates' extensions with npm beside the manifest in the folder `desk`, from the
 * packages it writes into `packs`, and copies the spy into `desk`. Returns the extensions, other
 * than the spy: the Node.js template's, the Rust one's, then the .NET one's if it was built.
 * @param {string} desk
 * @param {string} packs
 * @returns {[Installed, Installed, ...Installed[]]}
 */
export function installExtensions(desk, packs) {
  const ours = packNode(packs);
  const rust = rustProgram();
  // Packed for Linux too, which npm leaves out here.
  const both = { 'win32-x64': rust, 'linux-x64': rust };
  const built = [packBinaries('templates/extension-rust', both, packs)];
  const dotnet = dotnetProgram();
  if (dotnet !== undefined) {
    built.push(packBinaries('templates/extension-dotnet', { 'win32-x64': dotnet }, packs));
  }
  const [node] = npmPack([resolve('templates/extension-node')], packs);
  if (node === undefined) throw new Error('npm packed nothing');
  const platforms = built.flatMap((each) => each.platforms);
  const overrides = Object.fromEntries(platforms.map(({ name, tarball }) => [name, tarball]));
  const tarballs = [node, ...built].map(({ tarball }) => tarball);
  npmInstall(desk, tarballs, { ...ours, ...overrides });
  const linux = join(desk, 'node_modules', '@acme', 'pricer-rust-linux-x64');
  if (existsSync(linux)) throw new Error('npm installed the Linux binary on Windows');
  cpSync(resolve('tools/extensions/spy'), join(desk, 'extensions', 'spy'), { recursive: true });
  const [first, ...rest] = built.map(({ name }) => installed(desk, name));
  return [installed(desk, node.name), /** @type {Installed} */ (first), ...rest];
}

/**
 * The extension that npm installed in `desk` as the package `name`, with its program for this
 * computer, which its `qordia-module.json` names as the runtime reads it.
 * @param {string} desk
 * @param {string} name
 * @returns {Installed}
 */
function installed(desk, name) {
  const modules = join(desk, 'node_modules');
  const manifest = readJson(join(modules, name, 'qordia-module.json'));
  const { id, process } = /** @type {{ id: string, process: Program }} */ (manifest);
  const program =
    process.node === undefined
      ? join(modules, process.bin?.['win32-x64'] ?? '')
      : join(modules, name, process.node);
  return { source: name, id, program };
}

/**
 * Packs the extension in the template `folder` with the binaries `bins`, by platform, as its
 * release workflow does, then each of its packages with npm into `packs`. Returns the extension's
 * package, and those of its platforms.
 * @param {string} folder
 * @param {Record<string, string>} bins
 * @param {string} packs
 * @returns {Packed & { platforms: Packed[] }}
 */
function packBinaries(folder, bins, packs) {
  const out = join(packs, basename(folder));
  const args = Object.entries(bins).flatMap(([platform, file]) => ['--bin', `${platform}=${file}`]);
  qordia('extension', 'pack', resolve(folder), '--out', out, ...args);
  const { name } = /** @type {{ name: string }} */ (readJson(join(folder, 'package.json')));
  const all = npmPack(
    readdirSync(out).map((each) => join(out, each)),
    packs,
  );
  const own = all.find((each) => each.name === name);
  if (own === undefined) throw new Error(`qordia extension pack wrote no ${name}`);
  return { ...own, platforms: all.filter((each) => each !== own) };
}

/**
 * Packs the packages in `folders` into `packs` with npm.
 * @param {string[]} folders
 * @param {string} packs
 * @returns {Packed[]}
 */
function npmPack(folders, packs) {
  const args = ['pack', '--json', '--pack-destination', packs, ...folders];
  const json = execFileSync('npm', args, { encoding: 'utf8', shell: true });
  /** @type {unknown} */
  const packed = JSON.parse(json);
  const each = /** @type {{ name: string, filename: string }[]} */ (packed);
  return each.map(({ name, filename }) => ({ name, tarball: join(packs, filename) }));
}

/** Builds the Rust template, and returns its program. */
function rustProgram() {
  const manifest = 'templates/extension-rust/Cargo.toml';
  const args = ['build', '--release', '--locked', '--manifest-path', manifest];
  run('cargo', [...args, '--target-dir', BUILT], '.');
  return join(BUILT, 'release', 'pricer.exe');
}

/**
 * Builds the .NET template in a copy, for the newest .NET this computer has from 9 on, and returns
 * its program; or nothing, and says so, if it has none.
 */
function dotnetProgram() {
  const sdks = spawnSync('dotnet', ['--list-sdks'], { encoding: 'utf8', shell: true }).stdout;
  const majors = [...sdks.matchAll(/^(\d+)\./gm)].map(([, major]) => Number(major));
  const newest = Math.max(0, ...majors);
  if (newest < 9) {
    notRun(
      'Extensions',
      'the .NET template was not built: this computer has no .NET SDK 9 or later.',
    );
    return undefined;
  }
  const [template, copy] = [resolve('templates/extension-dotnet'), join(BUILT, 'dotnet')];
  // As they were, so that MSBuild builds again only what changed. The command line cannot change
  // the project's target, so a computer without .NET 10 gets a copy that names its own.
  const project = (/** @type {string} */ file) => file.endsWith('.csproj');
  cpSync(template, copy, {
    recursive: true,
    preserveTimestamps: true,
    filter: (it) => !project(it),
  });
  let text = readFileSync(join(template, 'Pricer.csproj'), 'utf8');
  if (newest < 10) {
    notRun('Extensions', `the .NET template was built for .NET ${String(newest)}, not 10.`);
    text = text.replace('net10.0', `net${String(newest)}.0`);
  }
  const csproj = join(copy, 'Pricer.csproj');
  if (!existsSync(csproj) || readFileSync(csproj, 'utf8') !== text) writeFileSync(csproj, text);
  run('dotnet', ['publish', '-c', 'Release', '-r', 'win-x64'], copy);
  return join(copy, 'publish', 'pricer.exe');
}

/**
 * The JSON in `file`.
 * @param {string} file
 * @returns {unknown}
 */
function readJson(file) {
  return JSON.parse(readFileSync(file, 'utf8'));
}
