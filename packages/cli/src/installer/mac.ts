/**
 * The installer for macOS: the runtime's app, named and drawn as the desk, with the desk in its
 * resources, in a disk image the user drags it out of. Made with the tools macOS has.
 */
import { renameSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';

import { filesBelow } from '../files';
import { MOST_FILES } from '../package';
import { copyDesk, copyRuntime, fileName, iconOf, run, type Staged } from './stage';

/** What HFS+ takes beyond the files' bytes: at most a block of 4 KiB for each, and some of its own. */
const BLOCK = 4096;
const OWN_MB = 32;

/** Writes `<id>.dmg` into `staged.dist`, and returns its path. */
export function macInstaller(staged: Staged): string {
  const { desk, dist, runtime } = staged;
  // What the disk image shows: the app alone.
  const folder = copyRuntime(staged, 'image');
  const bundle = join(folder, `${fileName(desk.name)}.app`);
  // The runtime's program is in its own app, such as Qordia.app/Contents/MacOS/qordia-shell.
  const [own = ''] = relative(runtime.folder, runtime.program).split(sep);
  if (join(folder, own) !== bundle) renameSync(join(folder, own), bundle);
  const contents = join(bundle, 'Contents');
  copyDesk(staged, join(contents, 'Resources'));
  const plist = join(contents, 'Info.plist');
  const set = (key: string, value: string) => {
    run('plutil', ['-replace', key, '-string', value, plist]);
  };
  set('CFBundleName', desk.name);
  set('CFBundleDisplayName', desk.name);
  set('CFBundleIdentifier', `app.qordia.desk.${desk.id}`);
  const png = iconOf(staged);
  if (png !== undefined) {
    const icon = `${desk.id}.icns`;
    run('sips', ['-s', 'format', 'icns', png, '--out', join(contents, 'Resources', icon)]);
    set('CFBundleIconFile', icon);
  }
  // Changed, the app's signature no longer holds: signed again, for this computer at least.
  run('codesign', ['--force', '--deep', '--sign', '-', bundle]);
  staged.sign(bundle);
  const dmg = join(dist, `${desk.id}.dmg`);
  // Left to guess the size from the folder, hdiutil made an image too small for it on CI's runner.
  const image = ['-fs', 'HFS+', '-size', imageSize(folder), '-format', 'UDZO'];
  run('hdiutil', ['create', '-volname', desk.name, '-srcfolder', folder, ...image, '-ov', dmg]);
  staged.sign(dmg);
  return dmg;
}

/** The size of a disk image that holds what is in `folder`, as hdiutil reads it. */
export function imageSize(folder: string): string {
  const files = filesBelow(folder, 2 * MOST_FILES);
  const bytes = files.reduce((sum, file) => sum + statSync(join(folder, file)).size + BLOCK, 0);
  return `${String(Math.ceil(bytes / 2 ** 20) + OWN_MB)}m`;
}
