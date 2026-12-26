## MODIFIED Requirements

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

### Requirement: Both usage-quota gauges are documented accurately

`/docs/settings` SHALL describe the Claude and ChatGPT gauges as independently off by default, each reading its local CLI login read-only. The absence of quota requests SHALL be distinguished from provider traffic.

#### Scenario: Quota documentation matches the product

- **WHEN** `/docs/settings` renders
- **THEN** it SHALL describe both gauges as independently opt-in
- **AND** it SHALL state that with both off no quota requests are made and enabled pull-request integrations can still contact providers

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

## ADDED Requirements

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
