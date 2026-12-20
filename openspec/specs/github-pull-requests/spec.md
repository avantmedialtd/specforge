# github-pull-requests Specification

## Purpose

Defines opt-in GitHub pull-request tracking for SpecForge, the structural twin of BitBucket's (see the `bitbucket-pull-requests` capability): a background poller in the headless app layer that sends one read-only GraphQL query, fixed at build time, to `https://api.github.com/graphql` on each refresh and lists the viewer's open authored pull requests and those awaiting their review; a single write-only token stored in the application settings and overridable from `GH_TOKEN` then `GITHUB_TOKEN`; the row signals the query carries (review summary, checks, conflicts, unresolved conversations, author); the GitHub-shaped failure classification (rate limits signalled by headers, bodies and 200 errors, a missing scope, withheld results) with its capped backoff; the snapshot's own cache event; the rows and notices the workspace tree renders from it, a row awaiting the viewer's review marked as such; how a row is opened on each transport; the privacy posture; and the terminal frontend's deliberate toggle-only stance.

## Requirements

### Requirement: Opt-in GitHub Pull-Request Tracking

The system SHALL provide a "GitHub pull requests" feature that is disabled by default and controlled by a persisted `github.enabled` setting, independent of the BitBucket pull-request feature (see the *Opt-in Pull-Request Tracking* requirement in the `bitbucket-pull-requests` capability): either, both or neither MAY be enabled. Token resolution, polling and GitHub's rows and notices in the workspace tree (see *GitHub Pull Requests in the Workspace Tree*) SHALL be active only while the setting is enabled. Disabling the setting SHALL stop polling and remove those rows and notices from every frontend that renders them, without a restart, and SHALL leave BitBucket's rows and notices as they were.

#### Scenario: Disabled by default on first run

- **WHEN** a user opens SpecForge with no prior `github` settings block
- **THEN** the feature is off, no GitHub pull-request row or notice is rendered, no token is read, and no request is made to GitHub

#### Scenario: Enabling starts tracking

- **WHEN** the user enables the setting
- **THEN** the system begins polling and lists the snapshot's pull requests in the workspace tree once a snapshot is available

#### Scenario: Disabling stops tracking

- **WHEN** the user disables the setting
- **THEN** the system stops polling, collapses the GitHub snapshot to the disabled state, and GitHub's rows and notices disappear from the desktop and the browser skin

#### Scenario: The two providers are independent

- **WHEN** the BitBucket feature is enabled and the GitHub feature is disabled
- **THEN** the workspace tree lists BitBucket's pull requests and no request is made to GitHub
- **AND** enabling GitHub afterwards adds GitHub's rows without changing BitBucket's

### Requirement: The GitHub Token Is Stored Write-Only

The native desktop Settings view SHALL accept a single GitHub token and SHALL save a newly submitted non-empty token in the operating system credential store under SpecForge's GitHub namespace. The secure write and atomic settings update SHALL form one reported rollback-safe transaction: only the versioned secure entry identified as active by committed non-secret settings metadata is eligible, and a newly staged entry SHALL NOT become eligible until settings activates it and removes the plaintext token field. Setting an empty token SHALL clear both the active secure entry and any legacy plaintext value through the same rollback-safe boundary. Any failed save, replacement or clear SHALL leave the previously resolved and stored credential state and write authority unchanged, and no operation SHALL report success while only half applied. Interrupted staging and cleanup SHALL recover as specified by *The Settings File Is Saved Atomically and in Order*. The browser transport SHALL expose no token setter or clearer.

Legacy settings containing a plaintext token SHALL remain readable for list, detail, file and image reads, but that source SHALL NOT authorise a pull-request review write (see the *Current State Authorises Every Action* requirement in the `pull-request-actions` capability). No command on any transport SHALL return a token. The configuration getter SHALL report only whether a credential is available, its active source (`environment`, `secure`, `legacy` or `none`) and its independently clearable stored source (`secure`, `legacy` or `none`), together with the enabled flag and refresh interval. Thus an environment override MAY be active while native Settings still reports an underlying stored entry that its clear action can remove.

Credential resolution SHALL preserve this order, skipping an absent or empty source: `GH_TOKEN`, then `GITHUB_TOKEN`, then the active operating-system credential-store entry named by settings, then the legacy plaintext setting. When none yields a token the snapshot SHALL be unauthenticated. A durable resolution for a review-action boundary SHALL recover any credential transaction and read current settings under the settings inter-process lock rather than trust this process's older in-memory secure-source metadata. Review actions SHALL accept an environment or secure-store credential only after the action capability's fingerprint, actor, snapshot, commit and decision checks succeed.

The Settings copy SHALL state that a classic token needs the `repo` scope to see private repositories and that this scope permits the bounded review writes SpecForge performs after confirmation; that a fine-grained token needs read access required by the pull-request viewer and read/write pull-request access to submit reviews; that a read-only token can still power the pull-request list and viewer but not review actions; that a token must be authorised for each organisation enforcing single sign-on; that `gh auth token` prints a token the GitHub CLI already holds; and where a GitHub token is created.

#### Scenario: The token is never read back

- **WHEN** a frontend requests the GitHub configuration
- **THEN** the response reports the non-secret active and stored credential sources and whether a token is available
- **AND** the token value is absent from the response

#### Scenario: Replacing the token

- **WHEN** no GitHub token environment variable is active, and the user submits a token in native Settings and the complete save transaction succeeds
- **THEN** the secure entry is persisted, any legacy plaintext field is removed, and the next refresh uses it without an application restart

#### Scenario: A failed secure save grants no new authority

- **WHEN** the user submits a token and the operating system credential store rejects or cannot persist it
- **THEN** Settings reports the failure on the token control
- **AND** the submitted token is not written to application settings or used for a review action

#### Scenario: A failed settings commit preserves the prior credential

- **WHEN** secure staging succeeds but removing legacy plaintext or activating the new secure entry cannot be persisted
- **THEN** Settings reports the save failure and the previous credential remains the resolved credential
- **AND** the staged token grants no review authority

#### Scenario: A staged token remains ineligible after interruption

- **WHEN** the process exits after securely staging a replacement token but before settings activates it
- **THEN** the next durable resolution recovers the transaction and resolves the previously committed source
- **AND** the staged token grants no read or review authority

