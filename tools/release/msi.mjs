// `node tools/release/msi.mjs <out> <package> <launcher> <version> <arch>`: the MSIs of a release
// on Windows (docs/adr/0021-releases-and-updates.md), one for every user and one for the user
// alone, written into `<out>` as `qordia-<version>-<arch>.msi` and `qordia-<version>-<arch>-user.msi`.
// `<package>` is the `.tgz` of the runtime's signed npm package, whose files a kept copy holds;
// `<launcher>` is `qordia-launcher.exe`; `<arch>` is x64 or arm64.
//
// Each version is its own product, so installing one never removes another. The launcher and the
// registration of `qordia://` are components every version's MSI shares, so the newest launcher
// stays until the last version is removed. Each component's key path is a registry value, as one
// installed for the user alone must have.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, posix, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { untar } from '../runtime/programs.mjs';
import { releaseParts } from './build.mjs';
import { wix } from './wix.mjs';

/** The namespace of the GUIDs of Qordia's MSIs, each a name-based UUID in it. */
const NAMESPACE = '7a584af3-ba83-490e-af0b-e8e239368b8f';
/** The release's statement, which a kept copy holds beside its signature and `runtime/`. */
const STATEMENT = 'qordia-runtime.json';
const ICON = 'apps/shell/src-tauri/icons/icon.ico';
const LAUNCHER = 'qordia-launcher.exe';

/**
 * Whom an MSI installs for: its name, its hive, and the folders above `Qordia`, as WiX opens them.
 * @typedef {{ name: string, root: string, folders: string[] }} Scope
 */

/** @type {Scope} Every user of the computer. */
export const MACHINE = {
  name: 'machine',
  root: 'HKLM',
  folders: ['<Directory Id="ProgramFiles64Folder">'],
};
/** @type {Scope} The user who installs it. */
export const USER = {
  name: 'user',
  root: 'HKCU',
  folders: ['<Directory Id="LocalAppDataFolder">', '<Directory Id="UserPrograms" Name="Programs">'],
};
export const SCOPES = [MACHINE, USER];

/**
 * The name of the MSI of `version` for `arch` and `scope`, without `.msi`.
 * @param {string} version
 * @param {string} arch
 * @param {Scope} scope
 */
export function msiName(version, arch, scope) {
  return `qordia-${version}-${arch}${scope === USER ? '-user' : ''}`;
}

/**
 * A release on Windows: its version, its architecture, the unpacked runtime package, and the
 * launcher.
 * @typedef {{ version: string, arch: string, files: string, launcher: string }} Release
 */

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [out = '', tgz = '', launcher = '', version = '', arch, ...rest] = process.argv.slice(2);
  if (arch === undefined || rest.length > 0) {
    console.error('Usage: node tools/release/msi.mjs <out> <package> <launcher> <version> <arch>');
    process.exit(2);
  }
  const files = unpacked(resolve(tgz), join(resolve(out), `package-${version}-${arch}`));
  const release = { version, arch, files, launcher: resolve(launcher) };
  for (const scope of SCOPES) console.log(`Wrote ${await writeMsi(release, scope, resolve(out))}`);
  rmSync(dirname(files), { recursive: true, force: true });
}

/**
 * Unpacks the npm package `tgz` into the folder `into`, and gives the folder of its files.
 * @param {string} tgz
 * @param {string} into
 */
export function unpacked(tgz, into) {
  mkdirSync(into, { recursive: true });
  untar(tgz, into);
  return join(into, 'package');
}

/**
 * Writes the MSI of `release` for `scope` into the folder `out`, and returns its path.
 * @param {Release} release
 * @param {Scope} scope
 * @param {string} out
 */
export async function writeMsi(release, scope, out) {
  const tools = await wix();
  const name = msiName(release.version, release.arch, scope);
  const work = join(out, `${name}.wix`);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const source = join(work, `${name}.wxs`);
  writeFileSync(source, wxs(release, scope));
  const object = join(work, `${name}.wixobj`);
  const msi = join(out, `${name}.msi`);
  const arch = ['-arch', release.arch];
  execFileSync(join(tools, 'candle.exe'), ['-nologo', ...arch, '-out', object, source], {
    stdio: 'inherit',
  });
  // ICE91 warns of files that a per-machine install of the user's MSI would not copy per user:
  // it has none.
  const ice91 = scope === USER ? ['-sice:ICE91'] : [];
  execFileSync(join(tools, 'light.exe'), ['-nologo', '-spdb', ...ice91, '-out', msi, object], {
    stdio: 'inherit',
  });
  rmSync(work, { recursive: true, force: true });
  return msi;
}

/**
 * The WiX source of the MSI of `release` for `scope`.
 * @param {Release} release
 * @param {Scope} scope
 */
