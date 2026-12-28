// The licences that a release carries (docs/security/releases.md): ours, and those of the packages
// of others that our programs hold.
//   `node tools/release/notices.mjs --check`       fails unless each of them has its text;
//   `node tools/release/notices.mjs packages`      writes those of our npm packages, to pack;
//   `node tools/release/notices.mjs <service>`     writes those of a service's image, to build.
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { innerTexts, licenceTexts, noticesText, npmNotice } from '../licences.mjs';
import { copilotPackages } from './copilot.mjs';
import { PLATFORMS } from './sboms.mjs';

/** @typedef {import('../licences.mjs').Notice} Notice */

/**
 * A crate as `cargo metadata` gives it.
 * @typedef {{ name: string, version: string, license: string | null, authors: string[], source: string | null, manifest_path: string }} Crate
 */

const FILE = 'THIRD_PARTY_NOTICES.txt';
const OURS = ['LICENSE-APACHE', 'LICENSE-MIT', 'NOTICE'];
const PRELOAD = 'crates/qordia-adapter-tauri/src/generated/preload.notices.json';
const WASM = 'wasm32-unknown-unknown';

/** Our npm packages that hold WebAssembly, by folder, and the crates it is made from. */
const WASM_PACKAGES = {
  cli: ['qordia-adapter-cli-wasm', 'qordia-adapter-wasm'],
  testing: ['qordia-adapter-wasm'],
  theme: ['qordia-adapter-theme-wasm'],
};

/** The services whose images are built from crates. */
const SERVICES = ['qordia-state-server', 'qordia-admin-server'];

/** Crates with no file of their licence, and the crate of the same repository that has it. */
const SAME_REPOSITORY = new Map([['alloc-stdlib', 'alloc-no-stdlib']]);

/**
 * What cargo prints for `args`.
 * @param {string[]} args
 */
function cargo(...args) {
  return execFileSync('cargo', [...args, '--locked'], {
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'inherit'],
  });
}

/** Every crate that `Cargo.lock` names, by its name and version. */
function crates() {
  /** @type {unknown} */
  const parsed = JSON.parse(cargo('metadata', '--format-version', '1'));
  const { packages } = /** @type {{ packages: Crate[] }} */ (parsed);
  return new Map(packages.map((crate) => [`${crate.name} v${crate.version}`, crate]));
}

/**
 * The names and versions of what `roots` are built from for `target`, over the dependencies of the
 * kinds `edges`.
 * @param {string[]} roots
 * @param {string} target
 * @param {string} edges
 */
function tree(roots, target, edges) {
  const packages = roots.flatMap((root) => ['-p', root]);
  const scope = ['--target', target, '--edges', edges];
  const lines = cargo('tree', ...packages, ...scope, '--prefix', 'none', '--format', '{p}');
  const found = lines.split('\n').map((line) => /^\S+ v\S+/.exec(line)?.[0]);
  return [...new Set(found.filter((name) => name !== undefined))];
}

/**
 * The notices of the crates of others in what `roots` make for `target`: those linked into it, and
 * the C code that build dependencies named `*-src` hold.
 * @param {Map<string, Crate>} all
 * @param {string[]} roots
 * @param {string} target
 */
function crateNotices(all, roots, target) {
  const linked = tree(roots, target, 'normal,no-proc-macro');
  const sources = tree(roots, target, 'normal,build').filter((name) => /-src v/.test(name));
  return [...new Set([...linked, ...sources])].flatMap((name) => {
    const crate = all.get(name);
    if (crate === undefined) throw new Error(`cargo metadata has no ${name}`);
    return crate.source === null ? [] : [crateNotice(all, crate)];
  });
}

/**
 * @param {Map<string, Crate>} all
 * @param {Crate} crate
 * @returns {Notice}
 */
function crateNotice(all, crate) {
  const { name, version, license, authors } = crate;
  const licence = license ?? 'see its text';
  const other = SAME_REPOSITORY.get(name);
  const at = [...all.values()].find((it) => it.name === other) ?? crate;
  const folder = dirname(at.manifest_path);
  return {
    name,
    version,
    licence,
    source: `https://crates.io/crates/${name}/${version}`,
    texts: [...licenceTexts(folder, name, licence, authors), ...codeTexts(name, folder)],
  };
}

