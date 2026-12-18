import { copyFileSync, existsSync, linkSync, readFileSync, writeFileSync } from 'node:fs';
import { delimiter, dirname, join } from 'node:path';

import { NtExecutable, NtExecutableResource, Resource } from 'resedit';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { newFolders, writeFiles } from './desk.fixture';
import { packageInstaller } from './installer';
import {
  copyDesk,
  copyRuntime,
  fileName,
  iconOf,
  run,
  signer,
  type Staged,
} from './installer/stage';
import { imageSize } from './installer/mac';
import { brand, nsisScript, pngIcon, windowsInstaller } from './installer/windows';
import { checked } from './package';

const newFolder = newFolders('installer');
/** Whether installers are made on this system. */
const MADE_HERE = process.platform === 'win32' || process.platform === 'darwin';
afterEach(() => {
  vi.unstubAllEnvs();
});

let standIn: string | undefined;

/**
 * A stand-in for NSIS's makensis on the PATH, for the rest of the test: Node.js itself, which a
 * hook has write the setup program its script names, with the script in it, and nothing else.
 */
function standInMakensis(): void {
  standIn ??= standInFolder();
  const hook = join(standIn, 'makensis.cjs');
  // Quoted as a JSON string, as NODE_OPTIONS reads `\` in quotes as an escape.
  vi.stubEnv(
    'NODE_OPTIONS',
    `${process.env['NODE_OPTIONS'] ?? ''} --require ${JSON.stringify(hook)}`,
  );
  // After an empty, a relative and a quoted folder, which it passes over.
  const path = ['', 'relative', `"${standIn}"`, process.env['PATH'] ?? ''];
  vi.stubEnv('PATH', path.join(delimiter));
}

/** A folder with Node.js as makensis.exe, and the hook that has it act as makensis, alone. */
function standInFolder(): string {
  const folder = newFolder();
  const program = join(folder, 'makensis.exe');
  try {
    linkSync(process.execPath, program);
  } catch {
    copyFileSync(process.execPath, program);
  }
  const writes = [
    "if (require('node:path').basename(process.execPath) === 'makensis.exe') {",
    "  const { readFileSync, writeFileSync } = require('node:fs');",
    "  const script = readFileSync(process.argv.at(-1), 'utf8');",
    '  writeFileSync(/^OutFile "(.*)"\\r?$/m.exec(script)[1], script);',
    '  process.exit(0);',
    '}',
  ];
  writeFileSync(join(folder, 'makensis.cjs'), writes.join('\n'));
  return folder;
}

/** The start of a PNG `width` by `height` pixels: its signature and header, which is all it reads. */
function png(width: number, height = width): Buffer {
  const bytes = Buffer.alloc(40);
  Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).copy(bytes);
  bytes.writeUInt32BE(width, 16);
  bytes.writeUInt32BE(height, 20);
  return bytes;
}

/** A desk with an icon, as its manifest says. */
const ICON_DESK =
  '{ "platform": { "id": "my-desk", "name": "My Desk", "icon": "icon.png" }, "apps": [] }';

/** Finding the runtime, which a refusal comes before. */
const unfound = () => Promise.reject(new Error('found the runtime'));

/** Qordia's name in no language in particular, as Tauri writes it in the runtime's program. */
const NEUTRAL = { lang: 0, codepage: 1200 };

/** The runtime's program as Tauri writes it, but empty: Qordia's name, and an icon. */
function qordiaProgram(): Buffer {
  const executable = NtExecutable.createEmpty();
  const resources = NtExecutableResource.from(executable);
  const info = Resource.VersionInfo.createEmpty();
  info.setStringValues(NEUTRAL, { ProductName: 'Qordia', CompanyName: 'qordia' });
  info.outputToResourceEntries(resources.entries);
  const old = [pngIcon(png(32), 'old.png')];
  Resource.IconGroupEntry.replaceIconsForResource(resources.entries, 32512, 1033, old);
  resources.outputResource(executable);
  return Buffer.from(executable.generate());
}

/** The version information of the program `exe`, in the language Tauri writes it in. */
function productOf(exe: string): Record<string, string> | undefined {
  const entries = NtExecutableResource.from(NtExecutable.from(readFileSync(exe))).entries;
  const [version] = Resource.VersionInfo.fromEntries(entries);
  expect(version?.getAllLanguagesForStringValues()).toEqual([NEUTRAL]);
  return version?.getStringValues(NEUTRAL);
}

/** A desk with a built app and `more` in its manifest, and a runtime of two files, staged. */
async function staged(more = '', files: Record<string, string> = {}): Promise<Staged> {
  const folder = newFolder();
  const manifest = join(folder, 'desk', 'qordia.json');
  writeFiles(folder, {
    'runtime/runtime/qordia-shell.exe': 'MZ',
    'runtime/runtime/modules/@qordia/dock/qordia-module.json': '{}',
    'desk/apps/a/dist/index.html': '<title>A</title>',
    'desk/qordia.json': `{
  "platform": { "id": "my-desk", "name": "My Desk" },
  "apps": [{ "appId": "a", "title": "A", "type": "web", "details": { "url": "apps/a/dist/index.html" } }]${more}
}
`,
    ...files,
  });
  const bytes = readFileSync(manifest);
  const runtime = join(folder, 'runtime', 'runtime');
  return {
    manifest,
    bytes,
    desk: await checked(manifest, bytes),
    runtime: { version: '0.4.2', folder: runtime, program: join(runtime, 'qordia-shell.exe') },
    dist: join(folder, 'desk', 'dist'),
    sign: () => undefined,
  };
}

