# marketing-site Specification

## Purpose

The SpecForge marketing site at `specforge.avantmedia.uk`, built from `site/` and published by `.github/workflows/site.yml`.

It lives in this repository because its documentation pages describe this repository's artefacts — the dashboard, the commit graph, the terminal UI, `specforge-serve`, the settings surface, the quarantine incantations, the npm route and the platform matrix of every release bundle. Co-location is the point: a renamed flag or a new platform can be documented in the same change that introduces it. The site previously lived in the Avant Media studio monorepo, where it drifted for exactly that reason.

The advertised version comes from the release configuration. Download links target that release; npm commands stay unpinned. `site/` is deliberately isolated from the desktop app: its own lockfile and `node_modules`, outside any workspace glob, with every command run from `site/` because the build plugins resolve paths from the working directory.

## Requirements

### Requirement: Site lives in this repository and serves its own domain

The repository SHALL host the SpecForge marketing site at `site/`, a Vike application deployed to `https://specforge.avantmedia.uk`. It SHALL declare `<html lang="en">`, root every absolute URL in its rendered head at that origin, and SHALL NOT reference an Avant Media studio domain in any canonical, Open Graph, or sitemap URL.

`site/` SHALL be standalone: it carries its own `package.json`, lockfile and `tsconfig.json`, and SHALL NOT be a member of any workspace glob. The desktop app's root `bun install`, root type-check and root build SHALL be unaffected by its presence.

#### Scenario: Site builds to its own static root

- **WHEN** `bun run --cwd site build` is run
- **THEN** `site/dist/client/` contains the site's static HTML, CSS, JS and assets
- **AND** it contains no page belonging to another site

#### Scenario: The desktop app's tooling is unaffected

- **WHEN** `bun install --frozen-lockfile`, `bun run build` and `bun test` are run at the repository root
- **THEN** each succeeds with no lockfile change
- **AND** `bun test` discovers exactly the files it discovered before the site existed

#### Scenario: Canonical URLs use the SpecForge domain

- **WHEN** any page is rendered
- **THEN** its canonical and `og:url` SHALL be rooted at `https://specforge.avantmedia.uk`

### Requirement: Product routes

The site SHALL provide twelve routes: `/`, `/download`, `/changelog`, `/docs`, `/docs/workspaces`, `/docs/dashboard`, `/docs/commit-graph`, `/docs/pull-requests`, `/docs/terminal-ui`, `/docs/web-ui`, `/docs/settings`, and `/docs/troubleshooting`. Each SHALL prerender to a static HTML document and appear in the site's `sitemap.xml`.

`/changelog` is a top-level route rather than a documentation page: its audience includes visitors who are not reading the documentation, and its content is authored by the release command rather than by the site. Its behaviour is defined by the `changelog-page` capability.

`/download` is a top-level route for the same reason: a visitor arriving to install is not reading documentation, and the header's download link has to resolve to the same place from every route.

A prerendered 404 document SHALL also be emitted. It is not a route: it carries `noindex`, is excluded from the sitemap, and is reached only by requesting a path that does not exist.

The site publishes no feed — it has no dated articles — so `/feed.xml` SHALL NOT exist.

#### Scenario: Every route is reachable

- **WHEN** a visitor navigates to any of the twelve routes
- **THEN** the page is served with status 200 and renders its own H1

#### Scenario: Every route is in the sitemap

- **WHEN** the site is built
- **THEN** `site/dist/client/sitemap.xml` contains a `<loc>` for each of the twelve routes and nothing else
- **AND** it contains no `<loc>` for the 404 document

#### Scenario: Adding a page without a date fails the build

- **WHEN** a page is added whose `+documentProps.ts` carries no `modified` or `date`
- **THEN** the build SHALL fail rather than emit a sitemap entry with an unauthored `<lastmod>`

### Requirement: Landing page states the product's positioning