#### Scenario: Clearing the token

- **WHEN** the user submits an empty token and neither environment variable is set
- **THEN** the secure entry and legacy plaintext field are removed
- **AND** the next refresh reports the unauthenticated state

#### Scenario: A failed clear restores both stores

- **WHEN** clearing one stored token resource succeeds but clearing the other resource or committing settings fails
- **THEN** Settings reports the clear failure and restores the previous stored state
- **AND** the previously resolved credential and write authority remain in effect

#### Scenario: GH_TOKEN takes precedence

- **WHEN** `GH_TOKEN` and `GITHUB_TOKEN` are both set to non-empty values and a token is held in the credential store or legacy settings
- **THEN** the poller authenticates with `GH_TOKEN`

#### Scenario: GITHUB_TOKEN is the fallback

- **WHEN** `GH_TOKEN` is absent or empty and `GITHUB_TOKEN` is set
- **THEN** the poller authenticates with `GITHUB_TOKEN` regardless of what is securely or historically stored

#### Scenario: Secure storage precedes legacy plaintext

- **WHEN** neither environment variable is set and both a secure entry and a legacy plaintext token exist
- **THEN** the secure entry is used
- **AND** the legacy plaintext token cannot authorise a review write

#### Scenario: An environment override does not hide a stored token

- **WHEN** `GH_TOKEN` is active while a secure or legacy token is also stored
- **THEN** the configuration reports `environment` as the active source and the applicable non-secret stored source separately
- **AND** native Settings can clear the stored token without changing the process environment

### Requirement: One Constant Read-Only Query

While enabled and holding a token, each refresh SHALL issue exactly one HTTP request: a `POST` to `https://api.github.com/graphql` whose body carries a single GraphQL query fixed at build time. The query SHALL be a read-only operation — never a mutation or subscription — and no value supplied at runtime SHALL be interpolated into it.

The query SHALL list two sets of open pull requests:

- **authored** — the open pull requests authored by the token's account, across every repository the token can read, most recently updated first; and
- **review requested** — the open pull requests on which a review is requested from the token's account, directly or through a team it belongs to, most recently updated first.

The query SHALL also read the viewer's stable node id and login, and each listed pull request's node id and author's stable node id and login. Private snapshot context SHALL retain those values and the non-secret fingerprint of the resolved credential under which the refresh ran for action authorisation, but SHALL expose no credential or fingerprint through the row or public snapshot. A response without a stable viewer id SHALL remain usable for read-only rows but SHALL give those rows no review-action capability.

Each list SHALL be limited to its first 50 entries and no further page SHALL be requested. Pull requests in archived repositories SHALL be excluded from both lists. A pull request present in both sets — possible when a team the account belongs to is requested on the account's own pull request — SHALL be listed once, in the authored set, so no web URL appears twice in the snapshot. Each list SHALL be ordered by its updated time, most recent first, when stored in the snapshot.

$$\text{requests per refresh} = 1$$

#### Scenario: One request lists both sets

- **WHEN** a refresh runs with a valid token
- **THEN** exactly one request is sent, to `https://api.github.com/graphql`
- **AND** the snapshot carries the account's open authored pull requests and the open pull requests awaiting its review

#### Scenario: The query cannot write

- **WHEN** the query sent by the poller is inspected
- **THEN** it is a `query` operation containing no `mutation` or `subscription`
- **AND** it is byte-identical on every refresh

#### Scenario: Stable identities accompany an actionable row

- **WHEN** the poll query returns a viewer and a review-requested pull request
- **THEN** the snapshot retains the viewer node id, pull-request node id and author node id
- **AND** later action authorisation does not infer identity from display login alone

#### Scenario: Missing viewer identity leaves reads available

- **WHEN** the poll response can be parsed into rows but carries no stable viewer id
- **THEN** those rows remain available to the workspace tree and the pull-request viewer
- **AND** every review-action capability on them is unavailable

#### Scenario: A team review request is listed

- **WHEN** a review is requested from a team the account belongs to, and not from the account directly
- **THEN** that pull request appears in the review-requested set

#### Scenario: Archived repositories are excluded

- **WHEN** the account authored an open pull request in a repository that has since been archived
- **THEN** that pull request appears in neither set

#### Scenario: A pull request in both sets is listed once

- **WHEN** the account's own open pull request has a review requested from a team the account belongs to
- **THEN** it appears in the authored set only

#### Scenario: Only the first 50 are listed

- **WHEN** the account has more than 50 open authored pull requests
- **THEN** the 50 most recently updated are listed and no further request is made

### Requirement: GitHub Row Signals

Each row SHALL carry the repository's `owner/name`, the pull-request number, title, head and base branch names, the web URL, the draft flag, the updated time as Unix epoch seconds, the author's login when GitHub reports one, and:

- a **review summary** of approvals, changes requested and pending reviews, where approvals and changes requested count the latest opinionated review of each reviewer other than the author in the `APPROVED` and `CHANGES_REQUESTED` states respectively, and pending counts the outstanding review requests, whether to a user or a team; the summary SHALL be absent when the response lacked either input, so an unknown review state stays distinct from one with no activity;
- a **checks state** derived from the check rollup of the pull request's latest commit: `SUCCESS` is passing; `FAILURE` and `ERROR` are failing; `PENDING` and `EXPECTED` are pending; no rollup means no checks state;
- a **conflicting** flag that is true only when GitHub reports the pull request's mergeability as `CONFLICTING`, so an as-yet-uncomputed mergeability reads as not conflicting rather than as unknown; and
- the number of **unresolved review conversations**, counted among the first 100 review threads.

A row whose web URL does not begin with `https://github.com/` SHALL carry an empty URL and SHALL NOT be openable.

#### Scenario: A reviewed pull request summarises its reviews

- **WHEN** a pull request's latest opinionated reviews are one approval and one change request, and two review requests are outstanding
- **THEN** its summary reports one approval, one change request and two pending

#### Scenario: Checks map onto three states

- **WHEN** the latest commit's check rollup is `ERROR`
- **THEN** the row's checks state is failing
- **AND** a rollup of `EXPECTED` is pending, and a missing rollup is no checks state

#### Scenario: Uncomputed mergeability is not a conflict

