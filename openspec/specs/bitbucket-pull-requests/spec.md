# bitbucket-pull-requests Specification

## Purpose

Defines opt-in BitBucket pull-request tracking for SpecForge: a background poller in the headless app layer that lists the pull requests the configured account authored across every workspace it belongs to (the `/user`, `/user/workspaces`, `/workspaces/{ws}/pullrequests/{account}` recipe, read-only, with review state folded into the list response) and, from a bounded scan of recently active repositories, those awaiting its review, credentials stored in the application settings write-only and overridable from the environment, polling with caching and backoff, a payload-less cache event announcing each new snapshot, the rows and notices the workspace tree renders from it in the desktop application and the browser skin, how a pull request is opened on each transport, the privacy posture, and the terminal frontend's deliberate toggle-only stance.

## Requirements

### Requirement: Opt-in Pull-Request Tracking

The system SHALL provide a "BitBucket pull requests" feature that is disabled by default and controlled by a persisted `bitbucket.enabled` setting. Credential resolution, polling and BitBucket's rows and notices in the workspace tree (see *BitBucket Pull Requests in the Workspace Tree*) SHALL be active only while the setting is enabled. Disabling the setting SHALL stop polling and remove those rows and notices from every frontend that renders them, without a restart.

#### Scenario: Disabled by default on first run

- **WHEN** a user opens SpecForge with no prior `bitbucket` settings block
- **THEN** the feature is off, no BitBucket pull-request row or notice is rendered, no credential is read, and no request is made to BitBucket

#### Scenario: Enabling starts tracking

- **WHEN** the user enables the setting
- **THEN** the system begins polling and lists the snapshot's pull requests in the workspace tree once a snapshot is available

#### Scenario: Disabling stops tracking

- **WHEN** the user disables the setting
- **THEN** the system stops polling, collapses the snapshot to the disabled state, and BitBucket's rows and notices disappear from the desktop and the browser skin

### Requirement: Credentials Are Stored Write-Only

The native desktop Settings view SHALL accept a BitBucket username (or email) and BitBucket-specific API token as one credential pair and SHALL save a newly submitted complete pair in the operating system credential store under SpecForge's BitBucket namespace. A non-empty token with an empty username SHALL be rejected without changing either store. The secure write and atomic settings update SHALL form one reported rollback-safe transaction: only the versioned secure pair identified as active by committed non-secret settings metadata is eligible, and a newly staged pair SHALL NOT become eligible until settings activates it and removes the plaintext username and token fields. Setting an empty token SHALL clear both the active secure pair and every legacy plaintext value through the same rollback-safe boundary. Any failed save, replacement or clear SHALL leave the previously resolved and stored credential state and write authority unchanged, and no operation SHALL report success while only half applied. Interrupted staging and cleanup SHALL recover as specified by *The Settings File Is Saved Atomically and in Order*. The browser transport SHALL expose no BitBucket credential setter or clearer.

Legacy settings containing a complete plaintext pair SHALL remain readable for list, detail and image reads, but that source SHALL NOT authorise a pull-request review write (see the *Current State Authorises Every Action* requirement in the `pull-request-actions` capability). No command on any transport SHALL return either credential value. The configuration getter SHALL report only whether a complete credential is available, its active source (`environment`, `secure`, `legacy` or `none`) and its independently clearable stored source (`secure`, `legacy` or `none`), together with the enabled flag and refresh interval. Thus a complete environment override MAY be active while native Settings still reports an underlying stored pair that its clear action can remove.

Credential resolution SHALL preserve this order: a complete non-empty `BITBUCKET_USERNAME` + `BITBUCKET_API_TOKEN` environment pair, then the complete active operating-system credential-store pair named by settings, then a complete legacy plaintext pair. A partial environment pair SHALL NOT shadow either stored pair. When no source yields both values the snapshot SHALL be unauthenticated. A durable resolution for a review-action boundary SHALL recover any credential transaction and read current settings under the settings inter-process lock rather than trust this process's older in-memory secure-source metadata. Review actions SHALL accept an environment or secure-store pair only after the action capability's fingerprint, actor, snapshot, commit and decision checks succeed.

The Settings copy SHALL state that a Jira or Confluence API token is not accepted by BitBucket Cloud and where a BitBucket token is created. It SHALL name the account, workspace-membership, pull-request and other read scopes required by discovery and the pull-request viewer (see the *BitBucket Detail Reads* requirement in the `pull-request-viewer` capability). It SHALL separately name the pull-request write scope needed for comments, replies, approvals and change requests, explain that a read-only token still powers the pull-request list and viewer but not review actions, and state that the account's own pull requests expose Comment only while pull requests awaiting its review also expose Approve and Request changes.

#### Scenario: The token is never read back

- **WHEN** a frontend requests the BitBucket configuration
- **THEN** the response reports the non-secret active and stored credential sources and whether a complete pair is available
- **AND** neither username nor token value is returned

#### Scenario: Replacing the credentials

- **WHEN** no complete BitBucket environment pair is active, and the user submits a complete pair in native Settings and the complete save transaction succeeds
- **THEN** the pair is persisted securely, every legacy plaintext field is removed, and the next refresh uses it without an application restart

#### Scenario: A failed secure save grants no new authority

- **WHEN** the user submits a pair and the operating system credential store rejects or cannot persist it
- **THEN** Settings reports the failure on the credential control
- **AND** the submitted pair is not written to application settings or used for a review action

#### Scenario: An incomplete pair changes nothing

- **WHEN** the user submits a non-empty BitBucket token with an empty username
- **THEN** Settings reports that the pair is incomplete
- **AND** neither the secure store nor settings changes

#### Scenario: A failed settings commit preserves the prior pair

- **WHEN** secure staging succeeds but removing legacy plaintext or activating the new secure pair cannot be persisted
- **THEN** Settings reports the save failure and the previous pair remains the resolved credential
- **AND** the staged pair grants no review authority

#### Scenario: A staged pair remains ineligible after interruption

- **WHEN** the process exits after securely staging a replacement pair but before settings activates it
- **THEN** the next durable resolution recovers the transaction and resolves the previously committed source
- **AND** the staged pair grants no read or review authority

#### Scenario: Clearing the token

- **WHEN** the user submits an empty token and no complete environment pair is set
- **THEN** the secure pair and legacy plaintext fields are removed
- **AND** the next refresh reports the unauthenticated state

#### Scenario: A failed clear restores both stores

- **WHEN** clearing one stored pair resource succeeds but clearing the other resource or committing settings fails
- **THEN** Settings reports the clear failure and restores the previous stored state
- **AND** the previously resolved pair and write authority remain in effect

#### Scenario: Environment variables override the stored pair

- **WHEN** `BITBUCKET_USERNAME` and `BITBUCKET_API_TOKEN` are both set to non-empty values
- **THEN** the poller authenticates with the environment pair regardless of what is securely or historically stored

#### Scenario: A partial environment does not override

- **WHEN** only one of the two environment variables is set
- **THEN** the secure pair is used when complete, otherwise the complete legacy pair is used

#### Scenario: Secure storage precedes legacy plaintext

- **WHEN** no complete environment pair is set and both a secure pair and a legacy plaintext pair exist
- **THEN** the secure pair is used
- **AND** the legacy plaintext pair cannot authorise a review write

#### Scenario: An environment override does not hide a stored pair

- **WHEN** a complete environment pair is active while a secure or legacy pair is also stored
- **THEN** the configuration reports `environment` as the active source and the applicable non-secret stored source separately
- **AND** native Settings can clear the stored pair without changing the process environment

#### Scenario: A token created as the copy says reads an opened pull request

- **WHEN** a BitBucket token is created with only the read scopes the Settings copy names, and the user opens one of the pull requests the workspace tree lists
- **THEN** the tree lists the account's authored pull requests and the opened pull request is read without an HTTP 403
- **AND** a later review mutation without the separately documented write scope is reported as a permission failure and is not retried

### Requirement: Authored Pull-Request Discovery