The landing page SHALL position SpecForge as a tool built for agentic development that addresses two problems: seeing what is being built, and reviewing the work. It SHALL open with an H1 stating both. It SHALL currently read "See what your agents are building. Review it before it merges." The page title SHALL carry the same framing, and the meta description SHALL name the proposal and the pull request. The hero kicker SHALL say that SpecForge is built for agentic development, the hero SHALL state that SpecForge is free and MIT licensed, and the hero summary SHALL name OpenSpec as the format SpecForge supports today, without claiming that every surface is read-only. The word "viewer" SHALL NOT be used to describe the product in site copy, notwithstanding its use in the product README.

Below the hero, the landing page SHALL present four feature sections in two groups, in this order: Read and Track under "See what is being built", then Trace and Review under "Review the work". The page SHALL end those sections on the pull request. Read SHALL cover the proposal, design, specs and tasks as rendered documents. Track SHALL name the Dashboard. Trace SHALL name commits and diffs. Review SHALL name pull requests and files and hunks marked as viewed. The docs index intro SHALL introduce SpecForge by the same scope. Where site copy names the menu bar, system tray or status area, it SHALL name it as a place the active-change count appears, never as what SpecForge is.

#### Scenario: Landing page carries its headline

- **WHEN** the landing page renders
- **THEN** its H1 SHALL read "See what your agents are building. Review it before it merges."
- **AND** its `<title>` SHALL read "SpecForge — See what your agents are building, review it before it merges"
- **AND** the meta description SHALL name both the proposal and the pull request
- **AND** the hero kicker SHALL read "Built for agentic development"
- **AND** the hero SHALL say that SpecForge is free and MIT licensed
- **AND** the hero summary SHALL say that SpecForge supports OpenSpec today

#### Scenario: One change, end to end reaches the pull request

- **WHEN** the landing page's feature sections render
- **THEN** there SHALL be exactly four, in the order Read, Track, Trace, Review
- **AND** the first two SHALL be labelled "See what is being built" and the last two "Review the work"
- **AND** the Track section SHALL name the Dashboard
- **AND** the Trace section SHALL name commits and diffs
- **AND** the Review section SHALL name pull requests and files and hunks marked as viewed

#### Scenario: Docs index intro carries the same framing

- **WHEN** the docs index at `/docs` renders
- **THEN** its intro SHALL say that SpecForge follows changes from proposal to pull request
- **AND** it SHALL name the desktop app, the terminal and the browser as the ways to run it
- **AND** it SHALL NOT say that SpecForge lives in the menu bar

#### Scenario: The product is never introduced as a viewer or a menu-bar app

- **WHEN** the landing page and the docs index intro are read
- **THEN** no copy SHALL call SpecForge a "viewer"
- **AND** no copy SHALL describe SpecForge as a menu-bar app; the menu bar, system tray or status area appears only as a place the count is shown

### Requirement: Read-only is framed as a design choice

The landing page SHALL dedicate a section to the design boundary between local reads and deliberate provider actions. SpecForge never edits specs, toggles tasks or changes local work or git state. It never merges, closes or posts by itself. The site SHALL describe this as deliberate, without temporary qualifications or a blanket read-only claim.

#### Scenario: The read-only section reads as intent, not limitation

- **WHEN** the landing page renders
- **THEN** a dedicated section SHALL describe local reads and explicit provider actions as design choices
- **AND** it SHALL contain no hedging language implying those boundaries are temporary

#### Scenario: The read-only section covers pull requests

- **WHEN** the landing page's safety section renders
- **THEN** it SHALL state that GitHub and BitBucket access remains off until configured
- **AND** it SHALL say the desktop app and loopback web UI send each comment and reply immediately on submission and send review decisions separately
- **AND** it SHALL state that the terminal never sends anything to a pull-request provider
- **AND** it SHALL state that a server published on a network address offers no review actions

#### Scenario: The safety section covers local work and merges

- **WHEN** the landing page's safety section renders
- **THEN** it SHALL state that SpecForge never changes local work or git state
- **AND** it SHALL state that a pull request is merged or closed only when the visitor asks, after one more confirmation
- **AND** it SHALL NOT state that SpecForge never merges a pull request

#### Scenario: The site no longer makes a blanket read-only claim

- **WHEN** the hero, safety section and pull-request documentation are read together
- **THEN** none describes all of SpecForge as read-only
- **AND** any use of "read-only" is scoped to a specific browser, terminal, token or data-reading behaviour

