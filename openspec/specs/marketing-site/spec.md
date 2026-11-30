# marketing-site Specification

## Purpose

The SpecForge marketing site at `specforge.avantmedia.uk`, built from `site/` and published by `.github/workflows/site.yml`.

It lives in this repository because its documentation pages describe this repository's artefacts — the dashboard, the commit graph, the terminal UI, `specforge-serve`, the settings surface, the quarantine incantations, the npm route and the platform matrix of every release bundle. Co-location is the point: a renamed flag or a new platform can be documented in the same change that introduces it. The site previously lived in the Avant Media studio monorepo, where it drifted for exactly that reason.

Two properties are load-bearing and easy to break. The site names **no version number** anywhere, so it cannot go stale between releases — an e2e test fails the build if one appears. And `site/` is deliberately isolated from the desktop app: its own lockfile and `node_modules`, outside any workspace glob, with every command run from `site/` because the build plugins resolve paths from the working directory.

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

The site SHALL provide ten routes: `/`, `/changelog`, `/docs`, `/docs/workspaces`, `/docs/dashboard`, `/docs/commit-graph`, `/docs/terminal-ui`, `/docs/web-ui`, `/docs/settings`, and `/docs/troubleshooting`. Each SHALL prerender to a static HTML document and appear in the site's `sitemap.xml`.

`/changelog` is a top-level route rather than a documentation page: its audience includes visitors who are not reading the documentation, and its content is authored by the release command rather than by the site. Its behaviour is defined by the `changelog-page` capability.

A prerendered 404 document SHALL also be emitted. It is not a route: it carries `noindex`, is excluded from the sitemap, and is reached only by requesting a path that does not exist.

The site publishes no feed — it has no dated articles — so `/feed.xml` SHALL NOT exist.

#### Scenario: Every route is reachable

- **WHEN** a visitor navigates to any of the ten routes
- **THEN** the page is served with status 200 and renders its own H1

#### Scenario: Every route is in the sitemap

- **WHEN** the site is built
- **THEN** `site/dist/client/sitemap.xml` contains a `<loc>` for each of the ten routes and nothing else
- **AND** it contains no `<loc>` for the 404 document

#### Scenario: Adding a page without a date fails the build

- **WHEN** a page is added whose `+documentProps.ts` carries no `modified` or `date`
- **THEN** the build SHALL fail rather than emit a sitemap entry with an unauthored `<lastmod>`

### Requirement: Landing page states the product's positioning

The landing page SHALL open with an H1 stating what SpecForge does for spec-driven work. It SHALL currently read "Spec-driven work, from proposal to pull request." The page title and meta description SHALL carry the same proposal-to-pull-request framing, and the hero kicker SHALL describe SpecForge as a companion for spec-driven development without claiming that every surface is read-only. The word "viewer" SHALL NOT be used to describe the product in site copy, notwithstanding its use in the product README.

The landing page's "One change, end to end" section SHALL follow a change through three steps (Navigate, Read and Verify), and that arc SHALL reach the pull request. The Navigate step SHALL name the Dashboard, and the Verify step SHALL name pull requests and review progress alongside commits and diffs. The docs index intro SHALL introduce SpecForge by the same scope. Where site copy names the menu bar, system tray or status area, it SHALL name it as a place the active-change count appears, never as what SpecForge is.

#### Scenario: Landing page carries its headline

- **WHEN** the landing page renders
- **THEN** its H1 SHALL read "Spec-driven work, from proposal to pull request."
- **AND** its `<title>` SHALL read "SpecForge — Spec-driven work, from proposal to pull request"
- **AND** the meta description SHALL name both the proposal and the pull request
- **AND** the hero kicker SHALL read "A companion for spec-driven development"

#### Scenario: One change, end to end reaches the pull request

- **WHEN** the landing page's "One change, end to end" section renders
- **THEN** its H2 SHALL read "Follow the thinking all the way to the pull request."
- **AND** it SHALL hold exactly three articles, labelled "01 / Navigate", "02 / Read" and "03 / Verify"
- **AND** the Navigate article SHALL name the Dashboard
- **AND** the Verify article SHALL name commits, diffs, pull requests and the files and hunks already viewed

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

