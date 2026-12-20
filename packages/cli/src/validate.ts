/**
 * `qordia validate`: a desk's manifest and the manifests of its modules on this computer, or a file
 * of machine policy, checked as the runtime checks them, each problem told where it is.
 */
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { deskFile } from './desk';
import { checkDesk, checkModule, checkPolicy, moduleFolders } from './engine';
import { DOCS, describeIssues } from './issues';

/** What a module's folder holds. */
const MODULE = 'qordia-module.json';
const MODULE_DOCS = `${DOCS}modules#the-manifest`;
const POLICY_DOCS = `${DOCS}policy#settings`;

/** The problems of the desk of `manifest` and of its modules' manifests, each a paragraph. */
export async function validateDesk(manifest: string): Promise<string[]> {
  const bytes = readFileSync(manifest);
  const text = new TextDecoder().decode(bytes);
  const desk = await checkDesk(bytes, pathToFileURL(manifest).href);
  if (desk.issues.length > 0) return [describeIssues(manifest, text, desk.issues)];
  const problems: string[] = [];
  for (const { path, url } of moduleFolders(desk)) {
    const file = join(fileURLToPath(url), MODULE);
    if (!existsSync(file)) {
      const problem = `${file} is not there`;
      const fix = `name the folder of a module, which holds its ${MODULE}`;
      problems.push(describeIssues(manifest, text, [{ path, problem, fix }]));
      continue;
    }
    const module = readFileSync(file);
    const issues = await checkModule(module, pathToFileURL(file).href);
    if (issues.length > 0) {
      problems.push(describeIssues(file, new TextDecoder().decode(module), issues, MODULE_DOCS));
    }
  }
  return problems;
}

/**
 * The file of machine policy `file`, read as the computer's: its problems, each a paragraph, and
 * a line for each setting it sets, which says what that setting does.
 */
export async function validatePolicy(
  file: string,
): Promise<{ problems: string[]; settings: string[] }> {
  const bytes = readFileSync(file);
  const { issues, settings } = await checkPolicy(bytes);
  const text = new TextDecoder().decode(bytes);
  const problems = issues.length === 0 ? [] : [describeIssues(file, text, issues, POLICY_DOCS)];
  return {
    problems,
    settings: settings.map(({ name, description }) => `${name}: ${description}`),
  };
}

/** A desk or a file of machine policy, checked: `qordia validate`, and `qordia mcp`'s `validate`. */
export interface Validation {
  readonly ok: boolean;
  /** Each problem, a paragraph for each file that has any. */
  readonly problems: string[];
  /** What each setting of a file of policy does. */
  readonly settings: string[];
  /** What `qordia validate` prints. */
  readonly text: string;
}

/** Checks the desk of the file `manifest` or, if `policy` names one, a file of machine policy. */
export async function validation(given: {
  manifest: string;
  policy?: string | undefined;
}): Promise<Validation> {
  if (given.policy !== undefined) {
    const { problems, settings } = await validatePolicy(given.policy);
    const set = settings.length === 0 ? ['It sets nothing Qordia knows.'] : settings;
    const text = [...problems, `${given.policy} sets:`, ...set].join('\n');
    return { ok: problems.length === 0, problems, settings, text };
  }
  const { manifest } = deskFile(given.manifest);
  const problems = await validateDesk(manifest);
  const ok = problems.length === 0;
  const text = ok ? `${manifest} has no problems.` : problems.join('\n');
  return { ok, problems, settings: [], text };
}
