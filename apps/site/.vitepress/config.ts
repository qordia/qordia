import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { type HeadConfig, type SiteConfig, defineConfig } from 'vitepress';
import { type Plugin, defaultClientConditions, defaultServerConditions, normalizePath } from 'vite';

import { HOST, LEFT_OUT, REPOSITORY, address, resolveLink, route, slug } from '../src/links';
import { copyOf, descriptionOf } from '../src/llms';
import { publish } from './publish';

const DOCS = join(import.meta.dirname, '../../../docs');

/** The pages are in docs/, from where Vue, a package of this folder, cannot be found. */
const vueForDocs: Plugin = {
  name: 'vue-for-docs',
  enforce: 'pre',
  resolveId(id, importer, options) {
    if (!/^vue(\/|$)/.test(id) || !importer?.startsWith(normalizePath(DOCS))) return undefined;
    return this.resolve(id, import.meta.filename, { ...options, skipSelf: true });
  },
};

/** The link to the Markdown copy of `page`, a file of the site, if it has one. */
function markdownOf(page: string, { pages, rewrites }: SiteConfig): HeadConfig[] {
  const source = rewrites.inv[page] ?? page;
  const copy = pages.includes(source) ? copyOf(source) : undefined;
  return copy === undefined
    ? []
    : [['link', { rel: 'alternate', type: 'text/markdown', href: `/${copy}` }]];
}

const SUMMARY =
  'Free, open-source platform that turns web apps and micro-frontends into one desktop of native, linked windows. For Windows, with macOS in beta.';

/** What search engines read of the home page: which kind of thing Qordia is, and where it lives. */
const PRODUCT: HeadConfig = [
  'script',
  { type: 'application/ld+json' },
  JSON.stringify({
    '@context': 'https://schema.org',
    '@type': 'SoftwareApplication',
    name: 'Qordia',
    description: SUMMARY,
    url: `${HOST}/`,
    applicationCategory: 'DeveloperApplication',
    operatingSystem: 'Windows 11',
    offers: { '@type': 'Offer', price: 0, priceCurrency: 'USD' },
    sameAs: [REPOSITORY, 'https://www.npmjs.com/package/create-qordia'],
  }),
];

export default defineConfig({
  title: 'Qordia',
  description: SUMMARY,
  lang: 'en',
  srcDir: DOCS,
  // `docs/api` is the SDK reference that `pnpm reference` writes, in HTML.
  srcExclude: [...LEFT_OUT, 'api/**'],
  rewrites: route,
  cleanUrls: true,
  appearance: false,
  outDir: 'dist',
  cacheDir: 'node_modules/.vitepress',
  sitemap: { hostname: HOST },
  // Each page's last commit, for the sitemap.
  lastUpdated: true,
  themeConfig: { search: { provider: 'local' } },
  markdown: {
    // The docs are plain Markdown, so `<tenant id>` in one is text, not a tag.
    html: false,
    theme: 'github-light-high-contrast',
    anchor: { slugify: slug },
    headers: { level: [2] },
    config(md) {
      // A wide table scrolls by itself, and not the page.
      md.renderer.rules['table_open'] = () => '<div class="scroll" tabindex="0"><table>';
      md.renderer.rules['table_close'] = () => '</table></div>';
      md.core.ruler.push('links', ({ tokens, env }) => {
        for (const token of tokens.flatMap(({ children }) => children ?? [])) {
          const href = token.attrGet('href');
          if (token.type !== 'link_open' || href === null) continue;
          // The search index gives a page's own path as `path`, and a build as `realPath`.
          const { path, realPath = path } = env as { path: string; realPath?: string };
          const file = normalizePath(relative(DOCS, realPath));
          const to = /^(?![a-z]+:|\/)[^#]+/i.exec(href)?.[0];
          if (to !== undefined && !existsSync(join(dirname(realPath), decodeURIComponent(to)))) {
            throw new Error(`docs/${file} links to ${href}, which is not there`);
          }
          token.attrSet('href', resolveLink(href, file));
        }
      });
    },
  },
  head: [
    ['link', { rel: 'icon', href: '/icon.svg', type: 'image/svg+xml' }],
    ['meta', { name: 'theme-color', content: '#0b2a34' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:image', content: `${HOST}/card.png` }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
  ],
  transformPageData({ description, filePath }) {
    if (description !== '' || copyOf(filePath) === undefined) return;
    return { description: descriptionOf(readFileSync(join(DOCS, filePath), 'utf8')) };
  },
  transformHead: ({ page, title, description, assets, siteConfig }): HeadConfig[] => [
    ['link', { rel: 'canonical', href: HOST + address(page) }],
    ...markdownOf(page, siteConfig),
    ['link', { rel: 'describedby', href: '/llms.txt' }],
    ['meta', { property: 'og:url', content: HOST + address(page) }],
    ['meta', { property: 'og:title', content: title }],
    ['meta', { property: 'og:description', content: description }],
    ...(page === 'index.md' ? [PRODUCT] : []),
    ...assets
      .filter((file) => /radio-canada(-big)?-latin-wght-normal/.test(file))
      .map((href): HeadConfig => {
        return ['link', { rel: 'preload', href, as: 'font', type: 'font/woff2', crossorigin: '' }];
      }),
  ],
  buildEnd: publish,
  vite: {
    publicDir: join(import.meta.dirname, '../public'),
    // In this repository the SDK builds from source, for the browser and for the static pages.
    resolve: { conditions: ['@qordia/source', ...defaultClientConditions] },
    ssr: { resolve: { conditions: ['@qordia/source', ...defaultServerConditions] } },
    plugins: [vueForDocs],
  },
});