- **WHEN** GitHub reports the mergeability as `UNKNOWN`
- **THEN** the row is not conflicting

#### Scenario: Unresolved conversations are counted

- **WHEN** a pull request has three review threads, one of which is resolved
- **THEN** the row reports two unresolved conversations

#### Scenario: A foreign link is not openable

- **WHEN** a row's URL does not begin with `https://github.com/`
- **THEN** the row's URL is empty and activating it opens nothing

### Requirement: GitHub Failure Classification

The poller SHALL classify each reply before reading rows:

- a transport error, a redirect, or any non-success status not listed below SHALL be transient;
- HTTP 403 or 429 carrying a rate-limit signal — a `Retry-After` header, an `x-ratelimit-remaining` header of `0`, or a body reporting a primary or secondary rate limit — SHALL be rate-limited, as SHALL an HTTP 429 without any of these, and as SHALL a successful reply whose body reports an error of type `RATE_LIMITED`;
- HTTP 401, and HTTP 403 without any rate-limit signal, SHALL be unauthenticated;
- a successful reply whose body carries no usable `data` SHALL be unauthenticated when its errors include one of type `INSUFFICIENT_SCOPES` — the token exists but lacks a scope the query needs, which is corrected in Settings rather than by waiting — and unavailable otherwise.

A rate-limited reply, whatever its status, SHALL defer the next refresh by the reply's `Retry-After` seconds when present, else — only when its `x-ratelimit-remaining` is `0` — until its `x-ratelimit-reset` time, else by 300 seconds; and never by more than one hour. GitHub sends a reset on every reply, but it dates the primary window, so a secondary limit (whose primary quota is not spent) SHALL NOT wait for it. The cap keeps a hostile or corrupt header from stalling or crashing the poller.

$$\text{delay} = \min\left(3600,\ \begin{cases} \text{Retry-After} & \text{if present} \\ \max(\text{reset} - \text{now},\ 0) & \text{else if remaining} = 0 \text{ and reset present} \\ 300 & \text{otherwise} \end{cases}\right)$$

A successful reply that carries usable `data` together with errors SHALL still be read: an entry GitHub withheld (returned as null) SHALL be omitted from its list and counted in the snapshot's withheld count, and the remaining entries SHALL be listed.

#### Scenario: An exhausted quota on a 403 backs off

- **WHEN** a reply is HTTP 403 with `x-ratelimit-remaining: 0` and an `x-ratelimit-reset` 600 seconds in the future, with the refresh interval at its 120-second default
- **THEN** the snapshot keeps its previous rows marked stale
- **AND** no further request is made for 600 seconds
- **AND** the snapshot is not unauthenticated

#### Scenario: A rate limit reported in the body backs off by the headers

- **WHEN** a reply is HTTP 200 whose body carries an error of type `RATE_LIMITED`, with `x-ratelimit-remaining: 0` and an `x-ratelimit-reset` 900 seconds in the future
- **THEN** the reply is treated as rate-limited, not as unavailable
- **AND** no further request is made for 900 seconds

#### Scenario: A secondary rate limit is not a credential problem

- **WHEN** a reply is HTTP 403 with no `Retry-After` header, an `x-ratelimit-remaining` of `4000`, an `x-ratelimit-reset` 55 minutes in the future, and a body reporting that a secondary rate limit was exceeded
- **THEN** the reply is rate-limited and the next refresh is deferred by 300 seconds, not until the reset
- **AND** the snapshot is not unauthenticated

#### Scenario: A hostile delay is capped

- **WHEN** a rate-limited reply carries `Retry-After: 18446744073709551615`
- **THEN** the next refresh is deferred by one hour
- **AND** the poller keeps running

#### Scenario: A plain 403 is a credential problem

- **WHEN** a reply is HTTP 403 with no `Retry-After` header, a non-zero or absent `x-ratelimit-remaining`, and a body reporting no rate limit
- **THEN** the snapshot is unauthenticated and GitHub's notice beneath the workspace tree points to Settings

#### Scenario: A missing scope is a credential problem

- **WHEN** a reply is HTTP 200 with no `data` and an error of type `INSUFFICIENT_SCOPES`
- **THEN** the snapshot is unauthenticated and GitHub's notice beneath the workspace tree points to Settings

#### Scenario: Withheld entries are counted, not fatal

- **WHEN** a reply carries data in which two review-requested entries are null, together with errors explaining why
- **THEN** the other entries are listed
- **AND** the snapshot's withheld count is two

#### Scenario: A redirect is not followed

- **WHEN** GitHub answers the request with a redirect
- **THEN** the redirect is not followed, the credential is sent nowhere else, and the reply is transient

### Requirement: GitHub Polling With Caching and Backoff

While enabled, the system SHALL refresh on an interval governed by a persisted `github.refreshSecs` setting that defaults to 120 seconds and is floored at 60 seconds, SHALL cache the latest snapshot, SHALL NOT keep more than one refresh in flight, and SHALL run off the UI thread.

$$\text{interval} = \max(\text{refreshSecs},\ 60)$$

A transient or rate-limited reply SHALL keep the previous rows of both lists and mark the snapshot stale; when there are no previous rows the snapshot SHALL be unavailable. An unauthenticated or unavailable outcome SHALL replace the snapshot with that state. A response that cannot be parsed SHALL NOT crash or block other features. The system SHALL issue no request while disabled.

The deferral a rate-limited reply causes SHALL be a **deadline** that belongs to the provider, not to the poller, and that every detail read checks (see the *Shared Backoff and Detail Budget* requirement in the `pull-request-viewer` capability). The system SHALL keep two such deadlines for GitHub, because GraphQL and REST draw on separate primary rate limits. Each is set by the delay of the *GitHub Failure Classification* requirement, so neither is ever more than one hour ahead:

- the **GraphQL deadline**, set by a rate-limited reply to the poller's query or to a detail read's GraphQL query;
- the **REST deadline**, set by a rate-limited reply to a detail read's files request that does not report a secondary rate limit, whether or not it names its resource (`x-ratelimit-resource: core`).