### Requirement: The npm channel is offered as the no-download route

The downloads block and `/docs/web-ui` SHALL offer `@avantmedia/specforge` as a route requiring no download and no quarantine step. The package SHALL always be rendered **scoped** — the unscoped `specforge` on the public registry belongs to an unrelated project — and no rendered install command SHALL pin a version.

#### Scenario: The npm route is always scoped

- **WHEN** any page renders an npm install or execute command
- **THEN** it SHALL name `@avantmedia/specforge`
- **AND** it SHALL NOT render an unscoped `specforge` install or execute command

### Requirement: Both usage-quota gauges are documented accurately

`/docs/settings` SHALL describe the Claude and ChatGPT gauges as independently off by default, each reading its local CLI login read-only. The absence of quota requests SHALL be distinguished from provider traffic.

#### Scenario: Quota documentation matches the product

- **WHEN** `/docs/settings` renders
- **THEN** it SHALL describe both gauges as independently opt-in
- **AND** it SHALL state that with both off no quota requests are made and enabled pull-request integrations can still contact providers

### Requirement: Troubleshooting covers every unsigned-build path

`/docs/troubleshooting` SHALL cover each way an unsigned build is blocked: macOS Gatekeeper (System Settings ▸ Privacy & Security, or right-click ▸ Open before macOS 15), Windows SmartScreen (More info → Run anyway), WebView2 for the portable `.exe`, the Linux `.deb` and `.AppImage`, and `xattr -dr com.apple.quarantine` for the standalone terminal-UI and `specforge-serve` binaries. Once the advertised release is signed, the macOS paths SHALL be presented as applying to earlier releases.

#### Scenario: Each blocked path has a documented remedy

- **WHEN** `/docs/troubleshooting` renders
- **THEN** it SHALL document a remedy for each unsigned-build path above

### Requirement: No cookies and no analytics

The site SHALL set no cookies, load no tracking script, and make no third-party request. It therefore SHALL NOT carry a cookie banner or a privacy page. Fonts SHALL be self-hosted rather than fetched from a font CDN.

#### Scenario: A visit sets nothing and calls nobody

- **WHEN** a visitor loads any page
- **THEN** no cookie SHALL be set
- **AND** every request SHALL be same-origin or a `data:` URI

### Requirement: Site carries its own visual identity

The site SHALL carry the visual identity of the SpecForge application's default theme, **Forge** (see the *The Theme Is a Selectable Preference* requirement in the `theme-system` capability): Forge's neutrals and accent in both schemes, and the Geist and Geist Mono typefaces. The identity SHALL be the site's own copy of those values, not a shared design system and not a file shared with the application. It SHALL import no external component library or theme, and SHALL use its own favicons and its own Open Graph image rather than a studio asset.

The site's identity is fixed. It SHALL follow the visitor's operating-system light or dark setting, and SHALL NOT offer a theme control or a scheme control. The application's other themes SHALL NOT appear as the site's own styling; the site MAY show them in screenshots or describe them in documentation.

The site SHALL meet the legibility floors the application's themes meet (see the *Every Theme Meets the Same Legibility Floors* requirement in the `theme-system` capability) in both schemes.

Studio attribution SHALL be understated: a closing "built by Avant Media" of no more than two sentences, linking the studio site, with no services pitch and no additional call to action.

#### Scenario: The stylesheet is self-contained

- **WHEN** the site is built
- **THEN** its stylesheet SHALL resolve entirely from within `site/`
- **AND** the rendered head SHALL reference the site's own icon and Open Graph assets

#### Scenario: Attribution stays understated

- **WHEN** any page renders
- **THEN** studio attribution SHALL be at most two sentences
- **AND** it SHALL NOT present a services offer

#### Scenario: The site renders in Forge

- **WHEN** any page renders
- **THEN** its accent, neutrals and typefaces SHALL be those of the Forge theme
- **AND** its fonts SHALL be served from the site's own origin

#### Scenario: The site follows the visitor's scheme and offers no control