function wxs(release, scope) {
  const { version, arch } = release;
  const guid = (/** @type {string} */ what) => uuid(`${what}/${scope.name}/${arch}`);
  const own = (/** @type {string} */ what) => guid(`${what}/${version}`);
  const installed = `Software\\Qordia\\Installed\\${version}`;
  const keyPath = (/** @type {string} */ id) =>
    `<RegistryValue Root="${scope.root}" Key="${installed}" Name="${id}" Type="integer" Value="1" KeyPath="yes" />`;
  const { lines: runtime, components } = runtimeFolders(release, keyPath, own);
  const machine = scope === MACHINE;
  const command = `&quot;[INSTALLDIR]${LAUNCHER}&quot;`;
  return [
    '<?xml version="1.0" encoding="utf-8"?>',
    '<Wix xmlns="http://schemas.microsoft.com/wix/2006/wi">',
    `<Product Id="${own('product')}" Name="Qordia ${version}" Language="1033" Version="${msiVersion(version)}" Manufacturer="Qordia" UpgradeCode="${guid('upgrade')}">`,
    `<Package InstallerVersion="500" Compressed="yes" InstallScope="${machine ? 'perMachine' : 'perUser'}" Platform="${arch}" Description="Qordia ${version}" />`,
    '<MediaTemplate EmbedCab="yes" CompressionLevel="high" />',
    `<Icon Id="qordia.ico" SourceFile="${xml(resolve(ICON))}" />`,
    '<Property Id="ARPPRODUCTICON" Value="qordia.ico" />',
    '<Property Id="ARPNOMODIFY" Value="1" />',
    '<Directory Id="TARGETDIR" Name="SourceDir">',
    ...scope.folders,
    '<Directory Id="INSTALLDIR" Name="Qordia">',
    `<Component Id="Launcher" Guid="${guid('launcher')}">`,
    `<File Id="Launcher" Name="${LAUNCHER}" Source="${xml(release.launcher)}" />`,
    `<RegistryValue Root="${scope.root}" Key="Software\\Qordia" Name="Launcher" Type="string" Value="[INSTALLDIR]${LAUNCHER}" KeyPath="yes" />`,
    '<RemoveFolder Id="RemoveInstallDir" On="uninstall" />',
    '<RemoveFolder Id="RemoveRuntimes" Directory="Runtimes" On="uninstall" />',
    ...(machine
      ? []
      : ['<RemoveFolder Id="RemoveUserPrograms" Directory="UserPrograms" On="uninstall" />']),
    '</Component>',
    `<Component Id="Links" Guid="${guid('links')}">`,
    `<RegistryKey Root="${scope.root}" Key="Software\\Classes\\qordia">`,
    '<RegistryValue Type="string" Value="URL:Qordia" KeyPath="yes" />',
    '<RegistryValue Type="string" Name="URL Protocol" Value="" />',
    `<RegistryValue Key="DefaultIcon" Type="string" Value="${command},0" />`,
    `<RegistryValue Key="shell\\open\\command" Type="string" Value="${command} &quot;%1&quot;" />`,
    '</RegistryKey>',
    '</Component>',
    ...(machine ? webView2(own('webview2')) : []),
    '<Directory Id="Runtimes" Name="runtimes">',
    ...runtime,
    '</Directory>',
    '</Directory>',
    ...scope.folders.map(() => '</Directory>'),
    '</Directory>',
    '<Feature Id="Qordia" Level="1">',
    ...['Launcher', 'Links', ...(machine ? ['WebView2'] : []), ...components].map(
      (id) => `<ComponentRef Id="${id}" />`,
    ),
    '</Feature>',
    ...(machine ? adminSettings() : []),
    '</Product>',
    '</Wix>',
    '',
  ].join('\r\n');
}

/**
 * The folders of the runtime, as `runtimes\<version>`, each with a component of its files, whose
 * key path `keyPath` gives and GUID `own` does, and the ids of those components.
 * @param {Release} release
 * @param {(id: string) => string} keyPath
 * @param {(what: string) => string} own
 */
function runtimeFolders(release, keyPath, own) {
  const { folders, files } = below(release);
  /** @type {string[]} */
  const lines = [];
  /** @type {string[]} */
  const components = [];
  /** @type {string[]} */
  const open = [];
  for (const folder of folders) {
    // Close the folders this one is not in, then open it. Each is in the release's own, `.`.
    while (open.length > 0 && !inside(folder, open.at(-1) ?? '')) {
      open.pop();
      lines.push('</Directory>');
    }
    open.push(folder);
    const id = `d${hashed(folder)}`;
    const name = folder === '.' ? release.version : posix.basename(folder);
    const component = `c${hashed(folder)}`;
    components.push(component);
    lines.push(
      `<Directory Id="${id}" Name="${xml(name)}">`,
      `<Component Id="${component}" Guid="${own(`files/${folder}`)}">`,
      keyPath(component),
      `<RemoveFolder Id="r${hashed(folder)}" On="uninstall" />`,
      ...(files.get(folder) ?? []).map(
        (file) =>
          `<File Id="f${hashed(file)}" Name="${xml(posix.basename(file))}" Source="${xml(join(release.files, file))}" />`,
      ),
      '</Component>',
    );
  }
  lines.push(...open.map(() => '</Directory>'));
  return { lines, components };
}