A rate-limited reply that reports a secondary rate limit, to any of these requests, SHALL set both deadlines. The poller SHALL send nothing before the GraphQL deadline, whichever request set it. It SHALL NOT wait on the REST deadline, on the viewer's hourly detail budget or on the viewer's reads in flight, so a REST quota spent by other tools on the same token, or a spent detail budget, never stalls the lists the workspace tree shows. A detail read's reply SHALL NOT change the snapshot: a rate-limited one only sets deadlines, and its other outcomes belong to the read (see the *GitHub Detail Reads* requirement in the `pull-request-viewer` capability).

$$\text{send}_{\text{poller}}(t) \implies \text{enabled} \;\wedge\; t \ge \text{deadline}_{\text{GraphQL}}$$

Both deadlines SHALL survive disabling and re-enabling the feature and saving a token: neither event SHALL reset them. Re-enabling the feature while the GraphQL deadline holds SHALL publish and announce an unavailable snapshot at once, as a rate-limited refresh with no previous rows does, and the first refresh SHALL then wait out the deadline. GitHub's notice beneath the workspace tree and any pull-request address therefore say that GitHub is unavailable rather than loading.

#### Scenario: Periodic refresh

- **WHEN** the feature is enabled and the refresh interval elapses
- **THEN** the system issues one request and replaces the cached snapshot on success

#### Scenario: Offline keeps the last snapshot

- **WHEN** a refresh fails with a transport error and a previous snapshot with rows exists
- **THEN** the workspace tree continues to show the previous rows of both lists, de-emphasised as stale

#### Scenario: A tiny interval is floored

- **WHEN** the refresh interval is set below 60 seconds
- **THEN** refreshes occur no more often than every 60 seconds

#### Scenario: A detail query's rate limit holds the poller

- **WHEN** a detail read's GraphQL query is answered HTTP 429 with `Retry-After: 600`, with the refresh interval at its 120-second default
- **THEN** the poller sends no request until 600 seconds after that reply

#### Scenario: A secondary limit on a files request holds the poller

- **WHEN** a detail read's files request is answered HTTP 403 with no `Retry-After` header, an `x-ratelimit-remaining` of `4000`, and a body reporting that a secondary rate limit was exceeded
- **THEN** the GraphQL deadline and the REST deadline are both set 300 seconds ahead
- **AND** the poller sends no request for 300 seconds

#### Scenario: A spent REST quota does not hold the poller

- **WHEN** no GraphQL deadline holds, and a detail read's files request is answered HTTP 403 with `x-ratelimit-resource: core`, `x-ratelimit-remaining: 0` and an `x-ratelimit-reset` 900 seconds in the future
- **THEN** the REST deadline is set 900 seconds ahead and no GraphQL deadline is set
- **AND** the poller's next refresh is sent when the refresh interval elapses

#### Scenario: The poller's rate limit holds the detail reads

- **WHEN** the poller's query is answered HTTP 429 with `Retry-After: 300`
- **THEN** for 300 seconds no detail read sends a request to GitHub, neither its GraphQL query nor a files request

#### Scenario: A detail read's failure leaves the snapshot unchanged

- **WHEN** the snapshot is fresh, and a detail read's query answers HTTP 401 or one of its files requests answers HTTP 404
- **THEN** the snapshot keeps the rows of both lists and is not marked unauthenticated, unavailable or stale
- **AND** the outcome belongs to that read alone

#### Scenario: A deadline survives switching the feature off and on

- **WHEN** the GraphQL deadline is 600 seconds ahead and the user disables the feature and then enables it again
- **THEN** an unavailable snapshot is published and announced at once, and GitHub's notice beneath the workspace tree says that it is unavailable
- **AND** the poller sends no request until the deadline passes

#### Scenario: Saving a token keeps the deadline

- **WHEN** the GraphQL deadline is 600 seconds ahead and the user saves a new token
- **THEN** the poller sends no request until the deadline passes

### Requirement: The GitHub Snapshot Is Announced on the Cache Stream

A changed GitHub snapshot SHALL be announced by a `github-pull-requests-updated` event carrying no payload, derived from its own cache-event variant so it reaches the desktop forwarder and the browser skin's event stream through the one shared envelope mapping. Frontends SHALL re-read the snapshot through `get_github_pull_requests` on receipt. An unchanged snapshot SHALL NOT be announced; a new fetch time alone is not a change. A GitHub refresh SHALL NOT cause a frontend to re-read the BitBucket snapshot.

#### Scenario: A refresh that changes nothing is silent

- **WHEN** a refresh yields a snapshot equal to the cached one apart from its fetch time
- **THEN** no event is emitted

#### Scenario: The browser skin receives the announcement

- **WHEN** the GitHub snapshot changes while the browser skin is connected
- **THEN** the browser skin receives `github-pull-requests-updated` over its event stream and re-reads the GitHub snapshot
- **AND** it does not re-read the BitBucket snapshot

### Requirement: Opening a GitHub Pull Request

Activating a GitHub row of the workspace tree (see *GitHub Pull Requests in the Workspace Tree*), authored or review-requested, SHALL open the pull request in SpecForge by the same rule as a BitBucket row (see the *Opening a Pull Request* requirement in the `bitbucket-pull-requests` capability):

- **A click, Enter or Space** SHALL show the pull request in the main window's center pane at its pull-request address, `/pr/github/<owner>/<repo>/<number>`, adding a history entry (see the *Pull-Request Addresses* requirement in the `view-routing` capability).
- **A click held with the platform's new-window modifier** — Cmd on macOS, Ctrl elsewhere — SHALL open the pull request in its own window: a desktop window in the desktop application, a browser tab in the browser skin. A window or tab already open for that pull request SHALL be brought to the front and focused rather than a second opened, and the gesture SHALL leave the launching view unchanged. The modifier SHALL be selected by platform: on macOS a Ctrl-click is the secondary click, and SHALL open nothing.

A row whose URL is empty SHALL open nothing (see *GitHub Row Signals*).

The pull request's web page SHALL open from the "Open on GitHub" control in the pull-request view's header (see the *Pull-Request View* requirement in the `pull-request-viewer` capability), by the same means as a BitBucket pull request's: on the desktop, for a pull request listed in the current GitHub snapshot, through the `open_pull_request` command, which SHALL accept the web URL of any row in either list of the current GitHub snapshot; in the browser skin as a link opening a new opener-isolated tab. The web transport SHALL still expose no `open_pull_request` command.