/**
 * The texts of the licences of the C code in the crate `name`, in `folder`, if it may hold any.
 * @param {string} name
 * @param {string} folder
 */
function codeTexts(name, folder) {
  if (!/-(?:src|sys)$/.test(name)) return [];
  const texts = innerTexts(folder);
  if (name.endsWith('-src') && texts.length === 0) {
    throw new Error(`${name} comes with no licence of its C code: add where it is`);
  }
  return texts;
}

/** The notices of the npm packages in the preload, which `cargo xtask codegen` writes. */
function preloadNotices() {
  /** @type {unknown} */
  const notices = JSON.parse(readFileSync(PRELOAD, 'utf8'));
  return /** @type {Notice[]} */ (notices);
}

/**
 * The notices of the runtime of `platform`, and of the launcher that its MSIs install with it.
 * @param {Map<string, Crate>} all
 * @param {string} platform
 */
function runtimeNotices(all, platform) {
  const built = PLATFORMS[platform];
  if (built === undefined) throw new Error(`${platform} is no platform of the runtime`);
  const launcher = built.msi === undefined ? [] : ['qordia-launcher'];
  const linked = crateNotices(all, ['qordia-shell', ...launcher], built.target);
  return noticesText('The Qordia runtime', [...linked, ...preloadNotices()]);
}

/**
 * The notices of our npm package in the folder `folder`. The CLI's own code has a package too, and
 * its preview of themes has those of the preload.
 * @param {Map<string, Crate>} all
 * @param {keyof typeof WASM_PACKAGES} folder
 */
function packageNotices(all, folder) {
  const linked = crateNotices(all, WASM_PACKAGES[folder], WASM);
  const cli = () => [npmNotice('packages/cli/node_modules/minisearch'), ...preloadNotices()];
  const bundled = folder === 'cli' ? cli() : [];
  return noticesText(`@qordia/${folder}`, [...linked, ...bundled]);
}

/** The notices of the copilot's package. */
const copilotNotices = async () => noticesText('@qordia/copilot', await copilotPackages());

/**
 * @param {Map<string, Crate>} all
 * @param {string} service
 */
function serviceNotices(all, service) {
  return noticesText(service, crateNotices(all, [service], 'x86_64-unknown-linux-gnu'));
}

/**
 * Writes the licences of the runtime of `platform` into the folder `folder`, and returns the
 * settings of `tauri build` that put them among the runtime's resources, in `licenses`.
 * @param {string} platform
 * @param {string} folder
 */
export function runtimeLicences(platform, folder) {
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  for (const file of OURS) cpSync(file, join(folder, file));
  writeFileSync(join(folder, FILE), runtimeNotices(crates(), platform));
  /** @type {Record<string, string>} */
  const resources = {};
  for (const file of [...OURS, FILE]) resources[resolve(folder, file)] = `licenses/${file}`;
  return { bundle: { resources } };
}

const folders = /** @type {(keyof typeof WASM_PACKAGES)[]} */ (Object.keys(WASM_PACKAGES));

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [what = '', ...rest] = process.argv.slice(2);
  const all = crates();
  if (rest.length === 0 && what === '--check') {
    for (const platform of Object.keys(PLATFORMS)) runtimeNotices(all, platform);
    for (const folder of folders) packageNotices(all, folder);
    for (const service of SERVICES) serviceNotices(all, service);
    await copilotNotices();
  } else if (rest.length === 0 && what === 'packages') {
    // pnpm packs the root's into each package that has none.
    writeFileSync(
      'LICENSE',
      OURS.toReversed()
        .map((file) => readFileSync(file, 'utf8'))
        .join('\n'),
    );
    for (const folder of folders) {
      writeFileSync(join('packages', folder, FILE), packageNotices(all, folder));
    }
    writeFileSync(join('packages/copilot', FILE), await copilotNotices());
  } else if (rest.length === 0 && SERVICES.includes(what)) {
    writeFileSync(FILE, serviceNotices(all, what));
  } else {
    console.error('Usage: node tools/release/notices.mjs --check | packages | <service>');
    process.exit(2);
  }
}