While enabled and authenticated, the system SHALL list the pull requests authored by the configured account across every workspace it belongs to using only HTTP GET requests: `GET /2.0/user` to resolve the account, `GET /2.0/user/workspaces` to enumerate workspaces, and `GET /2.0/workspaces/{workspace}/pullrequests/{account}` per workspace. The account identifier SHALL be the account's `uuid` when present and SHALL otherwise be its `account_id`. Private snapshot context SHALL retain both stable values that the user reply supplies, its display name and the non-secret fingerprint of the resolved credential under which the refresh ran for action fencing; it SHALL expose no fingerprint and SHALL NOT infer actor identity from the configured username. The system SHALL NOT call the removed `GET /2.0/pullrequests/{selected_user}` endpoint.

Each per-workspace request SHALL carry `state=OPEN`, `sort=-updated_on`, a page length of 50, and the `fields` partial-response parameter adding `participants` and `reviewers` to the list values, with every `+` in that parameter percent-encoded as `%2B`. The workspace listing SHALL request a page length of 100 and SHALL follow the page's `next` link while one is present, up to a fixed bound of five pages, following only links that point back at the official API. Further pages of a workspace's pull requests SHALL be requested only as the *Pull-Request List Paging* requirement states.

A workspace whose request answers HTTP 403 or 404 SHALL be skipped and named by slug in the snapshot; the remaining workspaces SHALL still be listed. Results from all workspaces SHALL be merged and ordered by `updated_on`, most recent first, as the snapshot's authored list. Every row of that list is authored by the authenticated actor, so it SHALL expose Comment as its only review decision; approval and request-changes capability SHALL come only from a row of the review-requested list (see *Review-Requested Pull-Request Discovery*) and SHALL NOT be inferred from participant fields.

#### Scenario: Pull requests are listed from every workspace

- **WHEN** the account belongs to workspaces `W1` and `W2`
- **THEN** the account is resolved via `GET /2.0/user`, the workspaces via `GET /2.0/user/workspaces`, and `GET /2.0/workspaces/{ws}/pullrequests/{account}` is requested for both with `state=OPEN`
- **AND** the snapshot contains the open pull requests authored by the account in both workspaces

#### Scenario: Stable actor identity is retained

- **WHEN** `GET /2.0/user` returns `account_id`, `uuid` and display name
- **THEN** the snapshot retains the stable ids for action fencing
- **AND** changing only the configured username does not substitute a different actor identity

#### Scenario: The review fields are requested encoded

- **WHEN** a per-workspace request URL is built
- **THEN** its `fields` parameter contains `%2Bvalues.participants` and `%2Bvalues.reviewers`
- **AND** contains no literal `+`

#### Scenario: An inaccessible workspace is skipped

- **WHEN** the request for `W2` answers HTTP 403 or 404
- **THEN** `W2` is listed among the snapshot's skipped workspaces
- **AND** the pull requests from `W1` are still present in the snapshot

#### Scenario: Results are merged newest first

- **WHEN** pull requests are returned from more than one workspace
- **THEN** the snapshot's rows are ordered by their updated time, most recent first, regardless of workspace

#### Scenario: A workspace listing spanning pages is followed

- **WHEN** `GET /2.0/user/workspaces` answers with a `next` link
- **THEN** the linked page is requested with the same credential and its workspaces are listed too
- **AND** a `next` link that does not point at the official API is not followed

#### Scenario: Only the first page is fetched

- **WHEN** a workspace has more than 50 open authored pull requests and its first page holds 50 of them
- **THEN** its 50 most recently updated are listed
- **AND** no further page is requested

#### Scenario: Authored rows do not advertise reviewer decisions

- **WHEN** an authored row's participants include reviewers who approved or requested changes, or list the authenticated account among the reviewers
- **THEN** the row still exposes Comment only to the authenticated author
- **AND** it does not infer that the author is authorised to approve or request changes

### Requirement: Review-State Summary

For each pull request the snapshot SHALL carry the repository's full name, the id, title, source and destination branch names, the web URL, the draft flag, the updated time as Unix epoch seconds, the open-task count, and a review summary of: approvals, changes requested, and pending reviewers. The author's own approval or change request SHALL NOT be counted. Pending SHALL be the number of entries in `reviewers` that have neither approved nor requested changes in `participants`. Accounts SHALL be matched by `account_id`, falling back to `uuid`. When the response carries no `participants` the review summary SHALL be absent, so an unknown review state is distinguishable from one with no activity.

#### Scenario: The author's approval is excluded

- **WHEN** a pull request's participants include the author with `approved: true` and one other participant with `approved: true`
- **THEN** the summary reports one approval

#### Scenario: Pending reviewers are counted from the reviewers list

- **WHEN** a pull request lists three reviewers, one of whom has approved and one of whom requested changes
- **THEN** the summary reports one approval, one change request, and one pending reviewer

#### Scenario: A response without participants yields no summary

- **WHEN** a pull request in the list response carries no `participants` field
- **THEN** the row's review summary is absent rather than all zeros

### Requirement: Polling With Caching and Backoff

While enabled, the system SHALL refresh on an interval governed by a persisted `bitbucket.refreshSecs` setting that defaults to 120 seconds and is floored at 60 seconds. It SHALL cache the latest snapshot, SHALL NOT keep more than one refresh in flight, SHALL honour an HTTP 429 `Retry-After` by deferring the next refresh until the hinted delay elapses (defaulting to 300 seconds when absent, and never more than one hour), and SHALL run off the UI thread. An HTTP 401 from any of the poller's requests, or an HTTP 403 from the account resources (`GET /2.0/user`, `GET /2.0/user/workspaces`), SHALL yield the unauthenticated state, because a 403 there means the token exists but lacks a read scope the recipe needs, which is corrected in Settings rather than by waiting. A transport error, a 429, or any other non-success status not covered above SHALL keep the previous rows and mark the snapshot stale; when there are no previous rows the snapshot SHALL be unavailable. A response that cannot be parsed SHALL yield the unavailable state and SHALL NOT crash or block other features. The system SHALL issue no request while disabled.

That deferral SHALL be one **deadline** that belongs to the provider, not to the poller, and that the poller shares with the pull-request viewer's detail reads (see the *Shared Backoff and Detail Budget* requirement in the `pull-request-viewer` capability). An HTTP 429 to the poller or to any detail read SHALL set it by the same rule, and the poller SHALL send nothing before it, whichever request set it. The poller SHALL NOT wait on the viewer's hourly detail budget or on the viewer's reads in flight, so a spent detail budget never stalls the list the workspace tree shows. A detail read's reply SHALL NOT change the snapshot: its 429 only sets the deadline, and its other outcomes belong to the read (see the *BitBucket Detail Reads* requirement in the `pull-request-viewer` capability).

$$\text{deadline} = \text{now} + \min\left(3600,\ \begin{cases} \text{Retry-After} & \text{if present} \\ 300 & \text{otherwise} \end{cases}\right)$$

$$\text{send}_{\text{poller}}(t) \implies \text{enabled} \;\wedge\; t \ge \text{deadline}$$

The deadline SHALL survive disabling and re-enabling the feature and saving credentials: neither event SHALL reset it. Re-enabling the feature while the deadline holds SHALL publish and announce an unavailable snapshot at once, as a 429 with no previous rows does, and the first refresh SHALL then wait out the deadline. BitBucket's notice beneath the workspace tree and any pull-request address therefore say that BitBucket is unavailable rather than loading.

#### Scenario: Periodic refresh

- **WHEN** the feature is enabled and the refresh interval elapses
- **THEN** the system issues one request chain and replaces the cached snapshot on success

#### Scenario: Rate-limit backoff

- **WHEN** one of the poller's requests answers HTTP 429 with a `Retry-After` hint
- **THEN** the previous rows are kept and marked stale
- **AND** the next refresh is deferred until the hinted delay elapses

#### Scenario: Offline keeps the last snapshot

- **WHEN** a refresh fails with a transport error and a previous snapshot exists
- **THEN** the workspace tree continues to show the previous rows, de-emphasised as stale

#### Scenario: A rejected credential is reported

