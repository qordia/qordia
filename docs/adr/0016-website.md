# 0016: The website, qordia.app

- Status: accepted
- Date: 2026-12-13
- Milestone: M9 (its docs site, made early)

## Context

Schema addresses such as `https://qordia.app/schemas/platform-manifest.v1.json` were written into
files before anything answered there. People deciding whether to use Qordia or to work on it had a
README. The docs were good, and only GitHub showed them. M9 plans a docs site in Docusaurus or
VitePress.

## Decision

`apps/site` builds one static site: a home page, a page for IT, the docs, the SDK reference and the
schemas. GitHub Pages serves it.

- **The docs stay where they are.** The site's pages are the files of `docs/`, and a link from one to
  another is to the file, so GitHub and editors follow it too. The build gives each file its address,
  and sends a link to a file the site does not have to GitHub. The build fails on a link or an anchor
  that leads nowhere.
- **VitePress, with our own theme.** It renders Markdown to static pages and indexes them for search
  in the browser, so no service sees what people look for. Its own theme looks like every other docs
  site, and none of it is used.
- **Nothing from elsewhere.** The site makes no request to another host: no fonts, analytics or
  embeds.
- **The demo is the real runtime.** The home page's three windows talk through `@qordia/testing`,
  the desktop agent compiled to WebAssembly. What the page says a window heard is what it heard. If
  the runtime does not load, the page says so and shows nothing made up. It loads only when somebody
  reaches for the demo, because it is over a megabyte.
- **A schema's address is its `$id`.** The build publishes each schema there, and fails if an `$id`
  would not be served. FINOS's schemas are FINOS's to publish.
- **The site follows `main`.** There is one version of the docs until there is a release to keep docs
  for.

## Consequences

- VitePress 1 asks for Vite 5, which gets no more fixes, so `pnpm-workspace.yaml` gives it Vite 6. The
  lockfile has that beside the Vite 8 of everything else. VitePress 2 is in alpha and moves to a newer
  one.
- `pnpm build` leaves the site out, since a desk needs none of it. `pnpm site` builds it.
- A new page of `docs/` is on the site at once, and in the sidebar once `apps/site/src/nav.ts` lists
  it.
- A claim on the home page or the page for IT can go stale as milestones land. A milestone that
  changes one changes the page.
