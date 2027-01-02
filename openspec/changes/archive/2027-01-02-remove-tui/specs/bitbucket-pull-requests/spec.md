## MODIFIED Requirements

### Requirement: Failures Are Reported on Standard Error

`specforge-serve` and the desktop application SHALL write one line to standard error when the poller's failure reason changes, including when the first failure occurs, and one line when a refresh succeeds after a failure. A refresh that fails with the same reason as the previous one SHALL write nothing. A failed detail read SHALL write one line.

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

## REMOVED Requirements

### Requirement: The Terminal Frontend Does Not Render the Panel

**Reason**: The terminal UI is removed.

**Migration**: Switch BitBucket pull requests on in Settings, in the desktop app or the browser skin.
