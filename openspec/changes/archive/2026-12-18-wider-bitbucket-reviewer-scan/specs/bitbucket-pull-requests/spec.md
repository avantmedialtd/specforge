## MODIFIED Requirements

### Requirement: Review-Requested Pull-Request Discovery

While enabled and authenticated, a refresh whose authored discovery succeeded SHALL also list the open pull requests on which the account is a reviewer, as the snapshot's review-requested list, when a **reviewer scan** is due. It SHALL use only HTTP GET requests, sent after every authored page, and they SHALL NOT count toward the authored paging bound of *Pull-Request List Paging*.

For each workspace that authored discovery did not skip, in workspace order, the scan SHALL request `GET /2.0/repositories/{workspace}` with `sort=-updated_on`, a page length of 40 and the `fields` parameter `values.slug,values.updated_on,next`. It SHALL keep each repository whose `updated_on` lies within the 30 days before the refresh, in response order and once each, and SHALL keep at most 40 repositories across all workspaces. It SHALL follow a page's `next` link, when it points back at the API root, only while every repository on that page lies within the 30 days and fewer than 40 are kept. Once 40 are kept, it SHALL request no further page and list no further workspace.

For each kept repository the scan SHALL request `GET /2.0/repositories/{workspace}/{repo}/pullrequests` with `page=1`, `sort=-updated_on`, a page length of 50, the review `fields` parameter of *Authored Pull-Request Discovery* encoded as it is there, and the query `q` set to `state="OPEN" AND reviewers.uuid="{uuid}"` when the account has a `uuid`, otherwise `state="OPEN" AND reviewers.account_id="{account_id}"`. While a page names a `next` link that points back at the API root, the scan SHALL request the next page number with the same parameters, up to five pages a repository; it SHALL NOT request the link itself. A pull request a later page repeats SHALL be listed once. Each row SHALL carry its author's display name. A pull request that the authored list also holds, compared by workspace, repository and id case-insensitively, SHALL be left out of the review-requested list. The list SHALL be ordered by `updated_on`, most recent first.

A first page SHALL never be held back. Pages past the first, of repository listings and of reviewer queries together, SHALL number at most eight a scan, taken in request order, so a scan sends at most the listed workspaces, plus 40, plus eight requests.

#### Scenario: Recently active repositories are scanned

- **WHEN** a scan is due, and workspace `acme` lists repositories `api` updated 2 days ago and `legacy` updated 90 days ago
- **THEN** a reviewer query is requested for `acme/api` with `q` naming `state="OPEN"` and the account's uuid among `reviewers.uuid`
- **AND** no reviewer query is requested for `acme/legacy`

#### Scenario: The scan is capped at fifteen repositories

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

### Requirement: Reviewer Scan Cadence

A scan SHALL be due when no scan has succeeded under the current credential since the feature was enabled, when the snapshot before the refresh was not ok, or when at least the larger of 1,200 seconds and the refresh interval has passed since the last successful scan. A refresh that does not scan SHALL keep the previous snapshot's review-requested rows, and their authorisation context, unchanged.

#### Scenario: A scan is not repeated within ten minutes

- **WHEN** a scan succeeded fifteen minutes ago under the same credential and the refresh interval is 120 seconds
- **THEN** the refresh sends no repository listing and no reviewer query
- **AND** the snapshot keeps the previous review-requested rows

#### Scenario: A new credential scans at once

- **WHEN** the credential changes and the next refresh succeeds
- **THEN** that refresh sends a scan, and keeps no review-requested row read under the earlier credential