- **WHEN** any of the poller's requests answers HTTP 401
- **THEN** the snapshot is unauthenticated and BitBucket's notice beneath the workspace tree prompts the user to check the credentials in Settings

#### Scenario: A token without the account scopes is reported as a credential problem

- **WHEN** `GET /2.0/user` or `GET /2.0/user/workspaces` answers HTTP 403
- **THEN** the snapshot is unauthenticated and BitBucket's notice beneath the workspace tree prompts the user to check the credentials in Settings
- **AND** the snapshot is not marked unavailable or stale

#### Scenario: Unexpected response shape

- **WHEN** the body of a reply to one of the poller's requests cannot be parsed into the expected shape
- **THEN** the snapshot is unavailable and the rest of the application is unaffected

#### Scenario: A tiny interval is floored

- **WHEN** the refresh interval is set below 60 seconds
- **THEN** refreshes occur no more often than every 60 seconds

#### Scenario: A detail read's rate limit holds the poller

- **WHEN** a detail read's request is answered HTTP 429 with `Retry-After: 900`, with the refresh interval at its 120-second default
- **THEN** the poller sends no request until 900 seconds after that reply

#### Scenario: The poller's rate limit holds the detail reads

- **WHEN** one of the poller's requests is answered HTTP 429 without a `Retry-After` header
- **THEN** for 300 seconds neither the poller nor a detail read sends a request to BitBucket

#### Scenario: A detail read's failure leaves the snapshot unchanged

- **WHEN** the snapshot is fresh, and one of a detail read's requests answers HTTP 401 or HTTP 429
- **THEN** the snapshot keeps its rows and is not marked unauthenticated or stale
- **AND** a 429 sets only the deadline, and a 401 belongs to that read alone

#### Scenario: A deadline survives switching the feature off and on

- **WHEN** the deadline is 600 seconds ahead and the user disables the feature and then enables it again
- **THEN** an unavailable snapshot is published and announced at once, and BitBucket's notice beneath the workspace tree says that it is unavailable
- **AND** the poller sends no request until the deadline passes

#### Scenario: Saving credentials keeps the deadline

- **WHEN** the deadline is 600 seconds ahead and the user saves new credentials
- **THEN** the poller sends no request until the deadline passes

### Requirement: The Snapshot Is Announced on the Cache Stream

A changed snapshot SHALL be announced by a `bitbucket-pull-requests-updated` event carrying no payload, derived from a cache-event variant so it reaches the desktop forwarder and the browser skin's event stream through the one shared envelope mapping. Frontends SHALL re-read the snapshot through `get_bitbucket_pull_requests` on receipt. An unchanged snapshot SHALL NOT be announced. The event and the getter SHALL name BitBucket, so neither is mistaken for GitHub's (see the *The GitHub Snapshot Is Announced on the Cache Stream* requirement in the `github-pull-requests` capability), and a BitBucket refresh SHALL NOT cause a frontend to re-read the GitHub snapshot. The provider-less names `pull-requests-updated` and `get_my_pull_requests` SHALL NOT be served on any transport.

#### Scenario: A refresh that changes nothing is silent

- **WHEN** a refresh yields a snapshot equal to the cached one
- **THEN** no event is emitted

#### Scenario: The browser skin receives the announcement

- **WHEN** the snapshot changes while the browser skin is connected
- **THEN** the browser skin receives `bitbucket-pull-requests-updated` over its event stream and re-reads the snapshot
- **AND** it does not re-read the GitHub snapshot

#### Scenario: The provider-less getter is retired

- **WHEN** `get_my_pull_requests` is sent to the web transport's dispatch surface
- **THEN** it is reported as an unknown command

### Requirement: Opening a Pull Request

Activating a BitBucket row of the workspace tree (see *BitBucket Pull Requests in the Workspace Tree*) SHALL open the pull request in SpecForge, the way a document opens (see the *Opening a Pull Request Like a Document* requirement in the `pull-request-viewer` capability):

- **A click, Enter or Space** SHALL show the pull request in the main window's center pane at its pull-request address, `/pr/bitbucket/<workspace>/<repo>/<id>`, adding a history entry as opening an artifact does (see the *Pull-Request Addresses* requirement in the `view-routing` capability).
- **A click held with the platform's new-window modifier** — Cmd on macOS, Ctrl elsewhere — SHALL open the pull request in its own window: a desktop window in the desktop application, a browser tab in the browser skin. A window or tab already open for that pull request SHALL be brought to the front and focused rather than a second opened. The gesture SHALL leave the launching view unchanged: it SHALL NOT alter what the center pane shows, the tree's selection or the navigation history. The modifier SHALL be selected by platform, as the reader-window gesture's is (see the *Launching a Reader Window* requirement in the `reader-window` capability): on macOS a Ctrl-click is the secondary click, and SHALL open nothing.

The address SHALL be built from the row, and only from a row whose web URL is non-empty; a row whose web URL is empty SHALL open nothing. In the desktop application a row SHALL carry no link, so the webview's own link menu cannot reload the main window at the pull request's path and lose its in-memory history. In the browser skin a row's title SHALL be a link whose target is SpecForge's own path for the pull request's address, never the provider's page, so the browser's own ways of opening or copying a link lead to the pull request in SpecForge. That link SHALL NOT be a Tab stop, the row being reached through the tree's roving focus. The row's click and its modifier click SHALL be handled as above wherever on the row they land, Space SHALL activate the row as Enter does, and activating it SHALL NOT navigate the serving page away from SpecForge.

The pull request's BitBucket web page SHALL open from the "Open on BitBucket" control in the pull-request view's header, in either presentation. In the desktop application, for a pull request listed in the current snapshot, this SHALL go through a dedicated `open_pull_request` command whose service layer accepts only a URL that is the web URL of a row in the current BitBucket snapshot or in either list of the current GitHub snapshot (see the *Opening a GitHub Pull Request* requirement in the `github-pull-requests` capability) and refuses any other value, and which hands the accepted URL to the platform opener; the frontend SHALL NOT thereby gain a general open-URL capability. In the desktop application, a pull request shown from its cached detail after it has left the snapshot SHALL open its web page through the viewer's `open_pull_request_link` instead (see the *Desktop Link Opener* requirement in the `pull-request-viewer` capability). The `open_pull_request` command SHALL be absent from the web transport's dispatch surface, consistent with the *Link Handling in the Browser Skin* requirement in the `web-ui` capability. In the browser skin the control SHALL be a link that opens the web page in a new opener-isolated tab and SHALL NOT navigate the serving page.

#### Scenario: A row opens in the desktop's browser

- **WHEN** the user activates "Open on BitBucket" in the header of a listed pull request's view in the desktop application
- **THEN** the pull request's web page opens in the system browser
- **AND** the SpecForge window does not navigate

#### Scenario: A URL outside the snapshot is refused

- **WHEN** `open_pull_request` is invoked with a URL that is not the web URL of any row in the current BitBucket or GitHub snapshot
- **THEN** the command returns an error and nothing is opened

#### Scenario: The web transport cannot open a pull request on the host

- **WHEN** `open_pull_request` is sent to the web transport's dispatch surface
- **THEN** it is reported as an unknown command and nothing is opened on the serving host

#### Scenario: A row opens a new tab in the browser skin

- **WHEN** the user clicks a row in the browser skin holding Cmd on macOS or Ctrl elsewhere
- **THEN** the pull request opens in a tab of its own, at its pull-request address
- **AND** the SpecForge page itself does not navigate
- **AND** repeating the gesture brings that tab to the front rather than opening another

#### Scenario: A click shows the pull request in the center pane

- **WHEN** an artifact is displayed and the user clicks the row of pull request 7 in the repository `acme/api`
- **THEN** the center pane shows that pull request at the address `/pr/bitbucket/acme/api/7`
- **AND** a back gesture returns the center pane to the artifact

#### Scenario: A modifier click opens the pull request's own window

