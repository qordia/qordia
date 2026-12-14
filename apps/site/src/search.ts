import index from '@localSearchIndex';
import type MiniSearch from 'minisearch';

/** A section of the docs. */
export interface Hit {
  title: string;
  /** The page the section is on, and the sections it is in. */
  page: string;
  href: string;
}

interface Section {
  id: string;
  title: string;
  titles: string[];
}

let loading: Promise<MiniSearch<Section>> | undefined;

/** Loads the index, which VitePress builds from the docs, the first time somebody searches. */
function load(): Promise<MiniSearch<Section>> {
  loading ??= (async () => {
    const [root, { default: Search }] = await Promise.all([
      index['root']?.(),
      import('minisearch'),
    ]);
    const json = root?.default;
    if (json === undefined) throw new Error('the docs have no search index');
    const fields = ['title', 'titles', 'text'];
    return Search.loadJSON<Section>(json, { fields, storeFields: ['title', 'titles'] });
  })().catch((error: unknown) => {
    loading = undefined;
    throw error;
  });
  return loading;
}

const HITS = 8;

/** The sections of the docs that fit `words` best. */
export async function search(words: string): Promise<Hit[]> {
  const sections = await load();
  const options = { fuzzy: 0.2, prefix: true, boost: { title: 4, text: 2 } };
  return sections
    .search(words, options)
    .slice(0, HITS)
    .map(({ id, title, titles }) => ({
      title: title as string,
      page: (titles as string[]).join(', '),
      href: id as string,
    }));
}
