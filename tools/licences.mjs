// The licence texts of the packages of others that something of ours holds, npm's and crates.
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

/**
 * A package of others: what it is, where its source is, and the texts of its licences.
 * @typedef {{ name: string, version: string, licence: string, source: string, texts: string[] }} Notice
 */

const LICENCE_FILE = /^(?:licen[cs]e|copying|unlicense)(?:[-._].*)?$/i;
/** What a package may have beside its licence, and is none. */
const NOTICE_FILE = /^(?:copyright|notice)(?:[-._].*)?$/i;

/**
 * The texts of the files in `folder` whose names match `names`, in the order of their names.
 * @param {string} folder
 * @param {RegExp} names
 */
function textsOf(folder, names) {
  return readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && names.test(entry.name))
    .map(({ name }) => name)
    .sort()
    .map((name) => readFileSync(join(folder, name), 'utf8').replaceAll('\r\n', '\n').trim());
}

/**
 * The texts of the licences of the package `name` by `authors` in `folder`, under the expression
 * `licence`: those it has, else a standard one, and its notices.
 * @param {string} folder
 * @param {string} name
 * @param {string} licence
 * @param {string[]} authors
 */
export function licenceTexts(folder, name, licence, authors) {
  const own = textsOf(folder, LICENCE_FILE);
  const texts = own.length > 0 ? own : [standardText(name, licence, authors)];
  return [...texts, ...textsOf(folder, NOTICE_FILE)];
}

/**
 * The texts of the licences in the folders inside `folder`, where a crate has the C code it builds.
 * @param {string} folder
 */
export function innerTexts(folder) {
  const inside = readdirSync(folder, { withFileTypes: true }).filter((it) => it.isDirectory());
  return inside.flatMap(({ name }) => textsOf(join(folder, name), LICENCE_FILE));
}

/**
 * The standard text of a licence that the expression `licence` lets us take, for `name` by
 * `authors`, whose package has no file of it. It reads only a plain list of choices.
 * @param {string} name
 * @param {string} licence
 * @param {string[]} authors
 */
export function standardText(name, licence, authors) {
  const plain = !/[()]| AND /.test(licence);
  const choices = plain ? licence.split(/ OR |\//).map((choice) => choice.trim()) : [];
  if (choices.includes('Apache-2.0')) return readFileSync('LICENSE-APACHE', 'utf8').trim();
  if (choices.includes('MIT')) {
    const who = authors.length > 0 ? authors.join(', ') : `The authors of ${name}`;
    const text = readFileSync('LICENSE-MIT', 'utf8').trim();
    return text.replace(/^Copyright .*$/m, () => `Copyright (c) ${who}`);
  }
  throw new Error(`${name} (${licence}) comes with no text of its licence: add where it is`);
}

/**
 * The notice of the npm package in `folder`.
 * @param {string} folder
 * @returns {Notice}
 */
export function npmNotice(folder) {
  /** @type {unknown} */
  const parsed = JSON.parse(readFileSync(join(folder, 'package.json'), 'utf8'));
  const { name, version, license, author } =
    /** @type {{ name: string, version: string, license: string, author?: unknown }} */ (parsed);
  const authors = typeof author === 'string' ? [author] : [];
  return {
    name,
    version,
    licence: license,
    source: `https://www.npmjs.com/package/${name}/v/${version}`,
    texts: licenceTexts(folder, name, license, authors),
  };
}

/**
 * The notices of the npm packages whose code is in the bundle that `metafile` describes.
 * @param {import('esbuild').Metafile} metafile
 */
export function bundledNotices({ outputs }) {
  const files = Object.values(outputs).flatMap(({ inputs }) => Object.entries(inputs));
  const folders = files.flatMap(([file, { bytesInOutput }]) => {
    const folder = /^.*node_modules\/(?:@[^/]+\/)?[^/]+(?=\/)/.exec(file)?.[0];
    return folder === undefined || bytesInOutput === 0 ? [] : [folder];
  });
  return [...new Set(folders)].sort().map(npmNotice);
}

const RULE = '='.repeat(80);

/**
 * The notices of `packages`, which `what` holds: each package, then each text once, with the
 * packages it is of.
 * @param {string} what
 * @param {Notice[]} packages
 */
export function noticesText(what, packages) {
  const sorted = [...packages].sort((a, b) => (named(a) < named(b) ? -1 : 1));
  /** @type {Map<string, { text: string, of: string[] }>} */
  const texts = new Map();
  for (const notice of sorted) {
    for (const text of notice.texts) {
      // Packages break the lines of the same text in different places.
      const words = text.split(/\s+/).join(' ');
      const found = texts.get(words) ?? { text, of: [] };
      if (!found.of.includes(named(notice))) found.of.push(named(notice));
      texts.set(words, found);
    }
  }
  const list = sorted.map((notice) => `${named(notice)} (${notice.licence})\n  ${notice.source}`);
  const each = [...texts.values()].map(
    ({ text, of }) => `${RULE}\n${of.join(', ')}\n${RULE}\n\n${text}\n`,
  );
  return `Third-party notices\n\n${what} holds the code of these packages, under the licences below.\n\n${list.join('\n')}\n\n${each.join('\n')}`;
}

/** @param {Notice} notice */
function named({ name, version }) {
  return `${name} ${version}`;
}
