import index from '@localSearchIndex';
import type MiniSearch from 'minisearch';

import { SEARCH, type Section, bestFit } from './sections';

/** A section of the docs. */
export interface Hit {
  title: string;
  /** The page the section is on, and the sections it is in. */
  page: string;
  href: string;
}

/** What the index keeps of a section. */
type Kept = Pick<Section, 'id' | 'title' | 'titles'>;

let loading: Promise<MiniSearch<Kept>> | undefined;

/** Loads the index, which VitePress builds from the docs, the first time somebody searches. */
function load(): Promise<MiniSearch<Kept>> {
  loading ??= (async () => {
    const [root, { default: Search }] = await Promise.all([
      index['root']?.(),
      import('minisearch'),
    ]);
    const json = root?.default;
    if (json === undefined) throw new Error('the docs have no search index');
    return Search.loadJSON<Kept>(json, {
      fields: [...SEARCH.fields],
      storeFields: ['title', 'titles'],
    });
  })().catch((error: unknown) => {
    loading = undefined;
    throw error;
  });
  return loading;
}

/** The sections of the docs that fit `words` best. */
export async function search(words: string): Promise<Hit[]> {
  return bestFit(await load(), words).map(({ id, title, page }) => ({ title, page, href: id }));
}