- **WHEN** an artifact is displayed and the user clicks a row in the desktop application holding Cmd on macOS or Ctrl elsewhere
- **THEN** the pull request opens in its own window
- **AND** the center pane still shows the artifact, and the tree's selection and the navigation history are unchanged
- **AND** repeating the gesture brings that window to the front and focuses it rather than opening a second

#### Scenario: The secondary click opens nothing on macOS

- **WHEN** the user Ctrl-clicks a row on macOS, which is that platform's secondary click
- **THEN** no window or tab opens for the pull request
- **AND** the center pane does not change

#### Scenario: A browser-skin row links to the pull request in SpecForge

- **WHEN** a row is rendered in the browser skin
- **THEN** its title is a link whose target is the pull request's address `/pr/bitbucket/<workspace>/<repo>/<id>` on the serving origin, not its BitBucket web page
- **AND** pressing Space on the focused row shows the pull request in the center pane, as Enter does

### Requirement: Privacy and Safety

The system SHALL send the BitBucket credential only to `https://api.bitbucket.org`, and only in the `Authorization` header of:

- the requests named in *Authored Pull-Request Discovery* and *Review-Requested Pull-Request Discovery*;
- the pull-request viewer's detail, file text and changed-file image reads (see the *BitBucket Detail Reads*, *Pull-Request File Text Reads* and *Pull-Request Image Reads* requirements in the `pull-request-viewer` capability); and
- the one commit read and the one write a pull-request action sends, as set out below.

A detail read SHALL send only `GET` requests, and only for a pull request listed in the current BitBucket snapshot, with its workspace, repository and id taken from that row, never from a URL or any other value the caller supplies. It SHALL request the pull request at `https://api.bitbucket.org/2.0/repositories/{workspace}/{repo}/pullrequests/{id}`, its comments and its build statuses beneath that path, and its diffstat and its diff by the links the pull request's payload names. It SHALL NOT request the diffstat or the diff when it reuses the cached detail's files, which it does only when the payload reports the cached commits and names the cached links, each naming those commits as its diff spec (see the *Detail Re-reads Reuse Unchanged Files* requirement in the `pull-request-viewer` capability). A detail read SHALL follow a link taken from a reply's payload only when the link parses as an `https` URL whose host is exactly `api.bitbucket.org`, with no user information, no explicit port, and a path under `/2.0/`. A detail read SHALL NOT follow a redirect.

A changed-file image read, which loads the two versions of one image file, SHALL send only `GET` requests, and only for a pull request listed in the current BitBucket snapshot. Its workspace and repository SHALL be taken from that row, and its commits and paths from the cached detail, never from the caller. It SHALL request:
- the merge base of the cached detail's head and base commits at `https://api.bitbucket.org/2.0/repositories/{workspace}/{repo}/merge-base/{head}..{base}`;
- each version beneath `https://api.bitbucket.org/2.0/repositories/{workspace}/{repo}/src/`, at the merge base or the head commit, for a path among the cached detail's files.

A file text read, which loads one changed file's new version for context expansion, SHALL send exactly one `GET` beneath `https://api.bitbucket.org/2.0/repositories/{workspace}/{repo}/src/`, at the cached detail's head commit, for the new path of a file among the cached detail's files, its workspace and repository taken from the listed row. A changed-file image read or file text read SHALL follow no link taken from a payload, and SHALL NOT follow a redirect. A changed-file image read or file text read of a file whose old or new path has a `.` or `..` segment SHALL be unavailable, and SHALL send nothing, since the API host would resolve the segment to another of its paths.

A commits read SHALL send exactly one `GET`: the `links.commits` URL the cached detail's payload named, only when it passed the checks this requirement sets for payload links and its path is the listed pull request's own `…/pullrequests/{id}/commits`, with `pagelen=50` in place of any page length it names, following no `next` link and no redirect (see the *Pull-Request Commit Reads* requirement in the `pull-request-viewer` capability).

An attributes read SHALL send exactly one `GET` of `https://api.bitbucket.org/2.0/repositories/{workspace}/{repo}/src/{base}/.gitattributes`, its workspace and repository from the listed row and its commit the cached detail's base commit: the one read of a path that need not be among the cached detail's files, fixed at build time (see the *Generated Files Are Collapsed* requirement in the `pull-request-viewer` capability).

A pull-request action (see *Review Comments Post at Once*, *The Review Decision Is Its Own Action*, *Immediate Pull-Request Actions* and *Conversation Comment Actions* in the `pull-request-actions` capability) SHALL send exactly one write beneath the listed pull request's own resource: a `POST` to its comments collection for a general comment, an inline comment, single-line or ranged, or a reply; a `PUT` or `DELETE` of one of its comments; a `POST` or `DELETE` of one comment's resolution; its `approve` or `request-changes` `POST`, only when current capabilities permit one; or its `merge` or `decline` `POST`. Before a merge and before an inline comment it SHALL first send one `GET` of the pull request's own resource, to read its current commits. Workspace, repository and pull-request id SHALL come from the current snapshot; commits, inline path, side, line and start line, and a reply's or comment's target SHALL come from the currently authorised detail. It SHALL send no branch, repository-content, task or unrelated-comment mutation, and nothing after its one write.

The token SHALL NOT be written to logs, journals, events or diagnostic output and SHALL NOT be sent through an ambient proxy configuration unless the user has turned the proxy setting on (see the *A Proxy Is Honoured Only on Request* requirement in the `outbound-https-trust` capability). No authenticated operation above SHALL follow a redirect. All BitBucket integration activity SHALL occur only while the feature is enabled: a detail read, file text read and changed-file image read SHALL re-check the enabled flag and credential generation before every request, and a pull-request action SHALL additionally re-check its current listed row, trusted ids, freshly resolved credential fingerprint and stable actor against what its authorisation recorded, as the action capability requires. Each SHALL send nothing more once its applicable check fails.

Embedded description/comment images SHALL be a separate, credentialless content operation governed by the *Embedded Image Reads Are Authorised by Published Content* and *Embedded Image Transport Cannot Reach Private Networks or Carry Credentials* requirements in the `pr-content-loading` capability. That operation SHALL be allowed to contact its authorised public HTTPS source and bounded independently checked redirect targets while the provider and image preference are enabled, but SHALL never carry the BitBucket credential or borrow the authenticated transport. It SHALL not broaden any authenticated endpoint, redirect or provider budget rule.

#### Scenario: Token never logged

- **WHEN** the poller, a pull-request read or a pull-request action builds and sends a request
- **THEN** the token value appears in no log line, journal, event or diagnostic output

#### Scenario: Only the official endpoint

- **WHEN** the poller, an authenticated pull-request read or a pull-request action issues any request
- **THEN** its host is `api.bitbucket.org` and no other destination receives the credential

#### Scenario: No request while disabled

- **WHEN** the feature is disabled
- **THEN** no request is made by the poller, a detail read, a changed-file image read, a file text read, an embedded-image read or a pull-request action, regardless of the credential source or refresh interval

#### Scenario: A payload link off the API is not followed

- **WHEN** a pull request's payload names its diff link on `bitbucket.org` rather than `api.bitbucket.org`, or on `api.bitbucket.org` with user information, an explicit port, or a path outside `/2.0/`
- **THEN** the detail read does not request that link
- **AND** no other destination receives the credential

#### Scenario: A detail read follows no redirect

- **WHEN** BitBucket answers one of a detail read's requests with a redirect
- **THEN** the redirect is not followed and no other destination receives the credential
- **AND** the read reports that pull request as unavailable

#### Scenario: A reusing read sends nothing to the diff links

- **WHEN** a detail read that is not a manual refresh, under the credential generation the cached detail was stored under, has a payload that reports the cached detail's commits and names the cached `links.diff` and `links.diffstat`, each naming those commits as BitBucket writes them (`…:{source}%0D{destination}`, compared case-insensitively)
- **THEN** no request is sent to either link
- **AND** every request the read does send is a `GET` to `api.bitbucket.org` beneath the pull request's path

#### Scenario: A pull request outside the snapshot is not read

- **WHEN** `get_pull_request_detail` is invoked for a BitBucket pull request that matches no row of the current BitBucket snapshot
- **THEN** no request is sent to BitBucket

