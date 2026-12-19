// WiX 3.14.1, which makes Qordia's MSIs (docs/adr/0021-releases-and-updates.md): the release Tauri
// uses, downloaded once into the target folder and checked by its SHA-256. Windows only.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { systemTar } from '../runtime/programs.mjs';
import { TARGET } from './build.mjs';

const WIX = {
  version: '3.14.1',
  url: 'https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip',
  sha256: '6ac824e1642d6f7277d0ed7ea09411a508f6116ba6fae0aa5f2c7daa2ff43d31',
};

/** The folder of WiX's programs, such as `candle.exe` and `light.exe`, downloaded first if need be. */
export async function wix() {
  const folder = resolve(TARGET, 'wix', WIX.version);
  if (existsSync(join(folder, 'light.exe'))) return folder;
  console.error(`Downloading WiX ${WIX.version}, which makes the MSIs, from ${WIX.url}`);
  const response = await fetch(WIX.url);
  if (!response.ok) throw new Error(`${WIX.url}: ${String(response.status)}`);
  const zip = Buffer.from(await response.arrayBuffer());
  const hash = createHash('sha256').update(zip).digest('hex');
  if (hash !== WIX.sha256) {
    throw new Error(`${WIX.url} is not WiX ${WIX.version}, as its SHA-256 is ${hash}`);
  }
  // Whole, or not there: a download cut short leaves only the staging folder.
  const staging = `${folder}.new`;
  rmSync(staging, { recursive: true, force: true });
  mkdirSync(staging, { recursive: true });
  writeFileSync(join(staging, 'wix.zip'), zip);
  // Windows' own tar reads a zip.
  execFileSync(systemTar(), ['-xf', join(staging, 'wix.zip'), '-C', staging]);
  rmSync(join(staging, 'wix.zip'));
  renameSync(staging, folder);
  return folder;
}
