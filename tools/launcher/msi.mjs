// The MSIs of `pnpm test:launcher --msi` (docs/adr/0021-releases-and-updates.md), installed silently
// and removed again. They change the computer, so they run on CI's runners only, which are thrown
// away after:
// 8. The newer version, then the older, install for every user, each runtime in its own folder
//    beside the one launcher, which owns `qordia://` links, with `POLICYFILE` written as machine
//    policy.
// 9. The launcher installed takes back the user's own links, and opens a desk with no pin on the
//    newest runtime installed.
// 10. Removing the newer version leaves the older and the launcher, and removing the older leaves
//     nothing behind.
// 11. The older version, then the newer, install for the user alone, under `HKCU`, and leave
//     nothing behind once removed, the newer first.
import { equal } from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { MACHINE, SCOPES, USER, msiName, unpacked, writeMsi } from '../release/msi.mjs';
import { stopDesk } from '../runtime/launch.mjs';
import { powershell } from '../runtime/programs.mjs';
import { launched, runsOn } from './launching.mjs';

const LINKS = 'Software\\Classes\\qordia';
const POLICY = 'HKLM\\Software\\Policies\\Qordia';
/** What machine policy the MSI writes, and what is read back. */
const POLICY_FILE = { UpdateMode: 'managed' };

/**
 * What the checks take from `run.mjs`: its folder, with the mirror of the releases of `versions`,
 * the oldest first; the launcher; what it runs with; and a desk with no pin.
 * @typedef {{
 *   folder: string,
 *   versions: readonly [string, string],
 *   launcher: string,
 *   env: NodeJS.ProcessEnv,
 *   desk: string,
 * }} Installs
 */

/**
 * Runs the checks of the MSIs, and leaves the computer as it was.
 * @param {Installs} installs
 */
export async function checkMsis(installs) {
  const [machine, user] = [MACHINE, USER];
  const [older, newer] = installs.versions;
  const msis = await built(installs);
  const msi = (/** @type {string} */ version, /** @type {Scope} */ scope) =>
    join(msis, `${msiName(version, process.arch, scope)}.msi`);
  try {
    const policy = join(installs.folder, 'policy.json');
    writeFileSync(policy, JSON.stringify(POLICY_FILE));
    install(msi(newer, machine), [`POLICYFILE="${policy}"`]);
    install(msi(older, machine));
    const folder = installed(machine, installs.versions);
    equal(registry(POLICY, 'UpdateMode'), POLICY_FILE.UpdateMode, 'POLICYFILE');
    console.log(`8. ${newer}, then ${older}, install for every user, with machine policy.`);

    await opensOn(installs, folder, newer);
    console.log(`9. The launcher installed for every user opens a desk on ${newer}.`);

    remove(msi(newer, machine));
    installed(machine, [older]);
    remove(msi(older, machine));
    gone(machine);
    console.log(`10. Removing ${newer}, then ${older}, leaves the older, then nothing.`);

    install(msi(older, user));
    install(msi(newer, user));
    installed(user, installs.versions);
    remove(msi(newer, user));
    installed(user, [older]);
    remove(msi(older, user));
    gone(user);
    console.log(`11. ${older}, then ${newer}, install for the user alone, and leave nothing.`);
  } finally {
    for (const version of installs.versions) {
      for (const scope of SCOPES) remove(msi(version, scope), true);
    }
    removeKey(POLICY);
  }
}

/** @typedef {import('../release/msi.mjs').Scope} Scope */

/**
 * Writes the MSIs of each version, from its runtime package on the mirror, and gives their folder.
 * @param {Installs} installs
 */
async function built({ folder, versions, launcher }) {
  const msis = join(folder, 'msis');
  for (const version of versions) {
    const released = join(folder, 'mirror', `v${version}`);
    const tgz = readdirSync(released).find((file) => file.endsWith('.tgz'));
    if (tgz === undefined) throw new Error(`no package of ${version}`);
    const files = unpacked(join(released, tgz), join(folder, 'unpacked', version));
    const release = { version, arch: process.arch, files, launcher };
    for (const scope of SCOPES) await writeMsi(release, scope, msis);
  }
  return msis;
}

/**
 * Opens the desk with no pin through the launcher installed in `folder`, once the user's own links
 * name some other program, and checks that it runs on `version` from there, with the links taken
 * back.
 * @param {Installs} installs
 * @param {string} folder
 * @param {string} version
 */
async function opensOn({ folder: work, env, desk }, folder, version) {
  const links = `HKCU\\${LINKS}`;
  powershell(
    `New-Item -Path 'HKCU:\\${LINKS}\\shell\\open\\command' -Force | Set-ItemProperty -Name '(default)' -Value 'elsewhere.exe "%1"'`,
  );
  // A user folder of its own, as the launcher's test marked versions in the first one.
  const user = join(work, 'user-installed');
  const launcher = join(folder, 'qordia-launcher.exe');
  const log = join(work, 'installed.log');
  let said = '';
  try {
    said = await launched(
      launcher,
      ['--manifest', desk],
      { ...env, QORDIA_TEST_USER_FOLDER: user },
      log,
    );
    const runs = runsOn(desk);
    equal(runs.keptIn.toLowerCase(), folder.toLowerCase(), "the runtimes are the installer's");
    equal(runs.version, version, 'the version a desk with no pin runs on');
    equal(registryKey(links), false, "the user's own links, once taken back");
  } catch (error) {
    if (said !== '') console.error(`The installed launcher said:\n${said}`);
    throw error;
  } finally {
    stopDesk(desk);
    // The links written above, should the launcher not have taken them back.
    removeKey(links);
  }
}