#### Scenario: A review-requested row opens on the desktop

- **WHEN** the user clicks a row carrying the "Review" tag in the desktop application
- **THEN** the center pane shows that pull request at its address `/pr/github/<owner>/<repo>/<number>`
- **AND** the view's header offers "Open on GitHub", which opens the pull request's web page in the system browser without navigating the window

#### Scenario: A row opens a new tab in the browser skin

- **WHEN** the user clicks a GitHub row in the browser skin holding Cmd on macOS or Ctrl elsewhere
- **THEN** the pull request opens in a tab of its own, at its pull-request address
- **AND** the SpecForge page itself does not navigate
- **AND** repeating the gesture brings that tab to the front rather than opening another

#### Scenario: A modifier click opens a pull-request window on the desktop

- **WHEN** an artifact is displayed and the user clicks the row of one of their own pull requests in the desktop application holding Cmd on macOS or Ctrl elsewhere
- **THEN** the pull request opens in its own window
- **AND** the center pane still shows the artifact, and the navigation history is unchanged

#### Scenario: The secondary click opens nothing on macOS

- **WHEN** the user Ctrl-clicks a GitHub row on macOS, which is that platform's secondary click
- **THEN** no window or tab opens for the pull request
- **AND** the center pane does not change

### Requirement: GitHub Privacy and Safety

The system SHALL send the GitHub token only to `https://api.github.com`, and only in the `Authorization` header of:

- the poller's request named in *One Constant Read-Only Query*;
- the pull-request viewer's detail, file, file text and changed-file image reads (see the *GitHub Detail Reads*, *Pull-Request File Text Reads* and *Pull-Request Image Reads* requirements in the `pull-request-viewer` capability); and
- the one mutation a pull-request action sends, as set out below.

A commits read SHALL consist only of one `POST` to `https://api.github.com/graphql` carrying a read-only commits query fixed at build time (see the *Pull-Request Commit Reads* requirement in the `pull-request-viewer` capability), its values only in variables. An attributes read SHALL consist only of one `GET` of `https://api.github.com/repos/{owner}/{name}/contents/.gitattributes` naming the cached detail's base commit as its `ref`: the one read of a path that need not be among the cached detail's files, fixed at build time (see the *Generated Files Are Collapsed* requirement in the `pull-request-viewer` capability). It SHALL be sent only when that base commit is 40 hexadecimal digits; an empty or other base SHALL send nothing. A detail read SHALL consist only of:

- a `POST` to `https://api.github.com/graphql` carrying a read-only query fixed at build time, never a mutation or subscription; and
- `GET` requests for the pages of `https://api.github.com/repos/{owner}/{name}/pulls/{number}/files`.

A file text read, which loads one changed file's new version for context expansion, SHALL consist only of one `GET` of `https://api.github.com/repos/{owner}/{name}/contents/{path}` naming the cached detail's head commit as its `ref`, for the new path of a file among the cached detail's files. A file read, which loads one file GitHub sent without its patch, and a changed-file image read, which loads the two versions of one image file, SHALL each consist only of:

- at most one `GET` of `https://api.github.com/repos/{owner}/{name}/compare/{base}...{head}`, naming the cached detail's base and head commits; and
- `GET` requests of `https://api.github.com/repos/{owner}/{name}/contents/{path}`, each naming as its `ref` either the cached detail's head commit or the merge base that compare returned for it, for a path among the cached detail's files.

A pull-request action (see *Review Comments Post at Once*, *The Review Decision Is Its Own Action*, *Immediate Pull-Request Actions* and *Conversation Comment Actions* in the `pull-request-actions` capability) SHALL send exactly one fixed-at-build-time GraphQL mutation and no query: one review submitted at once, holding a single inline comment, single-line or ranged, or a decision with its note; one reply to a review thread; one thread's resolution or reopening; one conversation comment added, edited or deleted, or one submitted review's summary edited; or the pull request's merge, close or reopen. Runtime values SHALL travel only as GraphQL variables. It SHALL create no pending review, and SHALL send no branch, repository-content, reaction or unrelated-review mutation, and nothing after its one mutation.

A detail read, a file read, a file text read, a changed-file image read or a pull-request action SHALL be sent only for a pull request listed in the current GitHub snapshot. Its owner, repository name, number and node id SHALL be taken from that row or a currently authorised detail, never from a URL or any other untrusted value the caller supplies. Read-query values SHALL reach GraphQL only through variables, so query text stays byte-identical whichever pull request it reads. A file read's, file text read's or changed-file image read's commits and path SHALL be taken from the cached detail, never from the caller. A file read, file text read or changed-file image read of a file whose old or new path has a `.` or `..` segment SHALL be unavailable, and SHALL send nothing, since the API host would resolve the segment to another of its paths. Review values SHALL be fenced as the `pull-request-actions` capability requires.

The token SHALL NOT be written to logs or diagnostic output and SHALL NOT be sent through an ambient proxy configuration unless the user has turned the proxy setting on (see the *A Proxy Is Honoured Only on Request* requirement in the `outbound-https-trust` capability). No authenticated operation above SHALL follow a redirect. All GitHub integration activity SHALL occur only while the feature is enabled: a detail read, file read, file text read and changed-file image read SHALL re-check the enabled flag and credential generation before each request, and a pull-request action SHALL additionally re-check its current listed row, trusted ids, freshly resolved credential fingerprint and stable actor against what its authorisation recorded, as the action capability requires. Each SHALL send nothing more once its applicable check fails. These authenticated operations SHALL contact no GitHub host other than `api.github.com`.

Embedded description/comment images SHALL be a separate, credentialless content operation governed by the *Embedded Image Reads Are Authorised by Published Content* and *Embedded Image Transport Cannot Reach Private Networks or Carry Credentials* requirements in the `pr-content-loading` capability. That operation SHALL be allowed to contact its authorised public HTTPS source and bounded independently checked redirect targets while the provider and image preference are enabled, but SHALL never carry the GitHub token or borrow the authenticated transport. It SHALL not broaden any endpoint, redirect or budget rule of the authenticated reads above.

#### Scenario: Only the official endpoint

- **WHEN** the poller, an authenticated pull-request read or a pull-request action issues any request
- **THEN** its host is `api.github.com` and no other destination receives the token

#### Scenario: Token never logged

