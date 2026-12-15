## MODIFIED Requirements

### Requirement: Credentials Are Stored Write-Only

The native desktop Settings view SHALL accept a BitBucket username (or email) and BitBucket-specific API token as one credential pair and SHALL save a newly submitted complete pair in the operating system credential store under SpecForge's BitBucket namespace. A non-empty token with an empty username SHALL be rejected without changing either store. The secure write and atomic settings update SHALL form one reported rollback-safe transaction: only the versioned secure pair identified as active by committed non-secret settings metadata is eligible, and a newly staged pair SHALL NOT become eligible until settings activates it and removes the plaintext username and token fields. Setting an empty token SHALL clear both the active secure pair and every legacy plaintext value through the same rollback-safe boundary. Any failed save, replacement or clear SHALL leave the previously resolved and stored credential state and write authority unchanged, and no operation SHALL report success while only half applied. Interrupted staging and cleanup SHALL recover as specified by *The Settings File Is Saved Atomically and in Order*. The browser transport SHALL expose no BitBucket credential setter or clearer.

Legacy settings containing a complete plaintext pair SHALL remain readable for list, detail and image reads, but that source SHALL NOT authorise a pull-request review write (see the *Current State Authorises Every Draft and Submission Boundary* requirement in the `pull-request-actions` capability). No command on any transport SHALL return either credential value. The configuration getter SHALL report only whether a complete credential is available, its active source (`environment`, `secure`, `legacy` or `none`) and its independently clearable stored source (`secure`, `legacy` or `none`), together with the enabled flag and refresh interval. Thus a complete environment override MAY be active while native Settings still reports an underlying stored pair that its clear action can remove.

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

### Requirement: Privacy and Safety

The system SHALL send the BitBucket credential only to `https://api.bitbucket.org`, and only in the `Authorization` header of:

- the requests named in *Authored Pull-Request Discovery* and *Review-Requested Pull-Request Discovery*;
- the pull-request viewer's detail and changed-file image reads (see the *BitBucket Detail Reads* and *Pull-Request Image Reads* requirements in the `pull-request-viewer` capability); and
- the bounded reads and writes required by *BitBucket Submission Is Sequential and Durably Partial* in the `pull-request-actions` capability.

A detail read SHALL send only `GET` requests, and only for a pull request listed in the current BitBucket snapshot, with its workspace, repository and id taken from that row, never from a URL or any other value the caller supplies. It SHALL request the pull request at `https://api.bitbucket.org/2.0/repositories/{workspace}/{repo}/pullrequests/{id}`, its comments and its build statuses beneath that path, and its diffstat and its diff by the links the pull request's payload names. It SHALL NOT request the diffstat or the diff when it reuses the cached detail's files, which it does only when the payload reports the cached commits and names the cached links, each naming those commits as its diff spec (see the *Detail Re-reads Reuse Unchanged Files* requirement in the `pull-request-viewer` capability). A detail read SHALL follow a link taken from a reply's payload only when the link parses as an `https` URL whose host is exactly `api.bitbucket.org`, with no user information, no explicit port, and a path under `/2.0/`. A detail read SHALL NOT follow a redirect.

A changed-file image read, which loads the two versions of one image file, SHALL send only `GET` requests, and only for a pull request listed in the current BitBucket snapshot. Its workspace and repository SHALL be taken from that row, and its commits and paths from the cached detail, never from the caller. It SHALL request:
- the merge base of the cached detail's head and base commits at `https://api.bitbucket.org/2.0/repositories/{workspace}/{repo}/merge-base/{head}..{base}`;
- each version beneath `https://api.bitbucket.org/2.0/repositories/{workspace}/{repo}/src/`, at the merge base or the head commit, for a path among the cached detail's files.

A changed-file image read SHALL follow no link taken from a payload, and SHALL NOT follow a redirect. A changed-file image read of a file whose old or new path has a `.` or `..` segment SHALL be unavailable, and SHALL send nothing, since the API host would resolve the segment to another of its paths.

A review operation SHALL send only the pull-request and comments reads needed for current authorisation, immediate pre/post-write commit checks and reconciliation, content `POST`s beneath the listed pull request's comments collection for general comments, inline comments, single-line or ranged, and replies, and, only when current capabilities permit one, the pull request's `approve` or `request-changes` `POST`. Workspace, repository and pull-request id SHALL come from the current snapshot; commits, inline path/side/line and start line, and reply target SHALL come from the currently authorised detail and frozen draft. One comment-reconciliation pass SHALL read at most ten pages of 100 comments and at most 10 MiB for any one response body; reaching either bound SHALL pause as uncertain rather than prove a marker absent. It SHALL send no merge, decline, close, branch, repository-content, task, thread-resolution, thread-reopening or unrelated-comment mutation.

The token SHALL NOT be written to logs, journals, events or diagnostic output and SHALL NOT be sent through an ambient proxy configuration unless the user has turned the proxy setting on (see the *A Proxy Is Honoured Only on Request* requirement in the `outbound-https-trust` capability). No authenticated operation above SHALL follow a redirect. All BitBucket integration activity SHALL occur only while the feature is enabled: a detail read and changed-file image read SHALL re-check the enabled flag and credential generation before every request, and a review operation SHALL additionally re-check its current listed row, trusted ids, freshly resolved credential fingerprint and stable actor against its operation stamp as the action capability requires. Each SHALL send nothing more once its applicable check fails.

