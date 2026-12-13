/** `qordia add theme`: checks a theme from npm, then installs it beside a desk's manifest. */
import {
  accessSync,
  constants,
  existsSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

import {
  type ThemeReport,
  checkPackageJson,
  validateFolder,
  validateTarball,
} from '@qordia/theme/engine';

import { type Npm, npm } from './npm';
import { signatureOf } from './sign';
import { issueLines } from './theme';

/**
 * An npm package's name, as a desk's manifest takes it (`is_package_name` in qordia-manifest), each
 * part starting with a letter or a digit so npm never reads it as an option, then, after `@`, what
 * {@link WANTED} takes. Nothing else, such as a path or a URL: on Windows npm runs in a shell,
 * which would read more into other characters.
 */
const PACKAGE = /^((?:@[a-z0-9][a-z0-9._~-]*\/)?[a-z0-9][a-z0-9._~-]*)(?:@(.*))?$/;
const PACKAGE_NAME_BYTES = 214;
/** A version, a tag, or a range of only these characters. */
const WANTED = /^[0-9A-Za-z][\w.+-]*$/;
/** One exact version, as npm's registry lists it. */
const EXACT = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;

/** Files that show another package manager keeps a folder's packages. */
const OTHER_MANAGERS = ['pnpm-lock.yaml', 'pnpm-workspace.yaml', 'yarn.lock'];

/** A desk's manifest, as far as the command reads it. */
type Desk = Record<string, unknown> & { theme?: Record<string, unknown> };

/** What npm's registry lists of one version of a package. */
interface Listing {
  name: string;
  version: string;
  integrity: string;
  /** All it lists, as npm prints it. */
  said: string;
}

/**
 * Checks the theme `spec` from npm, as `qordia theme validate` checks a folder, with what npm's
 * registry says of it. A theme the check refuses changes nothing. Otherwise the version checked is
 * installed beside the desk's manifest at `manifest`, where npm keeps the desk's packages, and once
 * it is checked again there, the manifest's `theme.source` names it. npm runs no install script.
 * Gives what the check found and what was done, and whether the theme was added.
 */
export async function addTheme(
  spec: string,
  manifest: string,
  run: Npm = npm,
): Promise<{ text: string; added: boolean }> {
  const name = packageName(spec);
  const path = realpathSync(manifest);
  const desk = deskAt(path);
  accessSync(path, constants.W_OK);
  const folder = dirname(path);
  const prefix = npmFolder(folder, run);
  const listing = listed(spec, name, folder, run);
  const report = await check(listing, folder, run);
  const lines = issueLines(report);
  const { version } = listing;
  if (report.errors.length > 0) {
    lines.push(`The desk would not load ${name} ${version}, so nothing is installed.`);
    return { text: lines.join('\n'), added: false };
  }
  refuseOtherChanges(listing, prefix, run);
  run(install(listing), folder);
  await confirm(listing, folder, prefix, desk);
  lines.push(
    `Added ${name} ${version} as the desk's theme in ${manifest}, installed in ${prefix}.`,
  );
  lines.push(...nameTheme(path, desk, name));
  return { text: lines.join('\n'), added: true };
}

/** The desk's manifest at `path`, refused unless it is an object, as its `theme` is if any. */
function deskAt(path: string): Desk {
  const desk: unknown = JSON.parse(new TextDecoder().decode(readFileSync(path)));
  if (!isObject(desk) || !(desk['theme'] === undefined || isObject(desk['theme']))) {
    throw new Error(
      `${path} is not a desk's manifest: an object, whose theme is one if it has any`,
    );
  }
  return desk;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** The name of the package `spec` names, if it is one `addTheme` takes. */
function packageName(spec: string): string {
  const [, name, wanted] = PACKAGE.exec(spec) ?? [];
  const named = name !== undefined && name.length <= PACKAGE_NAME_BYTES;
  if (!named || (wanted !== undefined && !WANTED.test(wanted))) {
    throw new Error(`${spec} is not an npm package's name, with a version or a tag if any`);
  }
  return name;
}

/**
 * The folder where npm keeps the packages of the desk in `folder`: one the runtime looks in for
 * the theme, and not one another package manager keeps.
 */
function npmFolder(folder: string, run: Npm): string {
  const managed = above(folder)
    .flatMap((at) => OTHER_MANAGERS.map((file) => join(at, file)))
    .find((path) => existsSync(path));
  if (managed !== undefined) {
    throw new Error(
      `${managed} shows another package manager keeps the desk's packages: install the theme ` +
        'with it, check it with `qordia theme validate`, and name it in theme.source',
    );
  }
  const prefix = run(['prefix'], folder).trim();
  const real = existsSync(prefix) ? realpathSync(prefix) : prefix;
  if (!above(folder).includes(real)) {
    throw new Error(`npm would install the theme in ${prefix}, where the desk does not look`);
  }
  return real;
}

/** What npm's registry lists of the one version of the package `name` that `spec` names. */
function listed(spec: string, name: string, folder: string, run: Npm): Listing {
  const said = run(['view', spec, '--json'], folder);
  const one = (said.trim() === '' ? [] : JSON.parse(said)) as {
    name?: unknown;
    version?: unknown;
    dist?: { integrity?: unknown };
  };
  const { version, dist } = one;
  const integrity = dist?.integrity;
  const exact = typeof version === 'string' && EXACT.test(version);
  if (Array.isArray(one) || one.name !== name || !exact || typeof integrity !== 'string') {
    throw new Error(
      `npm's registry lists no one version of ${name}, with its integrity, for ${spec}: name ` +
        'its version or a tag',
    );
  }
  return { name, version, integrity, said };
}

/**
 * What the check finds in the package npm packs for `listing` with the desk's npm settings, which
 * must be the one the registry lists and name the version it lists, and in what the registry says
 * of it.
 */
async function check(listing: Listing, folder: string, run: Npm): Promise<ThemeReport> {
  const { name, version } = listing;
  const packed = pack(`${name}@${version}`, folder, run);
  const report = await validateTarball(packed, listing.integrity);
  const said = await checkPackageJson(new TextEncoder().encode(listing.said));
  const listed = said.errors.map((issue) => ({ ...issue, path: `the registry's ${issue.path}` }));
  const errors = [...report.errors, ...listed];
  if (errors.length === 0 && (report.name !== name || report.version !== version)) {
    const problem = `it does not name ${name} ${version}, as the registry lists the package`;
    errors.push({ path: 'package.json', problem, fix: 'publish the theme with npm publish' });
  }
  return { errors, warnings: report.warnings };
}

/** The `.tgz` npm packs of the package `spec`, from the desk's `folder`. */
function pack(spec: string, folder: string, run: Npm): Buffer {
  const scratch = mkdtempSync(join(tmpdir(), 'qordia-theme-'));
  try {
    // The scratch folder's path is never an argument: npm runs in a shell on Windows.
    run(['pack', spec, '--ignore-scripts'], folder, { npm_config_pack_destination: scratch });
    const [packed] = readdirSync(scratch);
    return readFileSync(join(scratch, String(packed)));
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

/**
 * Refuses the install npm plans in `prefix` unless it only adds or changes the theme `listing`
 * lists, or finds it up to date: any other package it would add, change or remove, or a plan it
 * does not print.
 */
function refuseOtherChanges(listing: Listing, prefix: string, run: Npm): void {
  const { name } = listing;
  const plan = run(install(listing, '--dry-run'), prefix);
  const lines = plan.split(/\r?\n/);
  const ours = (line: string) =>
    line.startsWith(`add ${name} `) || line.startsWith(`change ${name} `);
  const others = lines.filter((line) => /^(add|change|remove) /.test(line) && !ours(line));
  if (!lines.some((line) => ours(line) || line.startsWith('up to date'))) {
    throw new Error(`npm did not say what it would install in ${prefix}, so nothing is installed`);
  }
  if (others.length > 0) {
    throw new Error(
      `npm would also change other packages in ${prefix}, so nothing is installed:\n  ` +
        `${others.join('\n  ')}\nRun npm install there, and list in its package.json what it ` +
        'keeps.',
    );
  }
}

/**
 * npm's arguments to install the package `listing` lists, with `more` such as `--dry-run`. Each
 * beats the desk's npm settings: npm saves the theme as a package the desk needs, prints its plan
 * plainly, and runs no script.
 */
function install({ name, version }: Listing, ...more: string[]): string[] {
  const flags = ['--save', '--save-prod', '--save-exact', '--ignore-scripts'];
  return ['install', ...flags, '--loglevel=notice', '--color=false', ...more, `${name}@${version}`];
}

/**
 * Fails, saying what npm changed in `prefix`, unless the desk in `folder` would load the theme
 * `listing` lists, checked again where npm installed it.
 */
async function confirm(listing: Listing, folder: string, prefix: string, desk: Desk) {
  const { name, version } = listing;
  const installed = installedFolder(folder, name);
  if (
    installed !== undefined &&
    versionOf(readFileSync(join(installed, 'package.json'))) === version
  ) {
    const { errors } = await validateFolder(installed);
    if (errors.length === 0) {
      return;
    }
  }
  const named = desk.theme?.['source'] === name;
  throw new Error(
    `npm installed ${name} ${version} in ${prefix}, but the desk would not load it from ` +
      `${installed ?? `node_modules above ${folder}`}, so the manifest is not changed. Remove it ` +
      `with npm uninstall ${name} there, or install the version it had.` +
      (named ? ` Until then the desk, which names ${name}, shows Qordia's default theme.` : ''),
  );
}

/**
 * Writes the desk's manifest `desk` to `path` with `theme.source` naming the package `name`, and
 * gives what that changes besides.
 */
function nameTheme(path: string, desk: Desk, name: string): string[] {
  const notes = [];
  // A theme pinned by `integrity` is a `.tgz`, not a package's name.
  const { integrity, ...kept } = desk.theme ?? {};
  const theme = { ...kept, source: name };
  if (integrity !== undefined) {
    notes.push(
      'The theme is no longer pinned by its integrity: a computer whose machine policy sets ' +
        "RequireModuleIntegrity shows the desk with Qordia's default theme.",
    );
  }
  if (existsSync(signatureOf(path))) {
    notes.push(
      'Sign the manifest again with `qordia manifest sign`: its signature no longer matches.',
    );
  }
  writeFileSync(path, `${JSON.stringify({ ...desk, theme }, null, 2)}\n`);
  return notes;
}

/** The version a `package.json` holding `bytes` gives, as far as it is JSON. */
function versionOf(bytes: Uint8Array): unknown {
  try {
    return (JSON.parse(new TextDecoder().decode(bytes)) as { version?: unknown }).version;
  } catch {
    return undefined;
  }
}

/**
 * The folder of the package `name` the desk loads, if any: in the nearest `node_modules` above the
 * manifest's `folder`, as the runtime looks for it.
 */
function installedFolder(folder: string, name: string): string | undefined {
  return above(folder)
    .map((at) => join(at, 'node_modules', name))
    .find(isFolder);
}

/** `folder` and the folders above it, though not the root of a drive, as the runtime walks. */
function above(folder: string): string[] {
  const folders = [];
  for (let at = folder; dirname(at) !== at; at = dirname(at)) {
    folders.push(at);
  }
  return folders;
}

function isFolder(path: string): boolean {
  return statSync(path, { throwIfNoEntry: false })?.isDirectory() === true;
}
