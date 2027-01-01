// The programs that `pnpm test:native` has the desk start, and what they say. Windows only.
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

import { poll } from '../runtime/devtools.mjs';
import { powershell } from '../runtime/programs.mjs';

/**
 * What the program of `App.cs` says: of its start, or that it was asked to close.
 * @typedef {{ pid: number, what: 'started', said: { args: string[], folder: string, bridge: boolean } }} Start
 * @typedef {Start | { pid: number, what: 'asked to close', said: string }} Said
 */

const SOURCE = resolve('tools/native/App.cs');
const APP_PATHS = 'Software\\Microsoft\\Windows\\CurrentVersion\\App Paths';

/**
 * Compiles `App.cs` into `file`, with the compiler that Windows has, and with `options` of that.
 * @param {string} file
 * @param {string} [options]
 */
export function compile(file, options = '') {
  mkdirSync(dirname(file), { recursive: true });
  powershell(`$how = New-Object System.CodeDom.Compiler.CompilerParameters
    $how.GenerateExecutable = $true
    $how.OutputAssembly = '${file}'
    $how.CompilerOptions = '/target:winexe ${options}'
    $how.ReferencedAssemblies.AddRange(@('System.dll', 'System.Core.dll', 'System.Web.Extensions.dll', 'System.Windows.Forms.dll'))
    Add-Type -Path '${SOURCE}' -CompilerParameters $how`);
}

/**
 * Copies this Node.js, which its publisher signed, to `file` with one byte changed.
 * @param {string} file
 */
export function changedNode(file) {
  mkdirSync(dirname(file), { recursive: true });
  copyFileSync(process.execPath, file);
  const bytes = readFileSync(file);
  const middle = Math.floor(bytes.length / 2);
  bytes[middle] = (bytes[middle] ?? 0) ^ 1;
  writeFileSync(file, bytes);
}

/**
 * Registers `program` as `name` for this user alone, as a program of theirs could, or takes that away.
 * @param {string} name
 * @param {string} [program]
 */
export function registerForUser(name, program) {
  const key = `HKCU\\${APP_PATHS}\\${name}`;
  const args = program === undefined ? ['delete', key] : ['add', key, '/ve', '/d', program];
  execFileSync('reg', [...args, '/f']);
}

/** Whether the programs that this one starts run as an administrator. */
export function isAdministrator() {
  const told = powershell(`$who = [Security.Principal.WindowsIdentity]::GetCurrent()
    $administrator = [Security.Principal.WindowsBuiltInRole]::Administrator
    ([Security.Principal.WindowsPrincipal]$who).IsInRole($administrator)`);
  return told.trim() === 'True';
}

/**
 * The manifest entry of the native app `appId`, whose program is at `path`.
 * @param {string} appId
 * @param {string} path
 * @param {string} [args]
 * @param {object} [native]
 */
export function native(appId, path, args = '', native = {}) {
  return { appId, title: appId, type: 'native', details: { path, arguments: args }, native };
}

/** What the program in one folder said, while the desk ran and after. */
export class Told {
  /** @param {string} folder */
  constructor(folder) {
    this.file = join(folder, 'said.txt');
  }

  /** @returns {Said[]} */
  all() {
    if (!existsSync(this.file)) return [];
    const lines = readFileSync(this.file, 'utf8').split('\n').slice(0, -1);
    return lines.map((line) => {
      /** @type {unknown} */
      const said = JSON.parse(line);
      return /** @type {Said} */ (said);
    });
  }

  /**
   * Its starts with `argument` among the arguments, once there are `count`.
   * @param {string} argument
   * @param {number} [count]
   */
  starts(argument, count = 1) {
    const found = () => {
      const starts = this.all().flatMap((it) =>
        it.what === 'started' && it.said.args.includes(argument) ? [it] : [],
      );
      return Promise.resolve(starts.length >= count ? starts : undefined);
    };
    return poll(found, 30_000, `no program started with ${argument} ${String(count)} times`);
  }

  /**
   * Whether the process `pid` was asked to close.
   * @param {number} pid
   */
  wasAsked(pid) {
    return this.all().some((it) => it.what === 'asked to close' && it.pid === pid);
  }
}

/**
 * Ends every program that runs from `folder` or below it, as the desk leaves them running.
 * @param {string} folder
 */
export function endAll(folder) {
  const own = `$_.Path -and $_.Path.StartsWith('${folder}\\')`;
  powershell(`Get-Process | Where-Object { ${own} } | Stop-Process -Force`);
}

/**
 * Whether the process `pid` runs.
 * @param {number} pid
 */
export function runs(pid) {
  try {
    return process.kill(pid, 0);
  } catch {
    return false;
  }
}