#### Scenario: A pull request outside the snapshot is not reviewed

- **WHEN** a review command names a BitBucket pull request that matches no row of the current BitBucket snapshot
- **THEN** no request is sent to BitBucket

#### Scenario: Disabling stops a detail read between requests

- **WHEN** the feature is disabled while a detail read is between two of its requests
- **THEN** the read sends no further request
- **AND** its result is neither cached nor returned

#### Scenario: Disabling stops a review operation between requests
- **WHEN** the feature is disabled between an action's authorisation and its request, or between its commit read and its write
- **THEN** it sends no further request
- **AND** nothing is sent again later by itself

#### Scenario: An image read stays on the API host

- **WHEN** a changed-file image read loads `icons/app.png` of pull request 7 of `acme/web`, which the BitBucket snapshot lists
- **THEN** each of its requests is a `GET` of `https://api.bitbucket.org/2.0/repositories/acme/web/merge-base/…` naming the cached head and base commits, or of `https://api.bitbucket.org/2.0/repositories/acme/web/src/…/icons/app.png` at the merge base or the head commit
- **AND** no other destination receives the credential

#### Scenario: A path that would leave its commit is not read

- **WHEN** a changed-file image read is asked for a file that the cached detail lists at `img/../../user`
- **THEN** the read is unavailable and no request is sent

#### Scenario: An image read follows no redirect

- **WHEN** BitBucket answers a changed-file image read's `src` request with a redirect
- **THEN** the redirect is not followed and no other destination receives the credential
- **AND** the read reports the file as redirected

#### Scenario: Review mutations stay under the listed pull request
- **WHEN** a BitBucket pull-request action posts a comment, reply or available decision, or merges or declines, for pull request 7 of `acme/web`
- **THEN** every request it sends is beneath `https://api.bitbucket.org/2.0/repositories/acme/web/pullrequests/7`
- **AND** no request can change repository content or a comment the action does not name

#### Scenario: A screenshot host receives no BitBucket authority

- **WHEN** an enabled embedded-image read fetches a supported screenshot from a public HTTPS host named in a current published PR comment
- **THEN** that host receives a credentialless request through the separate checked transport
- **AND** changed-file reads still send the credential only to `api.bitbucket.org`

#### Scenario: A file text read sends one src GET
- **WHEN** the reader expands context in `web/app.ts` of a listed BitBucket pull request for the first time
- **THEN** exactly one GET of `src/{head}/web/app.ts` is sent, and no merge base is read

#### Scenario: A commits read follows only a checked payload link
- **WHEN** a pull request's payload names a `links.commits` on a host other than `api.bitbucket.org`
- **THEN** the commits read is unavailable and sends nothing

### Requirement: The Terminal Frontend Does Not Render the Panel

The terminal frontend SHALL expose the enabled toggle on its Settings screen (see the *Terminal Settings Screen* requirement in the `terminal-ui` capability) but SHALL NOT start the poller and SHALL NOT render pull requests: its tree holds no pull-request row, no "Other repositories" section and no provider notice. The absence is deliberate: pull requests in the terminal are a separate change. The terminal frontend SHALL load a settings file carrying a `bitbucket` block without error.

#### Scenario: The terminal loads the settings block

- **WHEN** the terminal frontend starts with a settings file containing a `bitbucket` block
- **THEN** it starts successfully and makes no request to BitBucket

#### Scenario: The terminal flips the shared toggle

- **WHEN** the user flips the BitBucket pull-requests toggle on the terminal's Settings screen
- **THEN** `bitbucket.enabled` is written to the shared application settings
- **AND** the terminal itself still renders no pull-request row

### Requirement: Connection Reuse

The system SHALL reuse an open connection to `api.bitbucket.org`, where one is idle, rather than opening a new TCP and TLS connection for each request. This applies to the requests of one poll cycle, where the poller's account, workspace and pull-request listings follow one another, and to the requests of a detail read or an image read.

A connection that has been idle for 15 seconds or more SHALL NOT be reused; the request SHALL open a new one instead.

$$\text{reused}(c) \implies \text{idle}(c) < 15\,\text{s}$$

Reuse SHALL NOT relax any part of the *Privacy and Safety* requirement:

- Every request SHALL carry the credential in its own `Authorization` header, built from the credentials current when that request is built. A connection SHALL carry no credential, header or cookie from an earlier request to a later one.
- Unless the user has turned the proxy setting on (see the *A Proxy Is Honoured Only on Request* requirement in the `outbound-https-trust` capability), no request SHALL be sent through an ambient proxy configuration, whether it opens a new connection or reuses one.
- A detail read's and an image read's requests SHALL follow no redirect, whether they open a new connection or reuse one.
- Each read SHALL still re-check the enabled flag before each of its requests. An idle pooled connection is not a request, and nothing SHALL be sent on it while the feature is disabled.

#### Scenario: A poll cycle's requests share one connection

- **WHEN** the poller refreshes an account with two workspaces, sending its user, workspace-listing and two pull-request listing requests one after another
- **THEN** all four requests travel over one connection to `api.bitbucket.org`
- **AND** each request carries the credential in its own `Authorization` header

#### Scenario: A detail read's requests share one connection

- **WHEN** a detail read sends its pull-request, comments, statuses, diffstat and diff requests one after another
- **THEN** they travel over one connection to `api.bitbucket.org`
- **AND** each request carries the credential in its own `Authorization` header

#### Scenario: A reused connection follows no redirect for a detail read

- **WHEN** BitBucket answers a detail read's request sent on a reused connection with a redirect
- **THEN** the redirect is not followed and no other destination receives the credential
- **AND** the read reports that pull request as unavailable

#### Scenario: An exported proxy is ignored

- **WHEN** `HTTPS_PROXY` or `ALL_PROXY` is set in SpecForge's environment, the proxy setting is off, and the poller, a detail read or an image read sends a request
- **THEN** the request goes directly to `api.bitbucket.org` and the proxy receives nothing

#### Scenario: A connection idle past the limit is not reused

- **WHEN** the poller starts its next cycle 60 seconds after the previous cycle's last request
- **THEN** the cycle's first request opens a new connection rather than reusing the idle one

#### Scenario: Replaced credentials are sent on a reused connection

- **WHEN** the credentials are replaced in Settings while a connection to `api.bitbucket.org` from an earlier request is still idle in the pool, and the next request reuses it
- **THEN** that request carries the new credentials in its `Authorization` header and nothing of the old ones

### Requirement: Unavailable and Stale Snapshots Carry a Reason

When a refresh leaves the snapshot unavailable or stale, the snapshot SHALL carry the reason, taken from this closed set:

- `certificateUntrusted`: the server's certificate chain was rejected (unknown issuer, bad signature, wrong name, expired or not yet valid);
- `tls`: any other TLS failure;
- `dns`: the host name did not resolve;
- `connect`: the connection was refused, reset or unreachable;
- `timeout`: the request exceeded its deadline;
- `httpStatus`, with the status code: a non-success reply that the *Polling With Caching and Backoff* requirement does not map to the unauthenticated state or to a rate limit;
- `unexpectedResponse`: a reply whose body could not be parsed;
- `rateLimited`: an HTTP 429, or the shared deadline holding the poller.

An ok, unauthenticated or disabled snapshot SHALL carry no reason. The reason SHALL be part of the snapshot's identity for the *A refresh that changes nothing is silent* rule, so a change of reason is announced. The reason SHALL carry no text taken from a reply, an error message or a request.

When the snapshot is unavailable, BitBucket's unavailable notice beneath the workspace tree (see *BitBucket Pull Requests in the Workspace Tree*) SHALL state the reason in words. For `certificateUntrusted`, it SHALL say that this machine does not trust the server's certificate and point to the system trust store or `SSL_CERT_FILE`. A stale snapshot's notice SHALL say that the last list is shown and SHALL state the reason in words, in the line itself or in its tooltip. An unavailable snapshot without a reason SHALL say only that BitBucket is unavailable.

#### Scenario: An untrusted certificate is named

