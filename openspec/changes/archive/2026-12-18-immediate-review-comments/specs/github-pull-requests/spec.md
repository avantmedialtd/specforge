## MODIFIED Requirements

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
