// `qordia extension pack`: the npm packages of an extension whose program is a binary, one for each
// platform, so that npm installs only the binary the computer runs. See docs/manifest.md#extensions.
import { chmod, copyFile, mkdir, readFile, readdir, stat, writeFile } from 'node:fs/promises';
import { basename, join } from 'node:path';

import type { ModuleManifest, ProgramPlatform } from '@qordia/module';

/** A binary of the extension: Node.js's name for its platform, such as `win32-x64`, and its file. */
export interface Binary {
  platform: string;
  file: string;
}

type Json = Record<string, unknown>;

/** The platforms the runtime runs a binary on, as the module manifest's schema names them. */
const PLATFORMS: Record<ProgramPlatform, true> = {
  'darwin-arm64': true,
  'darwin-x64': true,
  'linux-arm64': true,
  'linux-x64': true,
  'win32-arm64': true,
  'win32-x64': true,
};
/** What a platform's package takes from the extension's package.json. */
const SHARED = ['version', 'license', 'author', 'repository', 'homepage'];
/** What the extension's own package does not take from its package.json. */
const LEFT_OUT = new Set(['scripts', 'devDependencies', 'private']);
/** The files npm always packs, which the extension's own package takes from its folder. */
const NOTICES = /^(readme|license|licence|notice)(\..+)?$/i;

/**
 * Writes into `out` the npm packages of the extension in `folder`: for each of the `binaries`, a
 * package that npm installs only on its platform, then the extension's own, which lists them as
 * optional dependencies and names their files in the `process.bin` of its `qordia-module.json`.
 * Returns the folders written, in the order to publish them. Changes nothing in `folder`.
 */
export async function packExtension(
  folder: string,
  binaries: readonly Binary[],
  out: string,
): Promise<string[]> {
  const pkg = await readJson(join(folder, 'package.json'));
  const module = await readJson<ModuleManifest>(join(folder, 'qordia-module.json'));
  const { name, version } = named(pkg);
  await checked(binaries, module);
  const written: string[] = [];
  const bin: Record<string, string> = {};
  const optional: Record<string, string> = {};
  for (const binary of binaries) {
    const platform = `${name}-${binary.platform}`;
    const file = basename(binary.file);
    const at = join(out, folderOf(platform));
    await writePlatform(pkg, platform, binary, at);
    written.push(at);
    bin[binary.platform] = `${platform}/bin/${file}`;
    optional[platform] = version;
  }
  const own = join(out, folderOf(name));
  await mkdir(own, { recursive: true });
  const kept = Object.entries(pkg).filter(([key]) => !LEFT_OUT.has(key));
  const optionalDependencies = {
    ...(pkg['optionalDependencies'] as Json | undefined),
    ...optional,
  };
  await writeJson(join(own, 'package.json'), {
    ...Object.fromEntries(kept),
    files: ['qordia-module.json'],
    optionalDependencies,
  });
  await writeJson(join(own, 'qordia-module.json'), { ...module, process: { bin } });
  for (const notice of (await readdir(folder)).filter((file) => NOTICES.test(file))) {
    await copyFile(join(folder, notice), join(own, notice));
  }
  return [...written, own];
}

/** The name and version of the package `pkg`. */
function named(pkg: Json): { name: string; version: string } {
  const { name, version } = pkg;
  if (typeof name !== 'string' || typeof version !== 'string') {
    throw new Error('package.json has no name or no version: give it both');
  }
  return { name, version };
}

/** Throws unless each of the `binaries` is a file for a platform of its own, for `module`. */
async function checked(binaries: readonly Binary[], module: ModuleManifest): Promise<void> {
  if (module.main !== undefined) {
    throw new Error(
      'the module has a main script, which makes it a web module: an extension has a process in place of main',
    );
  }
  if (module.process?.node !== undefined) {
    throw new Error(
      'the extension runs a script on Node.js, which needs no package for each platform: publish its folder as it is',
    );
  }
  const seen = new Set<string>();
  for (const { platform, file } of binaries) {
    if (!Object.hasOwn(PLATFORMS, platform)) {
      const names = Object.keys(PLATFORMS).join(', ');
      throw new Error(`${platform} is not a platform the desk runs a binary on: use ${names}`);
    }
    if (seen.has(platform)) {
      throw new Error(`${platform} has two binaries: give one`);
    }
    seen.add(platform);
    const found = await stat(file).catch(() => undefined);
    if (found?.isFile() !== true) {
      throw new Error(`${file} is not a file: build the binary for ${platform} first`);
    }
  }
}

/**
 * Writes into `folder` the package `name` of the extension `pkg` that holds `binary`, which npm
 * installs only on its platform.
 */
async function writePlatform(
  pkg: Json,
  name: string,
  binary: Binary,
  folder: string,
): Promise<void> {
  const [os, cpu] = binary.platform.split('-');
  const shared = SHARED.filter((key) => key in pkg).map((key): [string, unknown] => [
    key,
    pkg[key],
  ]);
  await mkdir(join(folder, 'bin'), { recursive: true });
  await writeJson(join(folder, 'package.json'), {
    name,
    description: `The program of ${String(pkg['name'])} for ${binary.platform}.`,
    ...Object.fromEntries(shared),
    os: [os],
    cpu: [cpu],
    files: ['bin'],
    // Yarn's Plug'n'Play otherwise keeps it in a zip, which no program can run from.
    preferUnplugged: true,
  });
  const file = join(folder, 'bin', basename(binary.file));
  await copyFile(binary.file, file);
  // npm keeps the mode a file has in the package.
  await chmod(file, 0o755);
}

/** The folder of the package `name`: its name without `@` or `/`. */
export function folderOf(name: string): string {
  return name.replace(/^@/, '').replace('/', '-');
}

async function readJson<T = Json>(file: string): Promise<T> {
  const text = await readFile(file, 'utf8').catch(() => {
    throw new Error(`${file} is not there: pack the folder of an extension`);
  });
  return JSON.parse(text) as T;
}

async function writeJson(file: string, json: Json): Promise<void> {
  await writeFile(file, `${JSON.stringify(json, null, 2)}\n`);
}