- **WHEN** a refresh with no previous rows fails because the server's certificate chain is not trusted
- **THEN** the snapshot is unavailable with reason `certificateUntrusted`
- **AND** BitBucket's unavailable notice beneath the workspace tree says this machine does not trust the server's certificate

#### Scenario: A server error carries its status

- **WHEN** a refresh with no previous rows is answered HTTP 503 by `GET /2.0/user`
- **THEN** the snapshot is unavailable with reason `httpStatus` and status 503

#### Scenario: A stale snapshot keeps its rows and gains a reason

- **WHEN** a refresh times out while a previous ok snapshot with rows exists
- **THEN** the rows are kept and marked stale, with reason `timeout`
- **AND** the stale notice beneath the workspace tree states the reason, in its line or its tooltip, without hiding the rows

#### Scenario: A changed reason is announced

- **WHEN** the snapshot is unavailable with reason `dns` and the next refresh fails with `certificateUntrusted`
- **THEN** a `bitbucket-pull-requests-updated` event is emitted

#### Scenario: Recovery clears the reason

- **WHEN** a refresh succeeds after an unavailable snapshot
- **THEN** the snapshot is ok and carries no reason

### Requirement: Failures Are Reported on Standard Error

`specforge-serve` and the desktop application SHALL write one line to standard error when the poller's failure reason changes, including when the first failure occurs, and one line when a refresh succeeds after a failure. A refresh that fails with the same reason as the previous one SHALL write nothing. A failed detail read SHALL write one line. The terminal frontend SHALL write none of these lines.

A refresh that a reply leaves unauthenticated, an HTTP 401 or an HTTP 403 on an account request, SHALL count as a failure whose reason is that status, and SHALL be reported by the same rule, although its snapshot carries no reason. A refresh that is unauthenticated because no credential is configured SHALL write nothing.

When a refresh skips a workspace because its pull-request listing answered HTTP 403 or 404, the poller SHALL write one line per distinct status, naming the request and saying that a workspace was skipped. It SHALL write these lines when the set of statuses differs from the set of the last refresh that succeeded, and SHALL write nothing while the set stays the same or becomes empty.

Each line SHALL name the provider, the HTTP method, the request's path as a template (with `{workspace}`, `{repo}`, `{user}` and `{id}` in place of the values), the reason, and, for a transport failure, the TLS or I/O error's own message or the status a proxy refused the tunnel with. A line SHALL NOT contain the token, any header, any reply body, a query string, or a concrete workspace, repository, user or pull-request identifier. This requirement leaves the *Privacy and Safety* requirement intact.

#### Scenario: The first failure is reported once

- **WHEN** three consecutive refreshes fail because the certificate chain is not trusted
- **THEN** standard error receives one line naming `GET /2.0/user`, the reason "certificate not trusted" and the TLS error's message
- **AND** the second and third refreshes write nothing

#### Scenario: Recovery is reported

- **WHEN** a refresh succeeds after a reported failure
- **THEN** standard error receives one line saying BitBucket has recovered

#### Scenario: A line carries no identifiers or secrets

- **WHEN** the pull-request listing for workspace `acme` fails with HTTP 500
- **THEN** the line names `GET /2.0/workspaces/{workspace}/pullrequests/{user}` and status 500
- **AND** it contains neither `acme`, the username, the token, nor any reply text

#### Scenario: A failed detail read is reported

- **WHEN** a detail read's request for pull request 7 of `acme/web` fails with a timeout
- **THEN** standard error receives one line naming `GET /2.0/repositories/{workspace}/{repo}/pullrequests/{id}` and the reason "timeout"

#### Scenario: A rejected credential is reported

- **WHEN** three consecutive refreshes are answered HTTP 401 on the account request
- **THEN** standard error receives one line naming `GET /2.0/user` and status 401
- **AND** the snapshot is unauthenticated and carries no reason

#### Scenario: A blocked account request is reported

- **WHEN** a web filter answers the workspaces request with HTTP 403
- **THEN** standard error receives one line naming `GET /2.0/user/workspaces` and status 403

#### Scenario: A missing credential is silent

- **WHEN** the feature is enabled and no credential is configured
- **THEN** standard error receives no line

#### Scenario: A skipped workspace is reported once

- **WHEN** the listing for workspace `acme` answers HTTP 403 on three consecutive refreshes that otherwise succeed
- **THEN** standard error receives one line naming `GET /2.0/workspaces/{workspace}/pullrequests/{user}`, status 403 and that a workspace was skipped
- **AND** the line does not contain `acme`
- **AND** the second and third refreshes write nothing

### Requirement: BitBucket Pull Requests in the Workspace Tree

When the feature is enabled, the desktop application and the browser skin SHALL list every row of the BitBucket snapshot as a pull-request row of the workspace tree. Where a row sits, how rows are grouped and ordered, how one is opened and which one is selected are specified by the `spec-browser` capability (see its *Pull-Request Rows in the Workspace Tree*, *Workspace Row Ordering by Branch* and *Other Repositories Section* requirements). The tree SHALL be the only place these rows are listed: there SHALL be no BitBucket panel, no header carrying a count of them, and no position to choose for one. Neither the `set_bitbucket_panel_position` command nor the `pull-request-panel-moved` event SHALL be served on any transport, and a `bitbucket.panelPosition` that an earlier version stored SHALL have no effect (see the *A Damaged Settings File Is Never Overwritten by Defaults* requirement in the `settings-view` capability).

**The row.** A BitBucket row SHALL show the pull request's title on its first line and, on its second line:

- `#` followed by the pull request's id;
- the destination branch, when it is not the default branch of the repository the row is listed under (see *Pull-Request Rows in the Workspace Tree* in the `spec-browser` capability);
- a draft marker when the pull request is a draft;
- the review cell: the counts of approvals, changes requested and pending, in that order, each a glyph set a little apart from its number. A count of zero SHALL be left out, and a row whose three counts are all zero SHALL show no review cell. A row whose review summary is absent SHALL show the "unknown" treatment, which is not the absence of a cell;
- the open-task count when it is non-zero;
- the updated time relative to now.

The BitBucket snapshot carries no checks state and no conflict flag, so a BitBucket row SHALL show no checks indicator and no conflict marker. A row of the review-requested list SHALL show the "Review" tag and its author's display name, as a GitHub row awaiting the viewer's review does; a row of the authored list SHALL show neither. The row's tooltip SHALL name BitBucket and the pull request as `workspace/repo#id`. The repository and the source branch SHALL NOT appear on the row's lines.

**Stale.** While the snapshot is stale its rows SHALL remain listed and operable, and SHALL be rendered de-emphasised.

**Notices.** What the snapshot has to say besides its rows SHALL be shown as provider notices beneath the tree, each naming BitBucket (see the *Provider Notices Beneath the Tree* requirement in the `spec-browser` capability):

- an **unauthenticated** snapshot SHALL show one line saying that the credentials need attention, with a control that opens the Integrations group of the Settings view;
- an **unavailable** snapshot SHALL show one line saying that BitBucket is unavailable, stating the reason in words when the snapshot carries one (see *Unavailable and Stale Snapshots Carry a Reason*);
- a **stale** snapshot SHALL show one line saying that the pull requests shown are the last list read, and why;
- **skipped workspaces** SHALL show one line stating how many workspaces were skipped, whose tooltip names them by slug. That line SHALL NOT be rendered as an error.

An ok snapshot that holds no rows SHALL render nothing: no row, no notice, and no line saying that there are no open pull requests. While the feature is disabled, and before its first snapshot has been read, the tree SHALL hold no BitBucket row and no BitBucket notice SHALL be shown.

#### Scenario: Rows render the summary

- **WHEN** the snapshot is ok and holds pull request 7 into `release`, listed under a registered repository whose default branch is `main`, with two approvals, no change requests, one pending reviewer and three open tasks
- **THEN** its row shows the title on its first line
- **AND** its second line shows `#7`, the destination branch `release`, a review cell reading two approvals and one pending, with no count for change requests, the count three for tasks, and a relative updated time

#### Scenario: A review-requested row carries the Review tag

