/**
 * A manifest's problems as the CLI tells them: each where it is in the file, by line and column,
 * with its fix and the docs that explain the field.
 */
import { findNodeAtLocation, parseTree, type Node } from 'jsonc-parser';

import type { Issue } from './engine';

/** Qordia's docs. */
export const DOCS = 'https://qordia.app/docs/';
/** The section of the docs of each field of a desk's manifest. */
const SECTIONS: Readonly<Record<string, string>> = {
  apps: 'manifest#apps',
  modules: 'manifest#modules',
  extensions: 'manifest#extensions',
  theme: 'manifest#theme',
  strings: 'manifest#strings',
  team: 'manifest#team-defaults',
  auth: 'manifest#sign-in',
  state: 'manifest#layouts-and-state',
  runtime: 'cli#the-runtime',
};

/** One part of a JSON path: a field's name, a quoted key, or an index. */
const PART = /(?:^|\.)([A-Za-z_$][\w$-]*)|\[(\d+)\]|\[("(?:[^"\\]|\\.)*")\]/g;

/** The docs of the field of a desk's manifest at `path`. */
function manifestDocs(path: string): string {
  return DOCS + (SECTIONS[path.split(/[.[]/)[0] ?? ''] ?? 'manifest');
}

/**
 * Each of `issues`, in the JSON file `file` whose text is `text`, as a paragraph that ends with
 * `docs`, or else the docs of the field of a desk's manifest at its path.
 */
export function describeIssues(
  file: string,
  text: string,
  issues: readonly Issue[],
  docs?: string,
): string {
  const tree = parseTree(text);
  return issues
    .map(({ path, problem, fix }) => {
      const { line, column } = place(text, tree, path);
      const see = docs ?? manifestDocs(path);
      const at = path === '.' ? '' : `${path}: `;
      return `${file}:${String(line)}:${String(column)}: ${at}${problem}\n  fix: ${fix}\n  see ${see}`;
    })
    .join('\n');
}

/**
 * Where in `text`, parsed as `tree`, the JSON path `path` points: its field, or the nearest field
 * above it that the file has, at 1, 1 for the whole file.
 */
function place(
  text: string,
  tree: Node | undefined,
  path: string,
): { line: number; column: number } {
  const parts = [...path.matchAll(PART)].map(([, name, index, quoted]) =>
    index === undefined ? (name ?? (JSON.parse(quoted ?? '""') as string)) : Number(index),
  );
  let offset = 0;
  for (let length = parts.length; tree !== undefined && length > 0; length -= 1) {
    const node = findNodeAtLocation(tree, parts.slice(0, length));
    if (node !== undefined) {
      offset = node.parent?.type === 'property' ? node.parent.offset : node.offset;
      break;
    }
  }
  const before = text.slice(0, offset);
  const line = before.split('\n').length;
  return { line, column: offset - before.lastIndexOf('\n') };
}