- **WHEN** a visitor whose operating system reports dark opens any page
- **THEN** the page SHALL render in Forge's dark scheme
- **AND** the page SHALL offer no control that changes the theme or the scheme

### Requirement: Shared rendering code is vendored, not depended on

The document-meta and build-time discovery code the site shares in origin with the Avant Media studio sites SHALL live in `site/site-kit/` as first-party source, imported by relative path. No module under `site/site-kit/` SHALL import a package belonging to a studio design system, and no barrel re-exporting studio chrome SHALL be introduced.

`site/site-kit/README.md` SHALL record the commit the fork was taken at and every deviation from it.

#### Scenario: The vendored tree reaches nothing external

- **WHEN** the site is built or type-checked
- **THEN** every import under `site/site-kit/` SHALL resolve within `site/` or to a declared dependency
- **AND** no import SHALL name a studio design-system package

### Requirement: Publishing is path-filtered, gated and explicitly armed

A dedicated GitHub Actions workflow SHALL build, type-check, spell-check and test the site, and SHALL publish it to the S3 bucket serving `specforge.avantmedia.uk` followed by a CloudFront invalidation. It SHALL run for changes touching `site/`, the release notes the site renders, or the workflow itself, and SHALL authenticate by OIDC role assumption rather than long-lived credentials.

The notes directory is a trigger path because the site now renders content from outside `site/`: without it, correcting a published note would leave the deployed changelog stale until an unrelated site change happened to redeploy.

The workflow SHALL NOT modify `ci.yml`, whose trigger and jobs are fixed by the *Pipeline Trigger* and *Parallel Job Execution* requirements in the `continuous-integration` capability.

Publishing SHALL be doubly gated: the deploy job SHALL be skipped unless a deploy role ARN is configured, and SHALL perform a dry run unless publishing is explicitly set to live. Before any `--delete` sync, the workflow SHALL assert that the built artefact contains a set of required documents and meets a minimum file count.

#### Scenario: The pipeline lands inert

- **WHEN** the workflow runs on the default branch with no deploy role configured
- **THEN** the build and test job SHALL run
- **AND** the deploy job SHALL be skipped without failing the workflow

#### Scenario: A corrected release note redeploys the site

- **WHEN** a commit changes only a file under the release-notes directory
- **THEN** the site workflow SHALL run
- **AND** the republished changelog SHALL carry the corrected note

#### Scenario: A thin artefact is never published

- **WHEN** the built artefact is missing a required document or falls below the minimum file count
- **THEN** the workflow SHALL fail before the sync
- **AND** no object SHALL be written to or deleted from the bucket

#### Scenario: A deployed site is verified

- **WHEN** a live publish completes
- **THEN** every URL in the deployed sitemap SHALL be requested and SHALL return 200
- **AND** paths belonging to the studio site SHALL return 404

### Requirement: Page copy uses British English

Rendered page copy SHALL use British `-ise`/`-isation`/`-yse` forms. A build check SHALL fail on American spellings in the site's `pages/` and `src/` trees. The schema.org `Organization` type and identifiers derived from it are excluded, being API identifiers rather than prose.

#### Scenario: An American spelling fails the build

- **WHEN** page or component copy contains a banned American form
- **THEN** the British-English check SHALL fail and name the file and line

### Requirement: Downloads name the current release and link its assets

The download block SHALL live on the `/download` route. It SHALL name the release it is offering and SHALL link each advertised artefact directly to that release's asset URL.

It SHALL advertise the macOS universal `.dmg` (macOS 11.0+), the Windows NSIS installer and portable `.exe` (x64), the Linux `.deb` and `.AppImage` (x64), the standalone terminal-UI archives, and the standalone `specforge-serve` archives including `linux-arm64`. Unsigned-build caveats SHALL appear inline and link to `/docs/troubleshooting`.

Every control styled as a download SHALL resolve to an asset. A control that merely navigates — to the releases page, the documentation, the download route or the package registry — SHALL be visually distinct from one that downloads.

The version SHALL be rendered from a single constant in the site's configuration, never fetched at page load. See the *No cookies and no analytics* requirement.

#### Scenario: Every advertised artefact links its asset