- **WHEN** the snapshot's review-requested list holds pull request 12, authored by Dana Reyes
- **THEN** its row shows the "Review" tag and `Dana Reyes` on its second line
- **AND** an authored row of the same snapshot shows neither

#### Scenario: An unknown review state is shown as unknown

- **WHEN** a row's review summary is absent
- **THEN** its review cell shows the "unknown" treatment rather than no cell

#### Scenario: A stale snapshot is de-emphasised

- **WHEN** the snapshot is marked stale
- **THEN** its rows remain in the tree, rendered in their de-emphasised treatment
- **AND** one notice beneath the tree says that the BitBucket pull requests shown are the last list read, and why

#### Scenario: The unauthenticated state points to Settings

- **WHEN** the snapshot is unauthenticated
- **THEN** the tree holds no BitBucket row
- **AND** one notice beneath the tree says that BitBucket's credentials need attention, with a control that opens Settings at the Integrations group

#### Scenario: No open pull requests renders nothing

- **WHEN** the snapshot is ok and holds no rows
- **THEN** the tree holds no BitBucket row and no BitBucket notice is shown
- **AND** no line states that there are no open pull requests

#### Scenario: Skipped workspaces are a notice, not an error

- **WHEN** the snapshot names the skipped workspaces `w2` and `w3`
- **THEN** one notice beneath the tree states that BitBucket skipped two workspaces, and its tooltip names `w2` and `w3`
- **AND** the notice carries no error treatment, and the rows from the other workspaces are listed

#### Scenario: A disabled feature renders nothing

- **WHEN** the feature is disabled
- **THEN** the tree holds no BitBucket row and no BitBucket notice is shown

#### Scenario: The position command is retired

- **WHEN** `set_bitbucket_panel_position` is sent to the web transport's dispatch surface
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

### Requirement: The BitBucket Refresh Interval Is a Setting

The system SHALL let a frontend set `bitbucket.refreshSecs` through a `set_bitbucket_refresh_secs` command served on both the desktop and the web transport. The command SHALL accept a whole number of seconds $$s$$ with $$60 \le s \le 86400$$, SHALL persist it to the shared application settings, and SHALL refuse any other value without writing anything. The configuration getter SHALL report the stored interval.

The interval SHALL be BitBucket's alone: setting it SHALL NOT change `github.refreshSecs`, and setting GitHub's SHALL NOT change it. The poller SHALL follow a changed interval without a restart, measuring it from its last refresh. A changed interval SHALL NOT reset or shorten the rate-limit deadline (see *Polling With Caching and Backoff*), and SHALL cause no request while the feature is disabled.

#### Scenario: A set interval is stored and followed

- **WHEN** the interval is set to 300 seconds while the feature is enabled
- **THEN** `bitbucket.refreshSecs` is persisted as 300 and the configuration getter reports 300
- **AND** the next refresh is sent 300 seconds after the previous one, without a restart

#### Scenario: An interval below the floor is refused

- **WHEN** the interval is set to 59 seconds
- **THEN** the command fails, nothing is persisted, and the stored interval remains in effect

#### Scenario: An interval above one day is refused

- **WHEN** the interval is set to 86401 seconds
- **THEN** the command fails, nothing is persisted, and the stored interval remains in effect

#### Scenario: GitHub's interval is untouched

- **WHEN** BitBucket's interval is set to 300 seconds while GitHub's is 120
- **THEN** `github.refreshSecs` is still 120

### Requirement: Pull-Request List Paging

After every workspace's first page, the system SHALL follow each workspace's `next` link in turn, up to 50 rows or five pages, only to official API links, with the review `fields` set again. A further page SHALL be sent only while the refresh has sent fewer than 9 requests, the count the detail budget assumes. A failed further page SHALL end that workspace's paging and keep its rows; a 429 SHALL end all paging for the refresh.

#### Scenario: A pull-request list paged at BitBucket's default is followed

- **WHEN** the account belongs to one workspace with 23 open authored pull requests and BitBucket answers ten to a page with a `next` link on the official API
- **THEN** the second and third pages are requested, each with the encoded review `fields` parameter
- **AND** all 23 pull requests are listed

#### Scenario: Further pages stop at 50 rows or five pages

- **WHEN** a workspace's pages keep answering with a `next` link
- **THEN** no further page is requested once the workspace has 50 rows or five pages have been requested for it

#### Scenario: Further pages stay within the documented request count

- **WHEN** the account belongs to six workspaces whose first pages each answer ten rows and a `next` link
- **THEN** the refresh sends nine requests in all: the account, the workspace listing, six first pages and one further page of the first workspace

#### Scenario: A further page off the official API is not followed

- **WHEN** a workspace's pull-request page answers with a `next` link that does not point at the official API
- **THEN** it is not requested
- **AND** the rows of the pages already read are listed

#### Scenario: A failed further page keeps the rows already listed

- **WHEN** a further page answers with a transport error, an HTTP error status or a body that cannot be parsed
- **THEN** the refresh succeeds with that workspace's rows from its earlier pages
- **AND** no later page of that workspace is requested

#### Scenario: Further pages come after every first page

- **WHEN** the account belongs to workspaces `W1` and `W2` and `W1`'s first page answers with a `next` link
- **THEN** `W2`'s first page is requested before `W1`'s second page

### Requirement: An Environment Pair Leaves the Credential Store Unread

While both `BITBUCKET_USERNAME` and `BITBUCKET_API_TOKEN` hold non-empty values, the system SHALL NOT read the stored BitBucket pair, secure or legacy, to resolve a credential or to answer the configuration getter. The getter SHALL still report `environment` as the active source and SHALL take the stored source from settings metadata alone.

#### Scenario: A poll under an environment pair does not touch the store

- **WHEN** both environment variables are set and a secure pair is stored
- **THEN** a refresh authenticates with the environment pair
- **AND** the operating-system credential store is not read

#### Scenario: The configuration getter under an environment pair does not touch the store

- **WHEN** both environment variables are set and a secure pair is stored
- **THEN** the configuration reports `environment` as the active source and `secure` as the stored source
- **AND** the operating-system credential store is not read

#### Scenario: A partial environment pair still reads the store

- **WHEN** only `BITBUCKET_API_TOKEN` is set and a secure pair is stored
- **THEN** the secure pair is read and used

#### Scenario: Saving a pair may read the entries it retires

- **WHEN** both environment variables are set and the user saves a new pair in native Settings
- **THEN** the save MAY read the secure entries it replaces, to roll back safely

### Requirement: Review-Requested Pull-Request Discovery

While enabled and authenticated, a refresh whose authored discovery succeeded SHALL also list the open pull requests on which the account is a reviewer, as the snapshot's review-requested list, when a **reviewer scan** is due. It SHALL use only HTTP GET requests, sent after every authored page, and they SHALL NOT count toward the authored paging bound of *Pull-Request List Paging*.

The scan SHALL first keep the **registered repositories**: the `workspace/repo` each remote of a registered repository names, when the remote's host is BitBucket's or it is an SSH remote on a host SpecForge does not recognise (the identity agreement of the *Matching a Pull Request to a Worktree* requirement in the `pull-request-worktree-links` capability). It SHALL keep one only when its workspace, compared case-insensitively, is a workspace that authored discovery did not skip and the repository is not hidden, in registry order and once each, whatever the repository's last update and without listing it. It SHALL read those remotes locally and send nothing to learn them.

Then, for each workspace that authored discovery did not skip, in workspace order, while fewer than 40 repositories are kept, the scan SHALL request `GET /2.0/repositories/{workspace}` with `sort=-updated_on`, a page length of 40 and the `fields` parameter `values.slug,values.updated_on,next`. It SHALL keep each repository whose `updated_on` lies within the 30 days before the refresh, in response order and once each, leaving out a repository already kept as registered, and SHALL keep at most 40 repositories across all workspaces, the registered ones included. It SHALL follow a page's `next` link, when it points back at the API root, only while every repository on that page lies within the 30 days and fewer than 40 are kept. Once 40 are kept, it SHALL request no further page and list no further workspace.