describe('an installer', () => {
  it('holds the runtime, and the desk in its own folder, its manifest as it is', async () => {
    const desk = await staged();
    const folder = copyRuntime(desk, 'files');
    expect(folder).toBe(join(desk.dist, 'installer', 'files'));
    copyDesk(desk, folder);
    for (const file of ['qordia-shell.exe', 'modules/@qordia/dock/qordia-module.json']) {
      expect(existsSync(join(folder, file)), file).toBe(true);
    }
    expect(readFileSync(join(folder, 'desk/apps/a/dist/index.html'), 'utf8')).toBe(
      '<title>A</title>',
    );
    expect(readFileSync(join(folder, 'desk/qordia.json'))).toEqual(desk.bytes);
    // Staged again, over the last.
    copyRuntime(desk, 'files');
    expect(existsSync(join(folder, 'desk'))).toBe(false);
  });

  it("keeps the desk's modules apart from the runtime's own, which policy trusts", async () => {
    const more = ',\n  "modules": [{ "source": "./modules/@qordia/dock" }]';
    const desk = await staged(more, { 'desk/modules/@qordia/dock/qordia-module.json': '{"a":1}' });
    const folder = copyRuntime(desk, 'files');
    copyDesk(desk, folder);
    expect(readFileSync(join(folder, 'modules/@qordia/dock/qordia-module.json'), 'utf8')).toBe(
      '{}',
    );
    const own = join(folder, 'desk/modules/@qordia/dock/qordia-module.json');
    expect(readFileSync(own, 'utf8')).toBe('{"a":1}');
  });

  it.runIf(MADE_HERE)('refuses a desk with extensions, before it finds the runtime', async () => {
    const desk = await staged(',\n  "extensions": [{ "source": "./extensions/pricer" }]');
    await expect(packageInstaller(desk.manifest, unfound)).rejects.toThrow(
      /extensions\[0\]\.source of .*: an installer does not hold extensions yet/,
    );
  });

  it.skipIf(MADE_HERE)('is made on Windows and on macOS only', async () => {
    const desk = await staged();
    await expect(packageInstaller(desk.manifest, unfound)).rejects.toThrow(
      /installers are made on Windows and on macOS/,
    );
  });
});

describe('what makes an installer', () => {
  it('is signed by a command that names the file it signs, if one is given', () => {
    expect(() => signer('signtool sign /a')).toThrow(/put \{file\} where it goes/);
    const exits = (code: string) => `node -e "process.exit(${code})" {file}`;
    expect(() => {
      signer(exits("process.argv[1].endsWith('x.exe') ? 0 : 1"))('x.exe');
    }).not.toThrow();
    expect(() => {
      signer(exits('1'))('x.exe');
    }).toThrow(/failed on x\.exe/);
    expect(() => {
      signer(undefined)('x.exe');
    }).not.toThrow();
  });

  it("is signed with the file's path as it is, though a shell reads more into it", () => {
    const file = 'a $(exit 1) `exit 1` %PATH% b.exe';
    vi.stubEnv('EXPECTED', file);
    try {
      expect(() => {
        signer('node -e "process.exit(process.argv[1] === process.env.EXPECTED ? 0 : 1)" {file}')(
          file,
        );
      }).not.toThrow();
    } finally {
      vi.unstubAllEnvs();
    }
  });

  it("is drawn with the desk's icon, if it has one", async () => {
    expect(iconOf(await staged())).toBeUndefined();
    const desk = await staged('', {
      'desk/icon.png': 'png',
      'desk/qordia.json': ICON_DESK,
    });
    expect(iconOf(desk)).toBe(join(dirname(desk.manifest), 'icon.png'));
  });

  it('runs the programs that make it, and fails with them', () => {
    expect(() => {
      run(process.execPath, ['-e', 'process.exit(0)']);
    }).not.toThrow();
    expect(() => {
      run(process.execPath, ['-e', 'process.exit(4)']);
    }).toThrow(/failed with 4/);
    expect(() => {
      run(join(newFolder(), 'nothing.exe'), []);
    }).toThrow(/ENOENT/);
  });
});

describe('the disk image for macOS', () => {
  it('has room for every file, a block more for each, and the file system its own', () => {
    const folder = newFolder();
    writeFiles(folder, { 'My Desk.app/Contents/Info.plist': 'x'.repeat(2 ** 20), 'a.txt': 'a' });
    // 1 MiB and a byte, two blocks, and 32 MiB.
    expect(imageSize(folder)).toBe('34m');
  });
});

