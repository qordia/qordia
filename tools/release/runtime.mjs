// `node tools/release/runtime.mjs <folder> <platform>`: builds the runtime of a release on this
// computer, and packs its folder as `<folder>/runtime-<platform>.tgz` for the job that signs the
// release (docs/adr/0021-releases-and-updates.md). `<platform>` is what `@qordia/runtime-<platform>`
// names, such as win32-x64. A `.tgz` keeps which files run, which an artifact of loose files loses. On Windows it
// builds `qordia-launcher.exe` into `<folder>` too, for the release's MSIs.
import { cpSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { tar } from '../runtime/programs.mjs';
import {
  RELEASE,
  TARGET,
  buildLauncher,
  buildRuntime,
  copyRuntime,
  releaseVersion,
} from './build.mjs';
import { runtimeLicences } from './notices.mjs';

const [out, platform, ...rest] = process.argv.slice(2);
if (out === undefined || platform === undefined || rest.length > 0) {
  console.error('Usage: node tools/release/runtime.mjs <folder> <platform>');
  process.exit(2);
}

const folder = resolve(out);
const files = join(folder, 'runtime');
rmSync(folder, { recursive: true, force: true });
mkdirSync(files, { recursive: true });

const licences = runtimeLicences(platform, join(TARGET, 'licenses'));
const config = resolve(TARGET, 'licenses.conf.json');
writeFileSync(config, JSON.stringify(licences));
buildRuntime(RELEASE, [config]);
const program = copyRuntime(RELEASE, files);
tar(folder, 'runtime', join(folder, `runtime-${platform}.tgz`));
rmSync(files, { recursive: true });
if (process.platform === 'win32') {
  cpSync(buildLauncher(releaseVersion()), join(folder, 'qordia-launcher.exe'));
}
console.log(`Packed the runtime for ${platform}, with its program at runtime/${program}`);