The site's dedicated safety section SHALL replace the obsolete blanket read-only claim with the precise design boundary: SpecForge never edits specs, never toggles task checkboxes, never changes local work or git state; the desktop app and the browser skin can post a pull-request review, each only after the reviewer explicitly confirms one frozen draft; the terminal does not post reviews; and SpecForge never merges a pull request. It SHALL state that GitHub and BitBucket access remains off until configured and SHALL state that a server published on a non-loopback address offers no review actions.

The section SHALL frame these boundaries as deliberate design choices and SHALL NOT hedge them with "yet", "for now" or "v1 only". It SHALL not call the whole product read-only, because a confirmed review is a provider write.

#### Scenario: The read-only section reads as intent, not limitation

- **WHEN** the landing page renders
- **THEN** a dedicated section SHALL describe the local-work, explicit-review and never-merge boundaries as design choices
- **AND** it SHALL contain no hedging language implying those boundaries are temporary

#### Scenario: The read-only section covers pull requests

- **WHEN** the landing page's safety section renders
- **THEN** it SHALL state that GitHub and BitBucket access remains off until configured
- **AND** it SHALL state that the desktop app and the browser skin post a review, and only after explicit confirmation of the exact draft
- **AND** it SHALL state that the terminal never posts one
- **AND** it SHALL state that a server published on a network address offers no review actions

#### Scenario: The safety section covers local work and merges

- **WHEN** the landing page's safety section renders
- **THEN** it SHALL state that SpecForge never changes local work or git state
- **AND** it SHALL state that SpecForge never merges a pull request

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

`/docs/settings` SHALL document the Claude and ChatGPT usage gauges: each off by default, each reading its local CLI login read-only, and the two independent of one another. Network calls SHALL be described in the plural, and the documentation SHALL state that with both gauges off the product makes no network call at all.

#### Scenario: Quota documentation matches the product

- **WHEN** `/docs/settings` renders
- **THEN** it SHALL describe both gauges as independently opt-in
- **AND** it SHALL state that with both off, no network call is made

### Requirement: Troubleshooting covers every unsigned-build path

`/docs/troubleshooting` SHALL cover each way an unsigned build is blocked: macOS Gatekeeper (right-click ▸ Open), Windows SmartScreen (More info → Run anyway), WebView2 for the portable `.exe`, the Linux `.deb` and `.AppImage`, and `xattr -dr com.apple.quarantine` for the standalone terminal-UI and `specforge-serve` binaries, which have no right-click ▸ Open affordance.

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

The download block SHALL name the release it is offering and SHALL link each
advertised artefact directly to that release's asset URL.

It SHALL advertise the macOS universal `.dmg` (macOS 11.0+), the Windows NSIS
installer and portable `.exe` (x64), the Linux `.deb` and `.AppImage` (x64), the
standalone terminal-UI archives, and the standalone `specforge-serve` archives
including `linux-arm64`. Unsigned-build caveats SHALL appear inline and link to
`/docs/troubleshooting`.

Every control styled as a download SHALL resolve to an asset. A control that
merely navigates — to the releases page, the documentation or the package
registry — SHALL be visually distinct from one that downloads.

The version SHALL be rendered from a single constant in the site's
configuration, never fetched at page load. See the *No cookies and no analytics*
requirement.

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

The landing page SHALL present a working download and the no-download npm route
without scrolling, on a viewport of 1440x900.

The hero's primary action SHALL download a file rather than scroll the page, and
the landing page SHALL NOT render a strip of platform labels styled as controls
but carrying no behaviour.

The site header's download link is exempt: it must resolve from every route, so
on the landing page it necessarily targets a section of that page. It is styled
as navigation, not as a download.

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

The server-rendered HTML SHALL carry a platform-neutral download control
targeting the repository's releases page. After hydration the control SHALL be
relabelled and retargeted to the detected platform's asset.

Detection SHALL read only information the browser already holds and SHALL issue
no request. Every other platform's asset SHALL remain reachable without
JavaScript.

#### Scenario: Detection leads with the visitor's platform

- **WHEN** the page hydrates and the visitor's platform is recognised
- **THEN** the primary control SHALL name that platform and link its asset

#### Scenario: The control works without JavaScript

- **WHEN** the page is rendered with scripting unavailable
- **THEN** the primary control SHALL still resolve to a working download route
- **AND** every platform's asset SHALL remain reachable from the page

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