describe('the setup program for Windows', () => {
  it('is made with NSIS, of the runtime named as the desk, and signed after it', async () => {
    standInMakensis();
    const desk = await staged('', {
      'desk/qordia.json': ICON_DESK,
    });
    writeFileSync(desk.runtime.program, qordiaProgram());
    writeFileSync(join(dirname(desk.manifest), 'icon.png'), png(32));
    const signed: string[] = [];
    const setup = await windowsInstaller({
      ...desk,
      sign: (file) => {
        signed.push(file);
      },
    });
    expect(setup).toBe(join(desk.dist, 'my-desk-setup.exe'));
    const program = join(desk.dist, 'installer', 'files', 'qordia-shell.exe');
    expect(signed).toEqual([program, setup]);
    expect(productOf(program)).toMatchObject({ ProductName: 'My Desk' });
    const script = readFileSync(setup, 'utf8');
    expect(script).toContain('  Delete "$INSTDIR\\desk\\icon.png"');
    expect(script).toContain('  Delete "$INSTDIR\\modules\\@qordia\\dock\\qordia-module.json"');
  });

  it.runIf(process.platform === 'win32')(
    'says what it wrote, and that it is not signed',
    async () => {
      standInMakensis();
      const desk = await staged();
      writeFileSync(desk.runtime.program, qordiaProgram());
      const notes = await packageInstaller(desk.manifest, () => Promise.resolve(desk.runtime));
      expect(notes[0]).toMatch(
        /^Wrote .*my-desk-setup\.exe: it installs My Desk, with the runtime 0\.4\.2\.$/,
      );
      expect(notes[1]).toMatch(/^It is not signed/);
    },
  );
});

describe('the script of the setup program for Windows', () => {
  it('installs for the user alone, and its uninstaller takes away only what it wrote', () => {
    const script = nsisScript({
      name: 'Trading "$1"\nDesk',
      id: 'trading',
      folder: 'C:\\stage',
      program: 'qordia-shell.exe',
      files: ['desk/apps/a/index.html', 'desk/qordia.json', 'qordia-shell.exe'],
      setup: 'C:\\dist\\trading-setup.exe',
    }).split('\r\n');
    expect(script).toContain('RequestExecutionLevel user');
    expect(script).toContain('Name "Trading $\\"$$1$\\" Desk"');
    expect(script).toContain('InstallDir "$LOCALAPPDATA\\Programs\\trading"');
    expect(script).toContain('  File /r "C:\\stage\\*"');
    expect(script).toContain(
      '  CreateShortcut "$SMPROGRAMS\\Trading -$$1--Desk.lnk" "$INSTDIR\\qordia-shell.exe"',
    );
    const uninstall = script.slice(script.indexOf('Section "Uninstall"'));
    expect(uninstall.filter((line) => line.startsWith('  Delete "$INSTDIR'))).toEqual([
      '  Delete "$INSTDIR\\desk\\apps\\a\\index.html"',
      '  Delete "$INSTDIR\\desk\\qordia.json"',
      '  Delete "$INSTDIR\\qordia-shell.exe"',
      '  Delete "$INSTDIR\\uninstall.exe"',
    ]);
    // Each folder only once it is empty, the deepest first, so no file it did not write goes.
    expect(uninstall.filter((line) => line.startsWith('  RMDir'))).toEqual([
      '  RMDir "$INSTDIR\\desk\\apps\\a"',
      '  RMDir "$INSTDIR\\desk\\apps"',
      '  RMDir "$INSTDIR\\desk"',
      '  RMDir "$INSTDIR"',
    ]);
  });

  it('names the shortcut with what every system takes in a name', () => {
    expect(fileName('Rates: EU/US <live>')).toBe('Rates- EU-US -live-');
    expect(fileName(' ')).toBe('Desk');
  });
});

describe("the runtime's program on Windows", () => {
  it("is drawn with the desk's PNG, at its size", () => {
    const wide = png(512, 48);
    const icon = pngIcon(wide, 'icon.png');
    expect([icon.width, icon.height, icon.bitCount]).toEqual([512, 48, 32]);
    expect(Buffer.from(icon.bin)).toEqual(wide);
    expect(() => pngIcon(Buffer.from('GIF89a'), 'icon.gif')).toThrow(/is not a PNG/);
  });

  it('is named and drawn as the desk, in the language of its strings', () => {
    const exe = join(newFolder(), 'qordia-shell.exe');
    writeFileSync(exe, qordiaProgram());
    const icon = png(64);
    brand(exe, 'Trading Desk', pngIcon(icon, 'icon.png'));
    expect(productOf(exe)).toMatchObject({
      ProductName: 'Trading Desk',
      FileDescription: 'Trading Desk',
      CompanyName: 'qordia',
    });
    const branded = NtExecutableResource.from(NtExecutable.from(readFileSync(exe))).entries;
    const [group] = Resource.IconGroupEntry.fromEntries(branded);
    const [drawn] = group?.getIconItemsFromEntries(branded) ?? [];
    expect(drawn?.isRaw() === true && Buffer.from(drawn.bin)).toEqual(icon);
  });
});
