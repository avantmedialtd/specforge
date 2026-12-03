## 1. Foundations

- [x] 1.1 Add `group` and `description` to `DOCS_NAV` in `site/src/site-config.ts`, register `/docs/pull-requests`, and export the reading order (`marketing-site`: *The documentation shell orients the reader*)
- [x] 1.2 Add a `Shot` component that renders one capture as a `<picture>` with a dark source, declared dimensions, alternative text and a loading mode (`marketing-site`: *The landing page shows the application itself*)
- [x] 1.3 Rework `site/src/styles.css`: landing type scale, section rhythm, capture frames, feature rows, gallery, surfaces, boundaries, download page, documentation shell; remove rules the old landing page alone used

## 2. Captures

- [x] 2.1 Capture hero, reader, commit and diff, dashboard in both schemes, filtered to the SpecForge workspace
- [x] 2.2 Capture one view per theme for the gallery
- [x] 2.3 Open this branch as a draft pull request with a comment thread, capture the review view in both schemes, close it
- [x] 2.4 Convert to WebP into `site/public/shots/`, delete `screenshot.png` and `screenshot.webp`, and note in `site/CAPTURES.md` how they were taken

## 3. Landing page

- [x] 3.1 Hero: kicker, headline, summary, primary download, npm command, capture (`marketing-site`: *Landing page states the product's positioning*, *The download block sits above the fold*)
- [x] 3.2 Feature sections Read and Track under "See what is being built", Trace and Review under "Review the work"
- [x] 3.3 Theme gallery (`marketing-site`: *The theme gallery shows the application's themes without restyling the site*)
- [x] 3.4 Surfaces, boundaries with the corrected pull-request copy, and the closing call to action (`marketing-site`: *Read-only is framed as a design choice*)
- [x] 3.5 Update the page's title, description and structured data

## 4. Download page

- [x] 4.1 Add `site/pages/download/` with the primary control, the npm route, the three asset groups and the caveats (`marketing-site`: *Downloads name the current release and link its assets*)
- [x] 4.2 Point the header's Download link and every former `#downloads` link at `/download`

## 5. Documentation

- [x] 5.1 Rebuild `DocsLayout`: grouped sidebar, generated section list, previous and next links
- [x] 5.2 Turn `/docs` into a map of the documentation while keeping its getting-started steps
- [x] 5.3 Review and finish `/docs/pull-requests` (`marketing-site`: *Pull-request review is documented*)
- [x] 5.4 Correct the "never merges" sentence in `/docs/web-ui` and disambiguate the commit-graph note
- [x] 5.5 Bring the changelog and 404 pages onto the new type scale

## 6. Verification

- [x] 6.1 Rewrite the landing, downloads, routes, layout and SEO e2e suites against the spec delta; add gallery and documentation-shell tests
- [x] 6.2 Add the new routes to the publish workflow's required documents
- [x] 6.3 `bun run site:test`, typecheck and the spelling check pass; the root `bun test` discovers no site spec
- [x] 6.4 Review the built site at desktop and phone widths in both schemes
