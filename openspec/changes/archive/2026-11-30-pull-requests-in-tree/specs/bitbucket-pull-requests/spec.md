## ADDED Requirements

### Requirement: BitBucket Pull Requests in the Workspace Tree

When the feature is enabled, the desktop application and the browser skin SHALL list every row of the BitBucket snapshot as a pull-request row of the workspace tree. Where a row sits, how rows are grouped and ordered, how one is opened and which one is selected are specified by the `spec-browser` capability (see its *Pull-Request Rows in the Workspace Tree*, *Branch Groups in a Repo Group* and *Other Repositories Section* requirements). The tree SHALL be the only place these rows are listed: there SHALL be no BitBucket panel, no header carrying a count of them, and no position to choose for one. Neither the `set_bitbucket_panel_position` command nor the `pull-request-panel-moved` event SHALL be served on any transport, and a `bitbucket.panelPosition` that an earlier version stored SHALL have no effect (see the *A Damaged Settings File Is Never Overwritten by Defaults* requirement in the `settings-view` capability).

**The row.** A BitBucket row SHALL show the pull request's title on its first line and, on its second line:

- `#` followed by the pull request's id;
- the destination branch, when it is not the default branch of the repository the row is listed under (see *Pull-Request Rows in the Workspace Tree* in the `spec-browser` capability);
- a draft marker when the pull request is a draft;
- the review cell: approvals, changes requested and pending, in that order, with an "unknown" treatment when the review summary is absent;
- the open-task count when it is non-zero;
- the updated time relative to now.

The BitBucket snapshot carries no checks state, no conflict flag and no review-requested rows, so a BitBucket row SHALL show no checks indicator, no conflict marker, no "Review" tag and no author. The row's tooltip SHALL name BitBucket and the pull request as `workspace/repo#id`. The repository's full name and the source branch are named by the tree around the row, on its top-level row and its branch heading, and SHALL NOT be repeated on the row's lines.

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
- **AND** its second line shows `#7`, the destination branch `release`, a review cell reading two approvals, zero change requests and one pending, the count three for tasks, and a relative updated time

#### Scenario: An unknown review state is shown as unknown

- **WHEN** a row's review summary is absent
- **THEN** its review cell shows the "unknown" treatment rather than three zeros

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

## MODIFIED Requirements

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

Legacy settings containing a complete plaintext pair SHALL remain readable for list, detail and image reads, but that source SHALL NOT authorise a pull-request review write (see the *Current State Authorises Every Draft and Submission Boundary* requirement in the `pull-request-actions` capability). No command on any transport SHALL return either credential value. The configuration getter SHALL report only whether a complete credential is available, its active source (`environment`, `secure`, `legacy` or `none`) and its independently clearable stored source (`secure`, `legacy` or `none`), together with the enabled flag and refresh interval. Thus a complete environment override MAY be active while native Settings still reports an underlying stored pair that its clear action can remove.

Credential resolution SHALL preserve this order: a complete non-empty `BITBUCKET_USERNAME` + `BITBUCKET_API_TOKEN` environment pair, then the complete active operating-system credential-store pair named by settings, then a complete legacy plaintext pair. A partial environment pair SHALL NOT shadow either stored pair. When no source yields both values the snapshot SHALL be unauthenticated. A durable resolution for a review-action boundary SHALL recover any credential transaction and read current settings under the settings inter-process lock rather than trust this process's older in-memory secure-source metadata. Review actions SHALL accept an environment or secure-store pair only after the action capability's fingerprint, actor, snapshot, commit and decision checks succeed.

The Settings copy SHALL state that a Jira or Confluence API token is not accepted by BitBucket Cloud and where a BitBucket token is created. It SHALL name the account, workspace-membership, pull-request and other read scopes required by discovery and the pull-request viewer (see the *BitBucket Detail Reads* requirement in the `pull-request-viewer` capability). It SHALL separately name the pull-request write scope needed for comments, replies, approvals and change requests, explain that a read-only token still powers the pull-request list and viewer but not review actions, and state that current authored-only discovery exposes Comment only.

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

### Requirement: The Terminal Frontend Does Not Render the Panel

The terminal frontend SHALL expose the enabled toggle on its Settings screen (see the *Terminal Settings Screen* requirement in the `terminal-ui` capability) but SHALL NOT start the poller and SHALL NOT render pull requests: its tree holds no pull-request row, no "Other repositories" section and no provider notice. The absence is deliberate: pull requests in the terminal are a separate change. The terminal frontend SHALL load a settings file carrying a `bitbucket` block without error.

#### Scenario: The terminal loads the settings block

- **WHEN** the terminal frontend starts with a settings file containing a `bitbucket` block
- **THEN** it starts successfully and makes no request to BitBucket

#### Scenario: The terminal flips the shared toggle

- **WHEN** the user flips the BitBucket pull-requests toggle on the terminal's Settings screen
- **THEN** `bitbucket.enabled` is written to the shared application settings
- **AND** the terminal itself still renders no pull-request row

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

## REMOVED Requirements

### Requirement: Pull-Request Panel

**Reason**: The BitBucket panel is removed with its header, its count, its disclosure control and its collapsed state. The snapshot's pull requests are rows of the workspace tree, and what the panel's body said in place of rows is a notice beneath the tree.

**Migration**: Replaced by *BitBucket Pull Requests in the Workspace Tree*, which keeps what a row shows, the stale treatment, the unauthenticated and unavailable lines and the skipped workspaces. An ok snapshot with no rows now renders nothing, where the panel showed a header with a zero count and a line. The collapsed state under `specforge.pullRequestsCollapsed` is no longer read.

### Requirement: Panel Position Is a Persisted Setting

**Reason**: There is no panel to position. `bitbucket.panelPosition`, the `set_bitbucket_panel_position` command and the `pull-request-panel-moved` event are removed on every transport.

**Migration**: None is needed. A stored `panelPosition` is ignored on load and dropped on the next settings write (see the *A Damaged Settings File Is Never Overwritten by Defaults* requirement in the `settings-view` capability). Where a pull request appears is decided by the repository it belongs to and its branch (see the *Pull-Request Rows in the Workspace Tree* requirement in the `spec-browser` capability).
