## MODIFIED Requirements

### Requirement: Product routes

The site SHALL provide eleven routes: `/`, `/download`, `/changelog`, `/docs`, `/docs/workspaces`, `/docs/dashboard`, `/docs/commit-graph`, `/docs/pull-requests`, `/docs/web-ui`, `/docs/settings`, and `/docs/troubleshooting`. Each SHALL prerender to a static HTML document and appear in the site's `sitemap.xml`.

`/changelog` is a top-level route rather than a documentation page: its audience includes visitors who are not reading the documentation, and its content is authored by the release command rather than by the site. Its behaviour is defined by the `changelog-page` capability.

`/download` is a top-level route for the same reason: a visitor arriving to install is not reading documentation, and the header's download link has to resolve to the same place from every route.

A prerendered 404 document SHALL also be emitted. It is not a route: it carries `noindex`, is excluded from the sitemap, and is reached only by requesting a path that does not exist.

The site publishes no feed — it has no dated articles — so `/feed.xml` SHALL NOT exist.

#### Scenario: Every route is reachable

- **WHEN** a visitor navigates to any of the eleven routes
- **THEN** the page is served with status 200 and renders its own H1

#### Scenario: Every route is in the sitemap

- **WHEN** the site is built
- **THEN** `site/dist/client/sitemap.xml` contains a `<loc>` for each of the eleven routes and nothing else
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
- **AND** it SHALL name the desktop app and the browser as the ways to run it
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
- **AND** it SHALL state that a server published on a network address offers no review actions

#### Scenario: The safety section covers local work and merges

- **WHEN** the landing page's safety section renders
- **THEN** it SHALL state that SpecForge never changes local work or git state
- **AND** it SHALL state that a pull request is merged or closed only when the visitor asks, after one more confirmation
- **AND** it SHALL NOT state that SpecForge never merges a pull request

#### Scenario: The site no longer makes a blanket read-only claim

- **WHEN** the hero, safety section and pull-request documentation are read together
- **THEN** none describes all of SpecForge as read-only
- **AND** any use of "read-only" is scoped to a specific browser, token or data-reading behaviour

### Requirement: Troubleshooting covers every unsigned-build path

`/docs/troubleshooting` SHALL cover each way an unsigned build is blocked: macOS Gatekeeper (System Settings ▸ Privacy & Security, or right-click ▸ Open before macOS 15), Windows SmartScreen (More info → Run anyway), WebView2 for the portable `.exe`, the Linux `.deb` and `.AppImage`, and `xattr -dr com.apple.quarantine` for the standalone `specforge-serve` binary. Once the advertised release is signed, the macOS paths SHALL be presented as applying to earlier releases.

#### Scenario: Each blocked path has a documented remedy

- **WHEN** `/docs/troubleshooting` renders
- **THEN** it SHALL document a remedy for each unsigned-build path above

### Requirement: Downloads name the current release and link its assets

The download block SHALL live on the `/download` route. It SHALL name the release it is offering and SHALL link each advertised artefact directly to that release's asset URL.

It SHALL advertise the macOS universal `.dmg` (macOS 11.0+), the Windows NSIS installer and portable `.exe` (x64), the Linux `.deb` and `.AppImage` (x64), and the standalone `specforge-serve` archives including `linux-arm64`. Unsigned-build caveats SHALL appear inline and link to `/docs/troubleshooting`.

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

### Requirement: Pull-request review is documented

`/docs/pull-requests` SHALL explain GitHub and BitBucket discovery, review progress and actions in agreement with the `pull-request-viewer`, `pr-review-workspace`, `pull-request-actions`, `github-pull-requests` and `bitbucket-pull-requests` capabilities. The landing page and guides SHALL agree on when actions are sent.

#### Scenario: The page covers the review from access to action

- **WHEN** `/docs/pull-requests` renders
- **THEN** it SHALL state that provider access needs an enabled integration and a credential
- **AND** it SHALL describe the sidebar, Overview, Change, Discussion, Files, marking files and hunks as viewed, and resuming after a push
- **AND** it SHALL describe immediate comments and replies, separate approval or request for changes, thread resolution and pull-request actions
- **AND** it SHALL state which surfaces can act on a pull request

#### Scenario: The browser guide explains the consequences of submitting

- **WHEN** a reader opens `/docs/web-ui`
- **THEN** the guide SHALL explain immediate submission, separate review outcomes and the restriction to a loopback bind
- **AND** neither guide SHALL describe collecting review comments in a draft