Embedded description/comment images SHALL be a separate, credentialless content operation governed by the *Embedded Image Reads Are Authorised by Published Content* and *Embedded Image Transport Cannot Reach Private Networks or Carry Credentials* requirements in the `pr-content-loading` capability. That operation SHALL be allowed to contact its authorised public HTTPS source and bounded independently checked redirect targets while the provider and image preference are enabled, but SHALL never carry the BitBucket credential or borrow the authenticated transport. It SHALL not broaden any authenticated endpoint, redirect or provider budget rule.

#### Scenario: Token never logged

- **WHEN** the poller, a pull-request read or a review operation builds and sends a request
- **THEN** the token value appears in no log line, journal, event or diagnostic output

#### Scenario: Only the official endpoint

- **WHEN** the poller, an authenticated pull-request read or a review operation issues any request
- **THEN** its host is `api.bitbucket.org` and no other destination receives the credential

#### Scenario: No request while disabled

- **WHEN** the feature is disabled
- **THEN** no request is made by the poller, a detail read, a changed-file image read, an embedded-image read or a review operation, regardless of the credential source or refresh interval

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

- **WHEN** the feature is disabled while a review operation is between two requests
- **THEN** it sends no further request
- **AND** it retains its confirmed ledger and pauses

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

- **WHEN** a BitBucket review operation posts a comment, reply or available decision for pull request 7 of `acme/web`
- **THEN** the request is a `POST` beneath `https://api.bitbucket.org/2.0/repositories/acme/web/pullrequests/7`
- **AND** no request can merge, decline, close, resolve or reopen a thread, or change repository content

#### Scenario: A screenshot host receives no BitBucket authority

- **WHEN** an enabled embedded-image read fetches a supported screenshot from a public HTTPS host named in a current published PR comment
- **THEN** that host receives a credentialless request through the separate checked transport
- **AND** changed-file reads still send the credential only to `api.bitbucket.org`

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


## ADDED Requirements

### Requirement: Review-Requested Pull-Request Discovery

While enabled and authenticated, a refresh whose authored discovery succeeded SHALL also list the open pull requests on which the account is a reviewer, as the snapshot's review-requested list, when a **reviewer scan** is due. It SHALL use only HTTP GET requests, sent after every authored page, and they SHALL NOT count toward the authored paging bound of *Pull-Request List Paging*.

For each workspace that authored discovery did not skip, in workspace order, the scan SHALL request one page of `GET /2.0/repositories/{workspace}` with `sort=-updated_on`, a page length of 15 and the `fields` parameter `values.slug,values.updated_on`, and SHALL follow no `next` link. It SHALL keep each repository whose `updated_on` lies within the 30 days before the refresh, in response order, and SHALL keep at most 15 repositories across all workspaces. Once 15 are kept, it SHALL list no further workspace.

For each kept repository the scan SHALL request one page of `GET /2.0/repositories/{workspace}/{repo}/pullrequests` with `sort=-updated_on`, a page length of 50, the review `fields` parameter of *Authored Pull-Request Discovery* encoded as it is there, and the query `q` set to `state="OPEN" AND reviewers.uuid="{uuid}"` when the account has a `uuid`, otherwise `state="OPEN" AND reviewers.account_id="{account_id}"`. It SHALL follow no `next` link. Each row SHALL carry its author's display name. A pull request that the authored list also holds, compared by workspace, repository and id case-insensitively, SHALL be left out of the review-requested list. The list SHALL be ordered by `updated_on`, most recent first.

#### Scenario: Recently active repositories are scanned

- **WHEN** a scan is due, and workspace `acme` lists repositories `api` updated 2 days ago and `legacy` updated 90 days ago
- **THEN** a reviewer query is requested for `acme/api` with `q` naming `state="OPEN"` and the account's uuid among `reviewers.uuid`
- **AND** no reviewer query is requested for `acme/legacy`

#### Scenario: The scan is capped at fifteen repositories

- **WHEN** a scan is due and the first workspace lists fifteen repositories updated this week
- **THEN** fifteen reviewer queries are requested
- **AND** the repositories of the second workspace are not listed

#### Scenario: A pull request awaiting review is listed

- **WHEN** the reviewer query for `acme/api` returns open pull request 12 authored by another account
- **THEN** the snapshot's review-requested list holds pull request 12 of `acme/api` with that account's display name as its author

#### Scenario: An authored pull request is listed once

- **WHEN** a reviewer query returns a pull request that the authored list also holds
- **THEN** it is listed only in the authored list

### Requirement: Reviewer Scan Cadence

A scan SHALL be due when no scan has succeeded under the current credential since the feature was enabled, when the snapshot before the refresh was not ok, or when at least the larger of 600 seconds and the refresh interval has passed since the last successful scan. A refresh that does not scan SHALL keep the previous snapshot's review-requested rows, and their authorisation context, unchanged.

#### Scenario: A scan is not repeated within ten minutes

- **WHEN** a scan succeeded three minutes ago under the same credential and the refresh interval is 120 seconds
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
