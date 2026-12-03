## MODIFIED Requirements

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

The site's dedicated safety section SHALL state the precise design boundary rather than a blanket read-only claim. SpecForge never edits specs, never toggles task checkboxes, and never changes local work or git state. It acts on a pull request only on an explicit request: the desktop app and the browser skin can post a pull-request review, each only after the reviewer explicitly confirms one frozen draft, and can resolve or reopen a thread, merge, close or reopen a pull request when asked, a merge and a close asking once more before anything is sent (see the *Immediate Pull-Request Actions* requirement in the `pull-request-actions` capability). The terminal sends nothing to a provider. The section SHALL state that GitHub and BitBucket access remains off until configured and SHALL state that a server published on a non-loopback address offers no review actions.

The section SHALL NOT claim that SpecForge never merges a pull request; that was true before immediate actions existed and is not true now. What it SHALL say instead is that SpecForge never merges, closes or posts by itself.

The section SHALL frame these boundaries as deliberate design choices and SHALL NOT hedge them with "yet", "for now" or "v1 only". It SHALL not call the whole product read-only, because a confirmed review and an immediate action are provider writes.

#### Scenario: The read-only section reads as intent, not limitation

- **WHEN** the landing page renders
- **THEN** a dedicated section SHALL describe the local-work, explicit-review and explicit-action boundaries as design choices
- **AND** it SHALL contain no hedging language implying those boundaries are temporary

#### Scenario: The read-only section covers pull requests

- **WHEN** the landing page's safety section renders
- **THEN** it SHALL state that GitHub and BitBucket access remains off until configured
- **AND** it SHALL state that the desktop app and the browser skin post a review, and only after explicit confirmation of the exact draft
- **AND** it SHALL state that the terminal never sends anything to a provider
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

## ADDED Requirements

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

`/docs/pull-requests` SHALL document how SpecForge reads, reviews and acts on GitHub and BitBucket pull requests: how access is turned on, where pull requests appear, the pull-request view and its diff, how viewed files and hunks are tracked, how a review is composed and confirmed, the immediate actions, and which of the desktop app, the browser skin and the terminal offers which of these. Every statement on the page SHALL agree with the `pull-request-viewer`, `pr-review-workspace`, `pull-request-actions`, `github-pull-requests` and `bitbucket-pull-requests` capabilities.

#### Scenario: The page covers the review from access to action

- **WHEN** `/docs/pull-requests` renders
- **THEN** it SHALL state that provider access is off until a credential is configured
- **AND** it SHALL describe marking files and hunks as viewed
- **AND** it SHALL state that a review is posted only after the reviewer confirms the draft
- **AND** it SHALL state which surfaces can act on a pull request and that the terminal cannot