/**
 * Whether the folder `folder` is inside `parent`, both as `below` gives them.
 * @param {string} folder
 * @param {string} parent
 */
function inside(folder, parent) {
  return parent === '.' || folder.startsWith(`${parent}/`);
}

/**
 * The folders of the release's files and the release's own, as `.` and paths with `/`, each before
 * those inside it, and the files in each: its statement and the statement's signature, and the
 * runtime's files the statement lists for this platform, which it signs and bounds.
 * @param {Release} release
 */
function below({ files: root, arch }) {
  /** @type {unknown} */
  const parsed = JSON.parse(readFileSync(join(root, STATEMENT), 'utf8'));
  /** @typedef {Record<string, { files: { path: string }[] } | undefined>} Platforms */
  const { platforms } = /** @type {{ platforms: Platforms }} */ (parsed);
  const listed = platforms[`win32-${arch}`]?.files;
  if (listed === undefined) throw new Error(`${root} holds no runtime for win32-${arch}`);
  /** @type {Map<string, string[]>} */
  const files = new Map([['.', []]]);
  const runtime = listed.map(({ path }) => `runtime/${path}`);
  for (const file of [STATEMENT, `${STATEMENT}.jws`, ...runtime]) {
    const folder = posix.dirname(file);
    // Each folder it is in, up to the first already found: the release's own, `.`, at the latest.
    for (let up = folder; !files.has(up); up = posix.dirname(up)) files.set(up, []);
    files.get(folder)?.push(file);
  }
  return { folders: [...files.keys()].sort(outerFirst), files };
}

/**
 * Orders folders by their names, folder by folder, so that each comes before those inside it: the
 * release's own, `.`, first.
 * @param {string} a
 * @param {string} b
 */
function outerFirst(a, b) {
  const [x, y] = [a === '.' ? [] : a.split('/'), b === '.' ? [] : b.split('/')];
  const differs = x.findIndex((name, at) => name !== y[at]);
  if (differs === -1 || differs >= y.length) return x.length - y.length;
  return (x[differs] ?? '') < (y[differs] ?? '') ? -1 : 1;
}

/**
 * WebView2's `BrowserExecutableFolder` policy for the runtime, from `WEBVIEW2FOLDER`, kept once
 * Qordia is removed, as any policy of the admin's is.
 * @param {string} guid
 */
function webView2(guid) {
  return [
    `<Component Id="WebView2" Guid="${guid}" Permanent="yes">`,
    '<Condition>WEBVIEW2FOLDER</Condition>',
    '<RegistryValue Root="HKLM" Key="Software\\Policies\\Microsoft\\Edge\\WebView2\\BrowserExecutableFolder" Name="qordia-shell.exe" Type="string" Value="[WEBVIEW2FOLDER]" KeyPath="yes" />',
    '</Component>',
  ];
}

/**
 * The admin's settings, `POLICYFILE` and `WEBVIEW2FOLDER`, secure so that an install elevated by
 * UAC keeps them. The launcher writes the settings of the policy file `POLICYFILE` names into the
 * registry, as the computer, last of all, so that nothing after it rolls the install back, and the
 * install fails if it cannot.
 */
function adminSettings() {
  return [
    '<Property Id="POLICYFILE" Secure="yes" />',
    '<Property Id="WEBVIEW2FOLDER" Secure="yes" />',
    '<CustomAction Id="WritePolicy" FileKey="Launcher" ExeCommand="--write-policy &quot;[POLICYFILE]&quot;" Execute="deferred" Impersonate="no" Return="check" />',
    '<InstallExecuteSequence>',
    '<Custom Action="WritePolicy" Before="InstallFinalize">POLICYFILE AND NOT REMOVE</Custom>',
    '</InstallExecuteSequence>',
  ];
}

/**
 * The MSI's version of the release `version`: its major, minor and patch, as an MSI has room for
 * no more.
 * @param {string} version
 */
function msiVersion(version) {
  const [major, minor, patch] = releaseParts(version);
  return `${String(major)}.${String(minor)}.${String(patch)}`;
}

/**
 * A name-based UUID of `name` in Qordia's namespace, as WiX writes GUIDs.
 * @param {string} name
 */
function uuid(name) {
  const namespace = Buffer.from(NAMESPACE.replaceAll('-', ''), 'hex');
  const hash = createHash('sha1').update(namespace).update(name).digest();
  hash[6] = ((hash[6] ?? 0) & 0x0f) | 0x50;
  hash[8] = ((hash[8] ?? 0) & 0x3f) | 0x80;
  const hex = hash.subarray(0, 16).toString('hex').toUpperCase();
  return `{${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}}`;
}

/**
 * A short id of `path`, unique in a release, for WiX's ids.
 * @param {string} path
 */
function hashed(path) {
  return createHash('sha256').update(path).digest('hex').slice(0, 24);
}

/**
 * `value` in an attribute of XML.
 * @param {string} value
 */
function xml(value) {
  return value
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
}