For each kept repository the scan SHALL request `GET /2.0/repositories/{workspace}/{repo}/pullrequests` with `page=1`, `sort=-updated_on`, a page length of 50, the review `fields` parameter of *Authored Pull-Request Discovery* encoded as it is there, and the query `q` set to `state="OPEN" AND reviewers.uuid="{uuid}"` when the account has a `uuid`, otherwise `state="OPEN" AND reviewers.account_id="{account_id}"`. While a page names a `next` link that points back at the API root, the scan SHALL request the next page number with the same parameters, up to five pages a repository; it SHALL NOT request the link itself. A pull request a later page repeats SHALL be listed once. Each row SHALL carry its author's display name. A pull request that the authored list also holds, compared by workspace, repository and id case-insensitively, SHALL be left out of the review-requested list. The list SHALL be ordered by `updated_on`, most recent first.

A first page SHALL never be held back. Pages past the first, of repository listings and of reviewer queries together, SHALL number at most eight a scan, taken in request order, so a scan sends at most the listed workspaces, plus 40, plus eight requests.

#### Scenario: Recently active repositories are scanned

- **WHEN** a scan is due, and workspace `acme` lists repositories `api` updated 2 days ago and `legacy` updated 90 days ago
- **THEN** a reviewer query is requested for `acme/api` with `q` naming `state="OPEN"` and the account's uuid among `reviewers.uuid`
- **AND** no reviewer query is requested for `acme/legacy`

#### Scenario: The scan is capped at forty repositories

- **WHEN** a scan is due and the first workspace lists forty repositories updated this week and names a next page
- **THEN** forty reviewer queries are requested
- **AND** the next page is not requested
- **AND** the repositories of the second workspace are not listed

#### Scenario: A pull request awaiting review is listed

- **WHEN** the reviewer query for `acme/api` returns open pull request 12 authored by another account
- **THEN** the snapshot's review-requested list holds pull request 12 of `acme/api` with that account's display name as its author

#### Scenario: An authored pull request is listed once

- **WHEN** a reviewer query returns a pull request that the authored list also holds
- **THEN** it is listed only in the authored list

#### Scenario: A repository listing in short pages is followed

- **WHEN** a workspace's first repository page holds two repositories updated this week and names a next page, which holds one updated this week and one updated 90 days ago
- **THEN** both pages are requested and three reviewer queries are sent
- **AND** no third repository page is requested

#### Scenario: A reviewer query in two pages lists both

- **WHEN** the reviewer query for `acme/api` returns pull request 12 and names a next page
- **THEN** the same query is requested with `page=2`
- **AND** the review-requested list holds the pull requests of both pages

#### Scenario: Extra pages are bounded

- **WHEN** three kept repositories each answer every reviewer page with a next link
- **THEN** the first two are read to five pages each and the third to its first page only

#### Scenario: A registered repository is scanned whatever its activity

- **WHEN** a scan is due, a registered workspace has the remote `git@bitbucket.org:acme/teller.git`, and workspace `acme` lists forty repositories updated more recently than `teller`
- **THEN** a reviewer query is requested for `acme/teller` before any other repository's
- **AND** forty reviewer queries are requested in all

#### Scenario: A registered repository outside the account's workspaces is not queried

- **WHEN** a registered workspace's remote names `other/app` and authored discovery listed only workspace `acme`
- **THEN** no request names `other/app`

#### Scenario: A hidden registered repository is not queried

- **WHEN** a registered workspace's remote names `acme/secret` and `acme/secret` is hidden
- **THEN** no reviewer query is requested for `acme/secret`

#### Scenario: A registered repository the listing repeats is queried once

- **WHEN** a registered workspace's remote names `acme/teller` and workspace `acme` also lists `teller` as updated this week
- **THEN** one reviewer query is requested for `acme/teller`

### Requirement: Reviewer Scan Cadence

A scan SHALL be due when no scan has succeeded under the current credential since the feature was enabled, when the snapshot before the refresh was not ok, or when at least the larger of 1,200 seconds and the refresh interval has passed since the last successful scan. A refresh that does not scan SHALL keep the previous snapshot's review-requested rows, and their authorisation context, unchanged.

#### Scenario: A scan is not repeated within twenty minutes

- **WHEN** a scan succeeded fifteen minutes ago under the same credential and the refresh interval is 120 seconds
- **THEN** the refresh sends no repository listing and no reviewer query
- **AND** the snapshot keeps the previous review-requested rows

#### Scenario: A new credential scans at once

- **WHEN** the credential changes and the next refresh succeeds
- **THEN** that refresh sends a scan, and keeps no review-requested row read under the earlier credential

### Requirement: Reviewer Scan Failures

A repository listing or reviewer query answering HTTP 403 or 404 SHALL skip that workspace's repositories or that repository, without naming it in the snapshot. Any other failure of the scan SHALL end the scan, keep the previous scan's rows, and leave the scan due for the next refresh; it SHALL NOT change the snapshot's status, staleness or reason. A 429 SHALL also set the provider deadline as *Polling With Caching and Backoff* states. A scan failure SHALL write one standard-error line, naming the failed request by its path template (`/2.0/repositories/{workspace}` or `/2.0/repositories/{workspace}/{repo}/pullrequests`), when its reason differs from the previous scan's, and nothing while it stays the same.

#### Scenario: A failed scan keeps the authored list fresh

- **WHEN** a reviewer query answers HTTP 500 during a refresh whose authored discovery succeeded
- **THEN** the snapshot is ok, not stale, with the new authored rows and the previous scan's review-requested rows
- **AND** the next refresh scans again

#### Scenario: An unreadable repository is skipped silently

- **WHEN** the reviewer query for one repository answers HTTP 403
- **THEN** the remaining repositories are still queried
- **AND** the snapshot names no skipped repository

### Requirement: Review-Requested Rows Carry Their Author's Identity

The private snapshot context SHALL keep, for each review-requested row, its author's `uuid` and `account_id`. A review-requested row SHALL be trusted as review-requested, with the author's id of the kind the actor's request identifier is (`uuid` when the account has one, otherwise `account_id`) as its author; a row without that id SHALL be trusted with no author, which exposes Comment only.

#### Scenario: A review-requested row authorises decisions

- **WHEN** a fresh snapshot lists pull request 12 of `acme/api` as review-requested, authored by an account whose uuid differs from the actor's
- **THEN** its authorisation context trusts it as review-requested, with that uuid as its author

### Requirement: BitBucket Rows Carry Commit and Comment Signals

Each BitBucket row SHALL carry its pull request's head commit, from the listing's `source.commit.hash`, and its comment count, from the listing's `comment_count`, both read from the replies discovery already receives, with no new request and no change to the requested fields beyond what the listing returns by default. A value the listing does not carry SHALL be absent, never zero. BitBucket rows SHALL carry no commit count.

#### Scenario: A reply raises the count
- **WHEN** someone replies in a thread of a listed BitBucket pull request between refreshes
- **THEN** its row's comment count rises by one and no further request is sent

### Requirement: BitBucket Discovery Exclusions

Every authored page and reviewer repository listing SHALL request exclusion of hidden BitBucket destinations in its workspace. An authored page's exclusion filter SHALL also restrict the page to open pull requests, because BitBucket ignores the `state` parameter once a query filter is present. A reviewer scan SHALL skip hidden slugs before counting candidates or requesting their pull requests, even if returned despite the filter.

#### Scenario: A workspace has hidden destinations

- **WHEN** `acme/app` is hidden and an authored next link drops the query filter
- **THEN** the first and following pages both exclude `acme/app` and other workspaces retain their own filters

#### Scenario: An exclusion filter keeps merged and declined pull requests out

- **WHEN** `acme/app` is hidden and the account has merged and declined pull requests in `acme`
- **THEN** every authored page's query filter names the open state, and no merged or declined pull request is requested or listed

#### Scenario: A repository page includes a hidden slug

- **WHEN** a filtered repository listing returns hidden `app` and visible `api`
- **THEN** only `api` is eligible for a reviewer request
