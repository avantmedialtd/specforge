## MODIFIED Requirements

### Requirement: Privacy and Safety

The system SHALL send the BitBucket credential only to `https://api.bitbucket.org`, and only in the `Authorization` header of:

- the requests named in *Authored Pull-Request Discovery*;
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