- **WHEN** the poller, a pull-request read or a pull-request action builds and sends a request, or a request fails
- **THEN** the token value appears in no log line, journal, event or diagnostic output

#### Scenario: No request while disabled

- **WHEN** the feature is disabled
- **THEN** no request is made by the poller, a detail read, a file read, a file text read, a changed-file image read, an embedded-image read or a pull-request action, regardless of the credential source or refresh interval

#### Scenario: Detail reads stay on the API host

- **WHEN** a detail read runs for pull request 42 of `acme/api`, which the GitHub snapshot lists
- **THEN** each of its requests is either the detail query sent as a `POST` to `https://api.github.com/graphql` or a `GET` of a page of `https://api.github.com/repos/acme/api/pulls/42/files`
- **AND** no other destination receives the token

#### Scenario: File reads stay on the API host

- **WHEN** a file read loads `src/huge.json` of pull request 42 of `acme/api`
- **THEN** each of its requests is a `GET` of `https://api.github.com/repos/acme/api/compare/…` naming the cached base and head commits, or of `https://api.github.com/repos/acme/api/contents/src/huge.json` naming the cached head commit or the merge base as its `ref`
- **AND** no other destination receives the token

#### Scenario: Image reads stay on the API host

- **WHEN** a changed-file image read loads `icons/app.png` of pull request 42 of `acme/api`
- **THEN** each of its requests is a `GET` of `https://api.github.com/repos/acme/api/compare/…` naming the cached base and head commits, or of `https://api.github.com/repos/acme/api/contents/icons/app.png` naming the cached head commit or the merge base as its `ref`
- **AND** no other destination receives the token

#### Scenario: A path that would leave its commit is not read

- **WHEN** a file read or a changed-file image read is asked for a file that the cached detail lists at `img/../../user`
- **THEN** the read is unavailable and no request is sent

#### Scenario: A pull request outside the snapshot is not read

- **WHEN** `get_pull_request_detail` is invoked for a GitHub pull request that matches no row of the current GitHub snapshot
- **THEN** no request is sent to GitHub

#### Scenario: A pull request outside the snapshot is not reviewed

- **WHEN** a review command names a GitHub pull request that matches no row of the current GitHub snapshot
- **THEN** no request is sent to GitHub

#### Scenario: A detail read follows no redirect

- **WHEN** GitHub answers a detail read's files request with a redirect
- **THEN** the redirect is not followed and the token is sent nowhere else
- **AND** the read reports that pull request as unavailable

#### Scenario: Disabling stops a detail read between requests

- **WHEN** the feature is disabled while a detail read is between two of its requests
- **THEN** the read sends no further request
- **AND** its result is neither cached nor returned

#### Scenario: Disabling stops a review operation between requests
- **WHEN** the feature is disabled between an action's authorisation and its request
- **THEN** it sends no further request
- **AND** nothing is sent again later by itself

#### Scenario: Review mutations are bounded
- **WHEN** every GraphQL mutation available to a GitHub pull-request action is inspected
- **THEN** each acts only on the listed pull request, or on one thread, comment or review of it that the cached detail names
- **AND** no mutation can change repository content, leave a review pending, or alter an unrelated review

#### Scenario: A screenshot host receives no GitHub authority

- **WHEN** an enabled embedded-image read fetches a supported screenshot from a public HTTPS host named in a current published PR comment
- **THEN** that host receives a credentialless request through the separate checked transport
- **AND** changed-file reads still send the token only to `api.github.com`

#### Scenario: A file text read sends one contents GET
- **WHEN** the reader expands context in `src/api.ts` of a listed GitHub pull request for the first time
- **THEN** exactly one GET of `contents/src/api.ts` at the cached head commit is sent, and no compare

#### Scenario: A commits read stays on the API host
- **WHEN** the rail reads a listed pull request's commits
- **THEN** one GraphQL POST is sent to `api.github.com`, carrying the constant commits query

#### Scenario: An attributes read needs a whole base commit
- **WHEN** the cached detail's base commit is empty, a branch name or not 40 hexadecimal digits
- **THEN** the attributes read sends nothing

### Requirement: The Terminal Frontend Does Not Render the GitHub Panel

The terminal frontend SHALL expose the GitHub enabled toggle on its Settings screen (see the *Terminal Settings Screen* requirement in the `terminal-ui` capability) but SHALL NOT start the GitHub poller and SHALL NOT render pull requests: its tree holds no pull-request row, no "Other repositories" section and no provider notice. The terminal frontend SHALL load a settings file carrying a `github` block without error.

#### Scenario: The terminal loads the settings block

- **WHEN** the terminal frontend starts with a settings file containing a `github` block
- **THEN** it starts successfully and makes no request to GitHub

#### Scenario: The terminal flips the shared toggle

- **WHEN** the user flips the GitHub pull-requests toggle on the terminal's Settings screen
- **THEN** `github.enabled` is written to the shared application settings
- **AND** the terminal itself still renders no pull-request row

### Requirement: GitHub Connection Reuse

The system SHALL reuse an open connection to `api.github.com`, where one is idle, for the requests of a detail read, a file read or an image read, rather than opening a new TCP and TLS connection for each request. These requests are a detail read's GraphQL `POST` and its files pages, and a file or image read's compare and contents `GET`s.

A connection that has been idle for 15 seconds or more SHALL NOT be reused; the request SHALL open a new one instead.

$$\text{reused}(c) \implies \text{idle}(c) < 15\,\text{s}$$

Reuse SHALL NOT relax any part of the *GitHub Privacy and Safety* requirement:

- Every request SHALL carry the token in its own `Authorization` header, built from the token current when that request is built. A connection SHALL carry no credential, header or cookie from an earlier request to a later one.
- Unless the user has turned the proxy setting on (see the *A Proxy Is Honoured Only on Request* requirement in the `outbound-https-trust` capability), no request SHALL be sent through an ambient proxy configuration, whether it opens a new connection or reuses one.
- No request SHALL follow a redirect, whether it opens a new connection or reuses one.
- Each read SHALL still re-check the enabled flag before each of its requests. An idle pooled connection is not a request, and nothing SHALL be sent on it while the feature is disabled.

#### Scenario: A detail read's requests share one connection

