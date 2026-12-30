// What the runtime was doing when a page of it gave no answer.
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';

import { DEBUG } from '../release/build.mjs';

/** The debugger of the Windows SDK, which CI's runner has. */
const CDB = join(process.env['ProgramFiles(x86)'] ?? '', 'Windows Kits/10/Debuggers/x64/cdb.exe');

/**
 * Prints where each thread of the runtime `pid` is, if this computer has the debugger that tells.
 * @param {number} pid
 */
export function printStacks(pid) {
  if (!existsSync(CDB)) return;
  // Without stopping it for good, and at most 256 calls of each thread, as Tauri's own take over 64.
  const args = ['-pv', '-p', String(pid), '-y', DEBUG.folder, '-c', '~*kc 100; q'];
  const { stdout } = spawnSync(CDB, args, { encoding: 'utf8', timeout: 60_000 });
  console.error(`The threads of the runtime:\n${stdout}`);
}
