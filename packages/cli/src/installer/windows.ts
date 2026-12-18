/**
 * The installer for Windows: a setup program, made with NSIS, that installs the desk and its
 * runtime for the user alone, with no administrator, and puts it in the Start menu. The runtime's
 * program shows the desk's name and icon; its file keeps its name.
 */
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { delimiter, isAbsolute, join, relative, win32 } from 'node:path';

import { Data, NtExecutable, NtExecutableResource, Resource } from 'resedit';

import { filesBelow, intoFolder, systemTar } from '../files';
import { MOST_FILES } from '../package';
import { cacheFolder } from '../runtime/cache';
import { download } from '../runtime/fetch';
import {
  copyDesk,
  copyRuntime,
  fileName,
  iconOf,
  run,
  type Staged,
  withoutControls,
} from './stage';

/** NSIS, which makes the setup program, when it is not on the PATH: its release that the CLI knows. */
const NSIS = {
  version: '3.13',
  url: 'https://downloads.sourceforge.net/project/nsis/NSIS%203/3.13/nsis-3.13.zip',
  sha256: 'ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8',
  bytes: 16 * 1024 * 1024,
};
const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

/** Writes `<id>-setup.exe` into `staged.dist`, and returns its path. */
export async function windowsInstaller(staged: Staged): Promise<string> {
  const { desk, dist, runtime } = staged;
  // On Windows, the runtime's resources are its program's folder.
  const folder = copyRuntime(staged, 'files');
  copyDesk(staged, folder);
  const program = relative(runtime.folder, runtime.program);
  const png = iconOf(staged);
  const icon = png === undefined ? undefined : pngIcon(readFileSync(png), png);
  brand(join(folder, program), desk.name, icon);
  staged.sign(join(folder, program));
  const setup = join(dist, `${desk.id}-setup.exe`);
  const script = join(dist, `${desk.id}.nsi`);
  // The runtime's files, and the desk's beside them.
  const files = filesBelow(folder, 2 * MOST_FILES);
  const { id, name } = desk;
  writeFileSync(script, nsisScript({ name, id, folder, program, files, setup }));
  run(await makensis(), ['/V2', '/INPUTCHARSET', 'UTF8', script]);
  staged.sign(setup);
  return setup;
}

/** The PNG `png`, from the file `path`, as a program's icon, which Windows draws since Vista. */
export function pngIcon(png: Buffer, path: string): Data.RawIconItem {
  if (png.length < 24 || !png.subarray(0, 8).equals(PNG)) {
    throw new Error(`${path}, the desk's platform.icon, is not a PNG`);
  }
  // Its width and height, from its header.
  return Data.RawIconItem.from(png, png.readUInt32BE(16), png.readUInt32BE(20), 32);
}

/**
 * Gives the program `exe` the desk's `name` in its version information, and `icon`, if any, in
 * place of its first. A signature it had no longer holds, so it is taken out.
 */
export function brand(exe: string, name: string, icon: Data.RawIconItem | undefined): void {
  const executable = NtExecutable.from(readFileSync(exe), { ignoreCert: true });
  const resources = NtExecutableResource.from(executable);
  const [group] = Resource.IconGroupEntry.fromEntries(resources.entries);
  if (icon !== undefined && group !== undefined) {
    Resource.IconGroupEntry.replaceIconsForResource(resources.entries, group.id, group.lang, [
      icon,
    ]);
  }
  // In the languages it has, so no table of another language still names Qordia.
  for (const info of Resource.VersionInfo.fromEntries(resources.entries)) {
    for (const language of info.getAllLanguagesForStringValues()) {
      info.setStringValues(language, { ProductName: name, FileDescription: name });
    }
    info.outputToResourceEntries(resources.entries);
  }
  resources.outputResource(executable);
  writeFileSync(exe, Buffer.from(executable.generate()));
}

interface Script {
  /** The desk's name and id. */
  readonly name: string;
  readonly id: string;
  /** The folder to install, and its program, by its path in it. */
  readonly folder: string;
  readonly program: string;
  /** Each file of the folder, by its path in it with `/` between folders. */
  readonly files: readonly string[];
  /** The setup program to write. */
  readonly setup: string;
}

/** `value` in a string of NSIS, where `$` starts a variable, `$\"` is a quote, and a line ends. */
function text(value: string): string {
  return withoutControls(value, ' ')
    .replaceAll('$', () => '$$')
    .replaceAll('"', () => '$\\"');
}

/**
 * The NSIS script of the setup program: it installs into the user's programs, with no
 * administrator, adds the desk to the Start menu and to the apps Windows can remove, and writes an
 * uninstaller that takes away what it wrote, and nothing else of the folder it was given.
 */