- **WHEN** a detail read runs for a pull request with 120 changed files, so its query and its three files pages are sent within a few seconds of each other
- **THEN** all four requests travel over one connection to `api.github.com`
- **AND** each request carries the token in its own `Authorization` header

#### Scenario: A reused connection follows no redirect

- **WHEN** GitHub answers a files request sent on a reused connection with a redirect
- **THEN** the redirect is not followed and the token is sent nowhere else
- **AND** the read reports that pull request as unavailable

#### Scenario: An exported proxy is ignored

- **WHEN** `HTTPS_PROXY` or `ALL_PROXY` is set in SpecForge's environment, the proxy setting is off, and the poller or a detail read sends a request
- **THEN** the request goes directly to `api.github.com` and the proxy receives nothing

#### Scenario: A replaced token is sent on a reused connection

- **WHEN** the token is replaced in Settings while a connection to `api.github.com` from an earlier request is still idle in the pool, and the next request reuses it
- **THEN** that request carries the new token in its `Authorization` header and nothing of the old one

#### Scenario: A connection idle past the limit is not reused

- **WHEN** the poller sends its query 60 seconds after the previous GitHub request
- **THEN** the query opens a new connection rather than reusing the idle one

### Requirement: GitHub Pull Requests in the Workspace Tree

When the feature is enabled, the desktop application and the browser skin SHALL list every row of both lists of the GitHub snapshot, the authored rows and the review-requested rows, as pull-request rows of the workspace tree. Where a row sits, how rows are grouped and ordered, how one is opened and which one is selected are specified by the `spec-browser` capability (see its *Pull-Request Rows in the Workspace Tree*, *Workspace Row Ordering by Branch* and *Other Repositories Section* requirements). The tree SHALL be the only place these rows are listed: there SHALL be no GitHub panel, no header carrying counts of them, and no position to choose for one. Neither the `set_github_panel_position` command nor the `pull-request-panel-moved` event SHALL be served on any transport, and a `github.panelPosition` that an earlier version stored SHALL have no effect (see the *A Damaged Settings File Is Never Overwritten by Defaults* requirement in the `settings-view` capability).

The two lists SHALL NOT be rendered as sections. An authored row and a review-requested row of one repository sit in the same Repo group, placed by their branches, and are told apart by the "Review" tag. A URL listed as authored is never repeated as review-requested (see *One Constant Read-Only Query*), so a pull request has at most one GitHub row under each repository it sits under.

**The row.** A GitHub row SHALL show the pull request's title on its first line and, on its second line:

- `#` followed by the pull request's number;
- the base branch, when it is not the default branch of the repository the row is listed under (see *Pull-Request Rows in the Workspace Tree* in the `spec-browser` capability);
- a draft marker when the pull request is a draft;
- a conflict marker when the row is conflicting;
- on a review-requested row, a "Review" tag, and the author's login when GitHub reports one;
- the review cell: the counts of approvals, changes requested and pending, in that order, each a glyph set a little apart from its number. A count of zero SHALL be left out, and a row whose three counts are all zero SHALL show no review cell. A row whose review summary is absent SHALL show the "unknown" treatment, which is not the absence of a cell;
- a checks indicator when the row has a checks state, distinguishing passing, failing and pending, with the state in words in its tooltip and its accessible label;
- the number of unresolved conversations when it is non-zero;
- the updated time relative to now.

An authored row SHALL show neither the "Review" tag nor its author. The row's tooltip SHALL name GitHub and the pull request as `owner/repo#number`. The repository and the source branch SHALL NOT appear on the row's lines.

**Stale.** While the snapshot is stale the rows of both lists SHALL remain listed and operable, and SHALL be rendered de-emphasised.

**Notices.** What the snapshot has to say besides its rows SHALL be shown as provider notices beneath the tree, each naming GitHub (see the *Provider Notices Beneath the Tree* requirement in the `spec-browser` capability):

- an **unauthenticated** snapshot SHALL show one line saying that the token needs attention, with a control that opens the Integrations group of the Settings view;
- an **unavailable** snapshot SHALL show one line saying that GitHub is unavailable;
- a **stale** snapshot SHALL show one line saying that the pull requests shown are the last lists read, because GitHub could not be reached;
- a non-zero **withheld** count SHALL show one line stating how many results GitHub withheld. Its tooltip SHALL say that an organisation may require the token to be authorised for single sign-on, and that a fine-grained token sees only the one account or organisation it was created for. That line SHALL NOT be rendered as an error.

An ok snapshot whose lists are both empty and whose withheld count is zero SHALL render nothing: no row, no notice, and no line saying that there is nothing open and nothing to review. While the feature is disabled, and before its first snapshot has been read, the tree SHALL hold no GitHub row and no GitHub notice SHALL be shown.

#### Scenario: Authored and review-requested rows are both listed

- **WHEN** the snapshot holds two authored rows and one review-requested row, all into a registered repository
- **THEN** that repository's Repo group holds three GitHub pull-request rows
- **AND** no "Yours" or "To review" section is rendered

#### Scenario: A review-requested row carries the tag and its author

- **WHEN** a review-requested row's author is `ada`
- **THEN** its second line shows a "Review" tag and `ada`
- **AND** an authored row shows neither

#### Scenario: Rows render the GitHub signals

- **WHEN** a row has failing checks, is conflicting, and has two unresolved conversations
- **THEN** it shows a failing checks indicator whose tooltip says the checks are failing, a conflict marker, and the count two for conversations

#### Scenario: No checks renders no indicator

- **WHEN** a row has no checks state
- **THEN** no checks indicator is rendered for it

#### Scenario: A pull request listed as authored has one row

- **WHEN** a team the account belongs to is requested on the account's own pull request
- **THEN** the pull request has one row under its repository, without the "Review" tag

#### Scenario: Nothing open and nothing to review renders nothing

- **WHEN** the snapshot is ok, both lists are empty and nothing was withheld
- **THEN** the tree holds no GitHub row and no GitHub notice is shown
- **AND** no line states that there is nothing open and nothing to review

#### Scenario: Withheld results are a notice whose tooltip explains them

- **WHEN** the snapshot's withheld count is three
- **THEN** one notice beneath the tree states that GitHub withheld three results
- **AND** its tooltip mentions single-sign-on authorisation and what a fine-grained token sees
- **AND** no error treatment is rendered