- **WHEN** the download block renders
- **THEN** each advertised artefact SHALL carry a link to that artefact's release asset URL
- **AND** the `specforge-serve` platform list SHALL include `linux-arm64`

#### Scenario: The offered release is named

- **WHEN** the download block renders
- **THEN** it SHALL state the version it is offering

#### Scenario: Navigation is not dressed as a download

- **WHEN** the download block renders
- **THEN** no control that only navigates SHALL carry the styling of a download control

### Requirement: The download block sits above the fold

The landing page SHALL present a working download and the no-download npm route without scrolling, on a viewport of 1440x900. The `/download` route SHALL present the same two before its list of every asset.

The hero's primary action SHALL download a file rather than scroll the page or navigate within the site, and the landing page SHALL NOT render a strip of platform labels styled as controls but carrying no behaviour.

The site header's download link SHALL target `/download` from every route. It is styled as navigation, not as a download.

#### Scenario: A first-time visitor can download without scrolling

- **WHEN** the landing page is rendered at 1440x900
- **THEN** a download control and the npm command SHALL both be visible without scrolling

#### Scenario: The hero's primary action acts rather than scrolls

- **WHEN** the landing page renders
- **THEN** the hero's primary action SHALL target a release asset or the releases page
- **AND** it SHALL NOT target an anchor on the same page

#### Scenario: Nothing that looks like a control is inert

- **WHEN** the landing page renders
- **THEN** every element styled as a control SHALL carry a link

### Requirement: The primary download follows the visitor's platform

The server-rendered HTML SHALL carry a platform-neutral download control targeting the repository's releases page. After hydration the control SHALL be relabelled and retargeted to the detected platform's asset. The control SHALL behave the same on the landing page and on `/download`.

Detection SHALL read only information the browser already holds and SHALL issue no request. Every other platform's asset SHALL remain reachable without JavaScript: listed on `/download`, and one link away from the landing page.

#### Scenario: Detection leads with the visitor's platform

- **WHEN** the page hydrates and the visitor's platform is recognised
- **THEN** the primary control SHALL name that platform and link its asset

#### Scenario: The control works without JavaScript

- **WHEN** the page is rendered with scripting unavailable
- **THEN** the primary control SHALL still resolve to a working download route
- **AND** every platform's asset SHALL remain reachable from `/download`, which the landing page links

#### Scenario: Detection calls nobody

- **WHEN** a visitor loads the landing page
- **THEN** platform detection SHALL issue no network request

### Requirement: The header marks its off-site link rather than labelling it

The site header's primary navigation contains exactly one link that leaves the
site: the one targeting the SpecForge repository. It SHALL be presented as
GitHub's own mark rather than as a text label, so that it reads as a departure
rather than as a peer of the site's own destinations.

The mark SHALL be rendered as inline vector artwork that inherits the navigation's
existing colour token through `currentColor`, so its resting and hover colours
match the header's other navigation links in both the light and dark themes
without a second asset and without introducing a colour of its own.

Replacing the label SHALL NOT change the navigation's link set, their targets,
their order, or their tab order.

#### Scenario: The repository link renders as a mark

- **WHEN** the header renders on any route
- **THEN** the primary navigation's repository link SHALL contain inline vector
  artwork and SHALL NOT contain a visible text label

#### Scenario: The mark follows the navigation's own colour

- **WHEN** the header renders
- **THEN** the repository link's resting colour SHALL match that of the
  documentation link in the same navigation
- **AND** the mark SHALL take its fill from the link's own colour rather than from
  a colour declared on the artwork

#### Scenario: The navigation is otherwise unchanged

- **WHEN** the header renders
- **THEN** the primary navigation SHALL still offer the documentation link, the
  repository link and the download link, in that order, at the same targets

### Requirement: A control reduced to a glyph keeps its name and its target

Any interactive control in the site chrome whose visible label is a glyph rather
than text SHALL expose a text alternative naming its destination, and the
decorative artwork inside it SHALL NOT contribute to that name. Removing the
visible word SHALL therefore leave the control's announced name unchanged.

