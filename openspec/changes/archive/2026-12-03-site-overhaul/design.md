# Design: Overhaul the Marketing Site

## Context

The site is a Vike + React static site in `site/`, isolated from the desktop app's build, styled with one hand-written stylesheet that copies the Forge theme's tokens, and pinned by an end-to-end suite that asserts copy, layout measurements and the download contract. It follows the visitor's light or dark setting and offers no control over it.

Three landing-page directions were mocked up on a design canvas. "Product stage" was chosen: Forge's own neutrals, ember accent and Geist faces, with large captures of the application doing the persuading and far less prose.

```mermaid
flowchart LR
    Landing["/ landing"] -->|primary control| Asset["release asset"]
    Landing -->|every platform| Download["/download"]
    Header["header Download"] --> Download
    Download --> Asset
    Landing --> Docs["/docs"]
    Docs --> PR["/docs/pull-requests"]
```

## Goals / Non-Goals

**Goals:**

- A visitor sees what the application looks like within the first screen and at every later section.
- The page says less and every claim on it is true of the current release.
- Downloads are one click from anywhere and no longer dominate the landing page.
- The documentation is navigable: grouped, with a section list and a reading order.

**Non-Goals:**

- No new visual identity. The site stays in Forge, in both schemes, with no theme or scheme control of its own.
- No rewrite of the existing documentation pages' content beyond correcting statements that are now false.
- No change to how the site is built, tested or published, and no new runtime dependency.
- No search, no blog, no analytics.

## Decisions

### D1. Captures are taken from the running application, filtered to the SpecForge repository

A script drives a headless browser against the application's web interface and answers the workspace-listing commands with the SpecForge entry alone, so no other registered workspace can appear. Each view is captured twice, once per scheme, at a 1560×980 viewport and a device scale of 2, and stored as WebP.

The alternative, drawing the interface in markup as the current page does for its worktree card, was rejected: it is what made the page look unlike the product, and it goes stale silently.

The capture script is not committed. It depends on a developer's running instance and local registry, so it could not run in CI, and a script that cannot run is documentation that lies. The captures are assets; `site/CAPTURES.md` records how they were made. It sits outside `public/` so it is not published with them.

### D2. One `<picture>` per capture, with the scheme chosen by a media query

`<source media="(prefers-color-scheme: dark)">` selects the dark file and the `<img>` carries the light one. No script takes part, so the right capture is in the first paint and the page stays correct with scripting unavailable. A shared `Shot` component owns the markup so every capture declares its dimensions, its alternative text and its loading behaviour the same way.

### D3. The download block becomes a route

The twelve-asset table moves to `/download`. The landing page keeps the platform-detected primary control and the npm command in the hero, which is what the above-the-fold requirement protects, and links the new route for everything else. The header's Download link targets `/download` from every route, which removes the special case where it was an in-page anchor on the landing page only.

The alternative, keeping the table at the foot of the landing page, was direction C in the mock-ups and was not chosen.

### D4. The theme gallery is a tab list over pictures

Six buttons choose one of six captures. It is ordinary component state: the server renders the default selection, so the gallery shows a capture without script. It touches no token and no attribute on the document, which is what keeps it clear of the rule that the site offers no theme control.

Each theme is shown in the scheme it is best known by rather than in both, and the gallery does not follow the visitor's scheme: its subject is the difference between themes.

### D5. The documentation shell derives everything from one list

`DOCS_NAV` gains a group per entry and a one-line description. The sidebar, the footer, the index page's map and the previous and next links all read it. The section list is collected from the `DocsSection` elements a page passes as direct children: the layout reads each one's `id` and `heading`, so no page authors its own table of contents. A section wrapped in a fragment or another component would be missed, and an e2e test compares the list with the headings on the page to catch that.

### D6. The header keeps its measured layout

The header's lockup, gaps and breakpoints are each pinned by a test that records why. The overhaul changes one thing there: the Download link's target. The test that hung the header mark on the landing page's H1 edge is re-aimed, because the hero is now centred; it asserts the mark against the first full-width block instead, which is the same intent (one content measure) on the new layout.

### D7. The pull-request capture comes from this change's own draft pull request

No pull request is open on the repository, and the review view cannot be captured without one. This branch is pushed and opened as a draft pull request with a short comment thread, captured, and closed again. The change lands on master by fast-forward as usual.

## Risks / Trade-offs

- **Captures go stale as the interface changes** → They are named by what they show, listed in one module, and the note beside them says how to retake them. The old page had the same exposure with one capture and nobody retook it; six sections make staleness more visible, which is the lesser problem.
- **About seventeen images add weight to the repository and the page** → WebP, lazy loading below the hero, declared dimensions. The hero's capture is the only one in the first paint.
- **The copy tests are rewritten in the same change that rewrites the copy** → The spec delta fixes the wording first and the tests assert the spec, not the implementation.
- **A master push publishes at once** → The change is reviewed from screenshots of the built site before it is pushed, and verified by fetching the live site afterwards.
- **`pull-request-viewer` still says no presentation offers a merge control**, which contradicts `pull-request-actions` → Out of scope here; the site follows the more specific, newer requirement. Reported for a follow-up.

## Migration Plan

One commit on a branch, fast-forwarded to master. Rollback is a revert of that commit; the publish workflow redeploys the previous site.

## Open Questions

None.
