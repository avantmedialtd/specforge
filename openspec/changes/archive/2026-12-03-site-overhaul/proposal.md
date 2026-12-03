# Overhaul the Marketing Site

## Why

The site at `specforge.avantmedia.uk` undersells the product. Its landing page is five text-heavy sections around one small screenshot, taken before pull-request review, themes and the current dashboard existed. A third of the page is a download table. The documentation has no page for pull-request review, the largest feature of the last two months. One claim is now false: the page says SpecForge "never merges a pull request", and since the *Immediate Pull-Request Actions* requirement in the `pull-request-actions` capability the desktop app and the browser skin merge, close and reopen pull requests on request.

The direction was chosen from three mock-ups: "Product stage", Forge pushed further, screenshot-led.

## What Changes

- **Landing page rebuilt around the product.** A centred hero with a new headline, "See what your agents are building. Review it before it merges.", the platform download and the npm command, then a full-width capture of the application. The page positions SpecForge as built for agentic development and answers its two problems: four feature sections, two on seeing what is being built (Read, Track) and two on reviewing the work (Trace, Review), each led by a real screenshot. A theme gallery shows the application's six themes. Three short sections cover where it runs, its boundaries, and getting started.
- **Screenshots follow the visitor's scheme.** Every capture ships in a light and a dark version and the page serves the one that matches.
- **Downloads move to their own page.** A new `/download` route holds the release's twelve assets, the npm route and the unsigned-build caveats. The landing page keeps the platform-detected primary download and the npm command above the fold, and the header's Download link goes to `/download` from every route.
- **The boundary copy is corrected.** The safety section says what is true today: SpecForge never changes local work or git state, and it acts on a pull request (a review, a thread, a merge, a close or a reopen) only on an explicit request, never from the terminal.
- **Documentation gets a new shell and a missing page.** The sidebar is grouped, each page lists its own sections and links the previous and next page, and the index becomes a map of the documentation. A new `/docs/pull-requests` page documents reading, reviewing and acting on pull requests.
- **The changelog and the 404 page take the new type scale and spacing.**
- **BREAKING for deep links only:** `/#downloads`, `/#worktrees` and `/#read-only` no longer exist. Nothing inside the site or the repository links them after this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `marketing-site`: the route list grows to twelve; the landing page's headline, structure and safety copy change; the download block moves to `/download`; screenshots follow the visitor's scheme; the documentation shell gains grouped navigation, a section list and page-to-page links.

## Impact

- `site/pages/index/`, new `site/pages/download/`, new `site/pages/docs/pull-requests/`, `site/pages/docs/+Page.tsx`.
- `site/src/Layout.tsx`, `site/src/components/DocsLayout.tsx`, new landing components, `site/src/site-config.ts` (navigation groups), `site/src/styles.css`.
- `site/public/`: new screenshots in two schemes, removal of the old `screenshot.png` and `screenshot.webp`. Anything in the repository that embeds the old file by path moves to a new capture.
- `site/e2e/tests/`: the landing, downloads, routes, layout and SEO suites follow the new structure.
- `.github/workflows/site.yml` and `site/scripts/post-deploy-check.sh`, wherever they list required documents.
- A master push that includes this change publishes the public site within about a minute.
- No change to any crate, to the desktop frontend, or to the release pipeline.