Its activation target SHALL measure at least 24×24 CSS pixels, and enlarging that
target SHALL NOT widen the row it sits in. For a glyph of size $$s$$ with symmetric
padding $$p$$ and horizontal margin $$m$$, the activation target and the layout
contribution are

$$w_{\text{hit}} = s + 2p, \qquad w_{\text{layout}} = s + 2p + 2m$$

so the enlargement SHALL be offset — $$m = -p$$, giving $$w_{\text{layout}} = s$$ — and
the header's existing spacing SHALL remain valid.

The site's tests SHALL assert the control's accessible name, not only its target,
so that a nameless control fails rather than passing silently.

#### Scenario: The mark's link is announced by name

- **WHEN** the header renders
- **THEN** the repository link's accessible name SHALL be "GitHub"
- **AND** it SHALL be the same name the link carried when it was a text label

#### Scenario: The artwork is hidden from assistive technology

- **WHEN** the header renders
- **THEN** the vector artwork inside the repository link SHALL be hidden from
  assistive technology, so the link is announced once rather than twice

#### Scenario: The activation target meets the minimum

- **WHEN** the header renders
- **THEN** the repository link's activation target SHALL measure at least 24 CSS
  pixels in each dimension

#### Scenario: The enlarged target does not widen the row

- **WHEN** the header renders
- **THEN** the repository link's bounding box combined with its horizontal margins
  SHALL not exceed the width of the glyph itself
- **AND** no page SHALL scroll horizontally at the narrow viewport widths the site
  already guards

#### Scenario: A missing name fails the suite

- **WHEN** the repository link's text alternative is removed
- **THEN** the site's end-to-end suite SHALL fail rather than pass on the link's
  target alone

### Requirement: The landing page shows the application itself

Each of the landing page's hero and four feature sections SHALL be led by a capture of the running application, not by an illustration or a mock-up of it. Every capture SHALL exist in a light and a dark version, and the page SHALL serve the version matching the visitor's scheme without script.

Captures SHALL show only the SpecForge repository's own, public content: no other workspace, repository, pull request or account name SHALL appear in one.

Each capture SHALL carry a text alternative describing what it shows, and SHALL declare its intrinsic width and height so the page does not reflow as it loads. The hero's capture SHALL load eagerly; every later one SHALL load lazily.

#### Scenario: Every feature is shown, not described

- **WHEN** the landing page renders
- **THEN** the hero and each of the four feature sections SHALL contain a capture of the application
- **AND** each capture SHALL have a non-empty text alternative and declared dimensions

#### Scenario: A capture follows the visitor's scheme

- **WHEN** a visitor whose operating system reports dark opens the landing page
- **THEN** each capture SHALL be the dark version
- **AND** a visitor whose operating system reports light SHALL be served the light version of the same capture

#### Scenario: Only the first capture competes with the first paint

- **WHEN** the landing page renders
- **THEN** the hero's capture SHALL be requested eagerly
- **AND** every other capture SHALL be marked for lazy loading

### Requirement: The theme gallery shows the application's themes without restyling the site

The landing page SHALL show the application's selectable themes (see the *The Theme Is a Selectable Preference* requirement in the `theme-system` capability) as a gallery of captures, one per theme, with a control that chooses which capture is shown. The gallery SHALL name every theme the application offers.

The control changes a picture and nothing else. It SHALL NOT change the site's own colours, typefaces or scheme, which stay as the *Site carries its own visual identity* requirement fixes them. With scripting unavailable the gallery SHALL still show one capture.

#### Scenario: Choosing a theme swaps the capture

- **WHEN** a visitor activates a theme's control in the gallery
- **THEN** the gallery SHALL show that theme's capture
- **AND** the control SHALL be marked as the selected one

#### Scenario: The site itself stays in Forge

- **WHEN** a visitor activates any theme's control
- **THEN** the page's own background, text and accent colours SHALL be unchanged

#### Scenario: The gallery names every theme

- **WHEN** the gallery renders
- **THEN** it SHALL offer one control for each of Forge, Blueprint, Folio, Mycelium, Avant and Caribbean

### Requirement: The documentation shell orients the reader

