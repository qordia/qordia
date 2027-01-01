// The audit files of one run of the runtime, in the audit folder every desk shares, checked by
// `qordia audit verify` as IT would check them. Windows only for now. See docs/telemetry.md.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { KEPT } from './launch.mjs';
import { qordia } from './programs.mjs';

/** The runtime's audit folder. */
const AUDIT = join(KEPT, 'audit');
/** When this test began, as audit files name the start of their run. */
const SINCE = new Date().toISOString().replace(/[-:.]/g, '');

/**
 * The audit files of the last run of the runtime, since this test began, that was process `pid`: Windows
 * may give two desks of one test the same id.
 * @param {number} pid
 */
export function auditFiles(pid) {
  if (!existsSync(AUDIT)) return [];
  const name = new RegExp(`^(\\d{8}T\\d{9}Z)-${String(pid)}-(\\d+)\\.ndjson$`);
  const runs = readdirSync(AUDIT).flatMap((file) => {
    const [, start = '', seq = ''] = name.exec(file) ?? [];
    return start >= SINCE ? [{ file: join(AUDIT, file), start, seq: Number(seq) }] : [];
  });
  const last = runs
    .map(({ start }) => start)
    .sort()
    .at(-1);
  const files = runs.filter(({ start }) => start === last);
  return files.sort((a, b) => a.seq - b.seq).map(({ file }) => file);
}

/**
 * The log files of the run of the runtime that was process `pid`.
 * @param {number} pid
 */
export function logFiles(pid) {
  const logs = join(KEPT, 'logs');
  const named = readdirSync(logs).filter((file) => file.includes(`-${String(pid)}-`));
  return named.map((file) => join(logs, file));
}

/**
 * Checks that none of `files` has any of `secrets`.
 * @param {string[]} files
 * @param {string[]} secrets
 */
export function noneHas(files, ...secrets) {
  for (const file of files) {
    const text = readFileSync(file, 'utf8');
    const nth = secrets.findIndex((secret) => text.includes(secret));
    if (nth >= 0) throw new Error(`${file} has text ${String(nth)}, which it may not`);
  }
}

/**
 * Runs `qordia audit verify` on the audit files and folders `paths`: it throws if a chain is
 * broken.
 * @param {string[]} paths
 */
export function verifyAudit(paths) {
  qordia('audit', 'verify', ...paths);
}

/**
 * @typedef {{ type: string, code?: string } & Record<string, unknown>} AuditRecord
 */

/**
 * The audit records of the run that was process `pid`, once `qordia audit verify` has found its
 * chain whole.
 * @param {number} pid
 * @returns {AuditRecord[]}
 */
export function auditRecords(pid) {
  const files = auditFiles(pid);
  if (files.length === 0)
    throw new Error(`the runtime, process ${String(pid)}, kept no audit file`);
  verifyAudit(files);
  const lines = files.flatMap((file) => readFileSync(file, 'utf8').split('\n'));
  const records = lines.filter((line) => line !== '');
  return records.map((line) => {
    /** @type {unknown} */
    const record = JSON.parse(line);
    return /** @type {AuditRecord} */ (record);
  });
}
