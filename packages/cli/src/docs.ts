/**
 * The docs and schemas of this CLI's version, which its package holds and `qordia mcp` serves: each
 * page's Markdown copy and a search of their sections, made by the site's own code, and the schemas
 * of the files a desk's author writes.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { HOST, address } from '@qordia/site/links';
import { copyOf, pagesOf } from '@qordia/site/llms';
import { SEARCH, type Section, bestFit, plain, sectionsOf } from '@qordia/site/sections';
import MiniSearch from 'minisearch';

import { filesBelow } from './files';
import { shippedFolder } from './own';

/** The most files of the docs, which reading them never goes past. */
const MOST_FILES = 256;
/** The most of a section's text a search gives, in characters. */
const MOST_TEXT = 2000;

/** A section of the docs that a search found. */
export interface Hit {
  title: string;
  /** The page the section is on, and the sections it is in. */
  page: string;
  url: string;
  text: string;
}

/** The docs of this CLI's version. */
export interface Docs {
  /** The Markdown copy of the page at the docs address `url`, such as `/docs/manifest#apps`. */
  read(url: string): string;
  /** The sections that fit `query` best, as the site's search finds them. */
  search(query: string): Hit[];
}

/** Reads the docs in `folder`, by default the CLI's own. */
export function loadDocs(folder = shippedFolder('docs')): Docs {
  const pages = pagesOf(
    filesBelow(folder, MOST_FILES)
      .filter((file) => copyOf(file) !== undefined)
      .map((file) => ({ file, text: readFileSync(join(folder, file), 'utf8') })),
  );
  const words = MiniSearch.getDefault('tokenize') as (text: string) => string[];
  const index = new MiniSearch<Section>({
    fields: [...SEARCH.fields],
    storeFields: ['title', 'titles', 'text'],
    // A section's text is Markdown, which the site's index has as the page shows it.
    tokenize: (text) => words(plain(text)),
  });
  index.addAll([...pages].flatMap(([at, { copy }]) => sectionsOf(copy, at)));
  return {
    read: (url) => {
      const copy = pages.get(addressOf(url))?.copy;
      if (copy !== undefined) return copy;
      throw new Error(
        `${url} is not a page of the docs: search_docs finds them, and ${HOST}/llms.txt lists them`,
      );
    },
    search: (query) =>
      bestFit(index, query).map(({ id, title, page, text }) => ({
        title,
        page,
        url: HOST + id,
        text: text.slice(0, MOST_TEXT),
      })),
  };
}

/** The address of the page `url` names, on the site or as a path, its copy's or its own. */
function addressOf(url: string): string {
  const { origin, pathname } = new URL(url, `${HOST}/`);
  if (origin !== HOST) throw new Error(`${url} is not on ${HOST}`);
  return address(pathname.slice(1));
}

/** The names of the schemas in `folder`, by default the CLI's own, such as `theme.v1`. */
export function schemaNames(folder = shippedFolder('schemas')): string[] {
  return readdirSync(folder)
    .filter((file) => file.endsWith('.json'))
    .map((file) => file.slice(0, -'.json'.length))
    .sort();
}

/** The schema `name` in `folder`, by default the CLI's own. */
export function readSchema(name: string, folder = shippedFolder('schemas')): string {
  if (!schemaNames(folder).includes(name)) throw new Error(`there is no schema ${name}`);
  return readFileSync(join(folder, `${name}.json`), 'utf8');
}