Every documentation page SHALL render inside one shell that carries three aids. A navigation list SHALL group the pages under headings and mark the current page. A section list SHALL link each second-level heading of the current page. A pair of links at the foot of the page SHALL lead to the previous and next page in reading order.

All three SHALL be generated from the same ordered list of pages the footer uses, so a page added to that list appears in each without further work. The section list SHALL be generated from the page's own sections rather than authored beside them.

The docs index at `/docs` SHALL link every other documentation page with a one-line description of what it covers.

#### Scenario: The current page is marked in a grouped list

- **WHEN** a documentation page renders
- **THEN** the navigation list SHALL show every documentation page under a group heading
- **AND** exactly one entry SHALL be marked as the current page

#### Scenario: A page lists its own sections

- **WHEN** a documentation page with second-level headings renders
- **THEN** the section list SHALL contain one link per heading, in document order, each targeting that heading's id

#### Scenario: Reading order is walkable

- **WHEN** a documentation page that is neither first nor last renders
- **THEN** it SHALL link the previous and the next page in reading order by name
- **AND** the first page SHALL offer only a next link, and the last only a previous link

#### Scenario: The index maps the documentation

- **WHEN** the docs index renders
- **THEN** it SHALL link every other documentation page, each with a description

### Requirement: Pull-request review is documented

`/docs/pull-requests` SHALL explain GitHub and BitBucket discovery, review progress and actions in agreement with the `pull-request-viewer`, `pr-review-workspace`, `pull-request-actions`, `github-pull-requests` and `bitbucket-pull-requests` capabilities. The landing page and guides SHALL agree on when actions are sent.

#### Scenario: The page covers the review from access to action

- **WHEN** `/docs/pull-requests` renders
- **THEN** it SHALL state that provider access needs an enabled integration and a credential
- **AND** it SHALL describe the sidebar, Overview, Change, Discussion, Files, marking files and hunks as viewed, and resuming after a push
- **AND** it SHALL describe immediate comments and replies, separate approval or request for changes, thread resolution and pull-request actions
- **AND** it SHALL state which surfaces can act on a pull request and that the terminal cannot

#### Scenario: The browser guide explains the consequences of submitting

- **WHEN** a reader opens `/docs/web-ui`
- **THEN** the guide SHALL explain immediate submission, separate review outcomes and the restriction to a loopback bind
- **AND** neither guide SHALL describe collecting review comments in a draft

### Requirement: Readers can find work awaiting review

The landing page and Dashboard guide SHALL introduce Waiting on you. The guide SHALL distinguish outstanding requests from unseen updates.

#### Scenario: Following a request from the Dashboard

- **WHEN** a visitor reads the Dashboard guide
- **THEN** it explains review requests, requested changes and failing checks, and how Recently updated leads back to a pull request

### Requirement: Documentation distinguishes features awaiting release

The guides SHALL identify features that require a source build while the advertised download lacks them.

#### Scenario: A reader checks availability

- **WHEN** the advertised version predates expanded repository previews or the pull-request Tasks tab
- **THEN** the corresponding guide identifies that feature as available in a source build and explains what the download offers

### Requirement: Signing Copy Follows The Advertised Release

Every statement the site makes about macOS signing SHALL be derived from the advertised version and the constant that names the first signed release. The site SHALL NOT describe macOS downloads as signed while it advertises an unsigned release. Windows downloads SHALL be described as unsigned in either case.

#### Scenario: The advertised release is unsigned

- **WHEN** the advertised version is lower than the first signed release, or none is named
- **THEN** the site says macOS downloads are unsigned and documents the workarounds

#### Scenario: The advertised release is signed

- **WHEN** the advertised version is not lower than the first signed release
- **THEN** the site says macOS downloads are signed and notarized
- **AND** `/docs/troubleshooting` still documents the workarounds for earlier releases

### Requirement: Self-Hosted Fonts Carry Their Licence

The site SHALL publish the copyright notice and full licence text of every typeface it serves, from its own origin, and SHALL link to it from the footer of every page.

#### Scenario: A visitor finds the font licence

- **WHEN** a visitor follows the font licence link in the footer
- **THEN** the site serves a text that names Geist and Geist Mono, with their copyright notices and the full SIL Open Font License