#### Scenario: A stale snapshot is de-emphasised

- **WHEN** the snapshot is marked stale
- **THEN** the rows of both lists remain in the tree, rendered in their de-emphasised treatment
- **AND** one notice beneath the tree says that the GitHub pull requests shown are the last lists read

#### Scenario: The unauthenticated state points to Settings

- **WHEN** the snapshot is unauthenticated
- **THEN** the tree holds no GitHub row
- **AND** one notice beneath the tree says that GitHub's token needs attention, with a control that opens Settings at the Integrations group

#### Scenario: A disabled feature renders nothing

- **WHEN** the feature is disabled
- **THEN** the tree holds no GitHub row and no GitHub notice is shown
- **AND** BitBucket's rows and notices, if any, are unchanged

#### Scenario: The position command is retired

- **WHEN** `set_github_panel_position` is sent to the web transport's dispatch surface
- **THEN** it is reported as an unknown command
- **AND** no `pull-request-panel-moved` event is emitted on either transport

#### Scenario: A review count of zero is left out

- **WHEN** a row's review summary holds two approvals, no change requests and one pending reviewer
- **THEN** its review cell shows the approval count and the pending count, in that order
- **AND** it shows no count for change requests

#### Scenario: No reviews renders no review cell

- **WHEN** a row's review summary holds no approvals, no change requests and no pending reviewer
- **THEN** the row shows no review cell
- **AND** it does not show the "unknown" treatment

### Requirement: Visible Pending Checks

The graphical pull-request row and linked pull-request chip SHALL show pending checks as the pending wash, a faint fill in the theme's accent color behind the row or the chip, with no build mark (see *Build Mark* in the `spec-browser` capability), static and visible at rest; they SHALL name the state in their tooltip and accessible name. The detail header SHALL show the build mark's pending glyph, a ring around a dot in the accent, followed by the word "Pending".

#### Scenario: Checks are in progress

- **WHEN** a GitHub pull request has pending checks
- **THEN** its row carries the pending wash without hovering or waiting for motion, and line 1 ends with no build mark
- **AND** the detail header's mark reads "Pending"

### Requirement: The GitHub Refresh Interval Is a Setting

The system SHALL let a frontend set `github.refreshSecs` through a `set_github_refresh_secs` command served on both the desktop and the web transport. The command SHALL accept a whole number of seconds $$s$$ with $$60 \le s \le 86400$$, SHALL persist it to the shared application settings, and SHALL refuse any other value without writing anything. The configuration getter SHALL report the stored interval.

The interval SHALL be GitHub's alone: setting it SHALL NOT change `bitbucket.refreshSecs`, and setting BitBucket's SHALL NOT change it. The poller SHALL follow a changed interval without a restart, measuring it from its last refresh. A changed interval SHALL NOT reset or shorten a rate-limit deadline (see *GitHub Polling With Caching and Backoff*), and SHALL cause no request while the feature is disabled.

#### Scenario: A set interval is stored and followed

- **WHEN** the interval is set to 600 seconds while the feature is enabled
- **THEN** `github.refreshSecs` is persisted as 600 and the configuration getter reports 600
- **AND** the next refresh is sent 600 seconds after the previous one, without a restart

#### Scenario: An interval below the floor is refused

- **WHEN** the interval is set to 59 seconds
- **THEN** the command fails, nothing is persisted, and the stored interval remains in effect

#### Scenario: An interval above one day is refused

- **WHEN** the interval is set to 86401 seconds
- **THEN** the command fails, nothing is persisted, and the stored interval remains in effect

#### Scenario: BitBucket's interval is untouched

- **WHEN** GitHub's interval is set to 600 seconds while BitBucket's is 300
- **THEN** `bitbucket.refreshSecs` is still 300

### Requirement: An Environment Token Leaves the Credential Store Unread

While `GH_TOKEN` or `GITHUB_TOKEN` holds a non-empty value, the system SHALL NOT read the stored GitHub token, secure or legacy, to resolve a credential or to answer the configuration getter. The getter SHALL still report `environment` as the active source and SHALL take the stored source from settings metadata alone.

#### Scenario: A poll under an environment token does not touch the store

- **WHEN** `GH_TOKEN` is set and a secure entry is stored
- **THEN** a refresh authenticates with `GH_TOKEN`
- **AND** the operating-system credential store is not read

#### Scenario: The configuration getter under an environment token does not touch the store

- **WHEN** `GITHUB_TOKEN` is set and a secure entry is stored
- **THEN** the configuration reports `environment` as the active source and `secure` as the stored source
- **AND** the operating-system credential store is not read

#### Scenario: Without an environment token the store is read

- **WHEN** neither `GH_TOKEN` nor `GITHUB_TOKEN` holds a non-empty value and a secure entry is stored
- **THEN** the secure entry is read and used, as the precedence rules state

#### Scenario: Saving a token may read the entry it retires

- **WHEN** `GH_TOKEN` is set and the user saves a new token in native Settings
- **THEN** the save MAY read the secure entry it replaces, to roll back safely

### Requirement: GitHub Rows Carry Commit and Comment Signals

The poller's one constant query (*One Constant Read-Only Query*) SHALL also read, for each listed pull request, its head commit id, its commit count (the total of the commits connection the checks already read) and its total comment count (`totalCommentsCount`: conversation and review comments), adding no connection. Each row SHALL carry the three. A count GitHub does not report SHALL be absent, never zero.

#### Scenario: A push moves the head
- **WHEN** a listed pull request receives two commits between refreshes
- **THEN** its row's head commit changes and its commit count rises by two
- **AND** the refresh still sends exactly one request

### Requirement: GitHub Discovery Exclusions

Hidden GitHub destinations SHALL be excluded from both lists in *One Constant Read-Only Query* before the first-page limit. When exclusions exist the poller SHALL use authored and review-requested searches in the same request with validated exclusions in variables only. With no exclusions the authored list SHALL use the viewer connection.

#### Scenario: Exclude a destination from both searches

- **WHEN** GitHub `acme/app` and Bitbucket `other/lib` are hidden
- **THEN** both GitHub searches include `-repo:acme/app` and neither names `other/lib`
- **AND** the unfiltered viewer pull-request connection is skipped