export function nsisScript(at: Script): string {
  const quoted = (value: string) => `"${text(value)}"`;
  const key = `"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Qordia-${text(at.id)}"`;
  const shortcut = `"$SMPROGRAMS\\${text(fileName(at.name))}.lnk"`;
  const program = `"$INSTDIR\\${text(at.program)}"`;
  return [
    'Unicode true',
    'SetCompressor /SOLID lzma',
    'RequestExecutionLevel user',
    `Name ${quoted(at.name)}`,
    `OutFile ${quoted(at.setup)}`,
    `InstallDir "$LOCALAPPDATA\\Programs\\${text(at.id)}"`,
    'Page instfiles',
    'UninstPage instfiles',
    'Section',
    '  SetOutPath "$INSTDIR"',
    `  File /r ${quoted(win32.join(at.folder, '*'))}`,
    '  WriteUninstaller "$INSTDIR\\uninstall.exe"',
    `  CreateShortcut ${shortcut} ${program}`,
    `  WriteRegStr HKCU ${key} "DisplayName" ${quoted(at.name)}`,
    `  WriteRegStr HKCU ${key} "DisplayIcon" ${program}`,
    `  WriteRegStr HKCU ${key} "InstallLocation" "$INSTDIR"`,
    `  WriteRegStr HKCU ${key} "UninstallString" '"$INSTDIR\\uninstall.exe"'`,
    `  WriteRegStr HKCU ${key} "QuietUninstallString" '"$INSTDIR\\uninstall.exe" /S'`,
    `  WriteRegDWORD HKCU ${key} "NoModify" 1`,
    `  WriteRegDWORD HKCU ${key} "NoRepair" 1`,
    'SectionEnd',
    'Section "Uninstall"',
    `  Delete ${shortcut}`,
    `  DeleteRegKey HKCU ${key}`,
    ...removals([...at.files, 'uninstall.exe']),
    '  RMDir "$INSTDIR"',
    'SectionEnd',
    '',
  ].join('\r\n');
}

/**
 * The uninstaller's lines that delete `files`, by their paths in the folder it installed, then
 * their folders, the deepest first, each only once it is empty.
 */
function removals(files: readonly string[]): string[] {
  const folders = new Set<string>();
  for (const file of files) {
    for (let end = file.lastIndexOf('/'); end > 0; end = file.lastIndexOf('/', end - 1)) {
      folders.add(file.slice(0, end));
    }
  }
  const depth = (path: string) => path.split('/').length;
  const deepest = [...folders].sort((a, b) => depth(b) - depth(a) || b.localeCompare(a));
  const at = (path: string) => `"$INSTDIR\\${text(path.replaceAll('/', '\\'))}"`;
  return [
    ...files.map((file) => `  Delete ${at(file)}`),
    ...deepest.map((folder) => `  RMDir ${at(folder)}`),
  ];
}

/**
 * NSIS's makensis: on the PATH, or where NSIS's own setup puts it, or else the release the CLI
 * knows, downloaded once into its cache and checked by its SHA-256.
 */
async function makensis(): Promise<string> {
  const installed = join(process.env['ProgramFiles(x86)'] ?? 'C:\\Program Files (x86)', 'NSIS');
  // Not an empty or relative folder of the PATH, which would find a program in this one.
  const found = [...(process.env['PATH'] ?? '').split(delimiter), installed]
    .map((folder) => folder.replaceAll('"', ''))
    .filter((folder) => isAbsolute(folder))
    .map((folder) => join(folder, 'makensis.exe'))
    .find((file) => existsSync(file));
  if (found !== undefined) return found;
  const folder = join(cacheFolder(), 'tools', `nsis-${NSIS.version}`);
  const program = join(folder, `nsis-${NSIS.version}`, 'makensis.exe');
  if (existsSync(program)) return program;
  console.error(
    `Downloading NSIS ${NSIS.version}, which makes the setup program, from ${NSIS.url}`,
  );
  const zip = await download(new URL(NSIS.url), NSIS.bytes);
  const hash = createHash('sha256').update(zip).digest('hex');
  if (hash !== NSIS.sha256) {
    throw new Error(
      `${NSIS.url} is not NSIS ${NSIS.version} as the CLI knows it, as its SHA-256 is ${hash}. ` +
        'Install NSIS from https://nsis.sourceforge.io, so that makensis is on the PATH',
    );
  }
  await intoFolder(folder, (staging) => {
    writeFileSync(join(staging, 'nsis.zip'), zip);
    // Windows' own tar reads a zip, and writes nothing outside the folder it is given.
    run(systemTar(), ['-xf', join(staging, 'nsis.zip'), '-C', staging]);
  });
  return program;
}