/**
 * Checks that the MSIs of `scope` installed the launcher, its links and the runtime of each of
 * `versions`, and gives the folder they are in.
 * @param {Scope} scope
 * @param {readonly string[]} versions
 */
function installed(scope, versions) {
  const folder = folderOf(scope);
  const launcher = join(folder, 'qordia-launcher.exe');
  if (!existsSync(launcher)) throw new Error(`no launcher in ${folder}`);
  const opens = registry(`${scope.root}\\${LINKS}\\shell\\open\\command`, '');
  equal(opens, `"${launcher}" "%1"`, `what opens qordia:// links under ${scope.root}`);
  const kept = readdirSync(join(folder, 'runtimes')).sort();
  equal(kept.join(), [...versions].sort().join(), `the runtimes in ${folder}`);
  for (const version of versions) {
    const statement = join(folder, 'runtimes', version, 'qordia-runtime.json');
    if (!existsSync(statement)) throw new Error(`${version} has no statement in ${folder}`);
  }
  return folder;
}

/**
 * Checks that nothing the MSIs of `scope` installed is left.
 * @param {Scope} scope
 */
function gone(scope) {
  const folder = folderOf(scope);
  if (existsSync(folder)) throw new Error(`${folder} is left`);
  for (const key of [LINKS, 'Software\\Qordia']) {
    equal(registryKey(`${scope.root}\\${key}`), false, `${scope.root}\\${key}, once removed`);
  }
}

/**
 * The folder the MSIs of `scope` install into.
 * @param {Scope} scope
 */
function folderOf(scope) {
  const local = process.env['LOCALAPPDATA'] ?? '';
  const programs = process.env['ProgramW6432'] ?? process.env['ProgramFiles'] ?? '';
  return scope === USER ? join(local, 'Programs', 'Qordia') : join(programs, 'Qordia');
}

/**
 * Installs `msi` silently, with `properties`, logging beside it.
 * @param {string} msi
 * @param {string[]} [properties]
 */
function install(msi, properties = []) {
  msiexec(['/i', `"${msi}"`, ...properties], `${msi}.install.log`);
}

/**
 * Removes the product of `msi` silently, logging beside it; if `quietly`, as cleaning up does,
 * whether or not it is installed.
 * @param {string} msi
 * @param {boolean} [quietly]
 */
function remove(msi, quietly = false) {
  msiexec(['/x', `"${msi}"`], `${msi}.remove.log`, quietly);
}

/**
 * Runs msiexec with `args`, which it takes as written, logging to `log`, and fails unless it ends
 * well or, if `quietly`, whatever it ends with.
 * @param {string[]} args
 * @param {string} log
 * @param {boolean} [quietly]
 */
function msiexec(args, log, quietly = false) {
  const all = [...args, '/qn', '/norestart', '/l*v', `"${log}"`];
  const stdio = quietly ? 'ignore' : 'inherit';
  const ran = spawnSync('msiexec', all, { windowsVerbatimArguments: true, stdio });
  // 3010: it is done once Windows restarts.
  if (quietly || ran.status === 0 || ran.status === 3010) return;
  throw new Error(`msiexec ${args.join(' ')} ended with ${String(ran.status)}:\n${failed(log)}`);
}

/**
 * What the verbose log `log` of msiexec says up to the action that failed, as the test's folder is
 * removed with the log.
 * @param {string} log
 */
function failed(log) {
  const bytes = readFileSync(log);
  const text = bytes.subarray(0, 2).equals(Buffer.from([0xff, 0xfe]))
    ? bytes.toString('utf16le')
    : bytes.toString('utf8');
  const at = text.indexOf('Return value 3.');
  return at < 0 ? text.slice(-6_000) : text.slice(Math.max(0, at - 6_000), at + 200);
}

/**
 * The value `name` of the registry key `key`, '' for its default, or undefined.
 * @param {string} key
 * @param {string} name
 */
function registry(key, name) {
  const value = powershell(
    `$k = Get-Item -LiteralPath 'Registry::${key}' -ErrorAction Ignore; if ($k) { $k.GetValue('${name}') }`,
  ).trim();
  return value === '' ? undefined : value;
}

/**
 * Whether the registry key `key` is there.
 * @param {string} key
 */
function registryKey(key) {
  return powershell(`Test-Path -LiteralPath 'Registry::${key}'`).trim() === 'True';
}

/**
 * Removes the registry key `key`, if it is there.
 * @param {string} key
 */
function removeKey(key) {
  const path = `'Registry::${key}'`;
  powershell(`if (Test-Path -LiteralPath ${path}) { Remove-Item -LiteralPath ${path} -Recurse }`);
}
