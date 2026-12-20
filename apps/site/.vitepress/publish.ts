import { cpSync, existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { SiteConfig } from 'vitepress';

import { brokenLinks, readPage } from '../src/check';
import { HOST, isServedSchema } from '../src/links';
import { llmsFull, llmsTxt, pagesOf } from '../src/llms';

const ROOT = join(import.meta.dirname, '../../..');
const REFERENCE = join(ROOT, 'docs/api');

/** Every file under `folder`, as a path in it with `/` between its parts. */
const filesOf = (folder: string): string[] =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name).slice(folder.length + 1))
    .map((file) => file.replaceAll('\\', '/'));

/** Copies the schemas to the addresses their `$id`s name. */
function publishSchemas(outDir: string): void {
  for (const path of filesOf(join(ROOT, 'schemas')).map((file) => `schemas/${file}`)) {
    if (!isServedSchema(path)) continue;
    const { $id } = JSON.parse(readFileSync(join(ROOT, path), 'utf8')) as { $id?: string };
    if ($id !== `${HOST}/${path}`) {
      throw new Error(`${path} has the $id ${String($id)}, which is not its address`);
    }
    cpSync(join(ROOT, path), join(outDir, path));
  }
}

/** Writes the Markdown copy of each page beside it, `/llms.txt` and `/llms-full.txt`. */
function publishForAi({ outDir, srcDir, pages: files, site }: SiteConfig): void {
  const pages = pagesOf(
    files.map((file) => ({ file, text: readFileSync(join(srcDir, file), 'utf8') })),
  );
  for (const { copy, at } of pages.values()) writeFileSync(join(outDir, at), copy);
  writeFileSync(join(outDir, 'llms.txt'), llmsTxt(pages, site.description));
  writeFileSync(join(outDir, 'llms-full.txt'), llmsFull(pages));
}

/** Adds what is not a page of `docs/`, then checks every link of the site's pages. */
export function publish(config: SiteConfig): void {
  const { outDir } = config;
  if (!existsSync(join(REFERENCE, 'index.html'))) {
    throw new Error('the site links to the SDK reference: run `pnpm reference` first');
  }
  cpSync(REFERENCE, join(outDir, 'reference'), { recursive: true });
  publishSchemas(outDir);
  publishForAi(config);

  const files = filesOf(outDir);
  const pages = files
    .filter((file) => file.endsWith('.html') && !file.startsWith('reference/'))
    .map((file) => readPage(file, readFileSync(join(outDir, file), 'utf8')));
  const served = new Set(['/reference/', ...files.map((file) => `/${file}`)]);
  const broken = brokenLinks(pages, served);
  if (broken.length > 0) throw new Error(`broken links:\n${broken.join('\n')}`);
}
