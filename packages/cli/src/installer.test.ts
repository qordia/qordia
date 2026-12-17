import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { NtExecutable, NtExecutableResource, Resource } from 'resedit';
import { describe, expect, it } from 'vitest';

import { newFolders, writeFiles } from './desk.fixture';
import { packageInstaller } from './installer';
import { copyDesk, copyRuntime, fileName, signer, type Staged } from './installer/stage';
import { brand, nsisScript, pngIcon } from './installer/windows';
import { checked } from './package';

const newFolder = newFolders('installer');

/** The start of a PNG `width` by `height` pixels: its signature and header, which is all it reads. */
function png(width: number, height = width): Buffer {
  const bytes = Buffer.alloc(40);
  Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).copy(bytes);
  bytes.writeUInt32BE(width, 16);
  bytes.writeUInt32BE(height, 20);
  return bytes;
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

  it('refuses a desk with extensions, before it finds the runtime', async () => {
    const desk = await staged(',\n  "extensions": [{ "source": "./extensions/pricer" }]');
    const find = () => Promise.reject(new Error('found the runtime'));
    await expect(packageInstaller(desk.manifest, find)).rejects.toThrow(
      /extensions\[0\]\.source of .*: an installer does not hold extensions yet/,
    );
  });

  it('is signed by a command that names the file it signs', () => {
    expect(() => signer('signtool sign /a')).toThrow(/put \{file\} where it goes/);
    expect(() => {
      signer(`node -e "process.exit(process.argv[1].endsWith('x.exe') ? 0 : 1)" {file}`)('x.exe');
    }).not.toThrow();
  });
});

describe('the setup program for Windows', () => {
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
    // A program with Qordia's name in no language in particular, as Tauri writes it, and an icon.
    const executable = NtExecutable.createEmpty();
    const resources = NtExecutableResource.from(executable);
    const info = Resource.VersionInfo.createEmpty();
    const neutral = { lang: 0, codepage: 1200 };
    info.setStringValues(neutral, { ProductName: 'Qordia', CompanyName: 'qordia' });
    info.outputToResourceEntries(resources.entries);
    const old = [pngIcon(png(32), 'old.png')];
    Resource.IconGroupEntry.replaceIconsForResource(resources.entries, 32512, 1033, old);
    resources.outputResource(executable);
    const exe = join(newFolder(), 'qordia-shell.exe');
    writeFileSync(exe, Buffer.from(executable.generate()));

    const icon = png(64);
    brand(exe, 'Trading Desk', pngIcon(icon, 'icon.png'));
    const branded = NtExecutableResource.from(NtExecutable.from(readFileSync(exe))).entries;
    const [version] = Resource.VersionInfo.fromEntries(branded);
    expect(version?.getAllLanguagesForStringValues()).toEqual([neutral]);
    expect(version?.getStringValues(neutral)).toMatchObject({
      ProductName: 'Trading Desk',
      FileDescription: 'Trading Desk',
      CompanyName: 'qordia',
    });
    const [group] = Resource.IconGroupEntry.fromEntries(branded);
    const [drawn] = group?.getIconItemsFromEntries(branded) ?? [];
    expect(drawn?.isRaw() === true && Buffer.from(drawn.bin)).toEqual(icon);
  });
});
