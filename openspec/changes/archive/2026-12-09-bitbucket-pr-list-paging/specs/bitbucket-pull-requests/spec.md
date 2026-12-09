## MODIFIED Requirements

### Requirement: Authored Pull-Request Discovery

While enabled and authenticated, the system SHALL list the pull requests authored by the configured account across every workspace it belongs to using only HTTP GET requests: `GET /2.0/user` to resolve the account, `GET /2.0/user/workspaces` to enumerate workspaces, and `GET /2.0/workspaces/{workspace}/pullrequests/{account}` per workspace. The account identifier SHALL be the account's `uuid` when present and SHALL otherwise be its `account_id`. Private snapshot context SHALL retain both stable values that the user reply supplies, its display name and the non-secret fingerprint of the resolved credential under which the refresh ran for action fencing; it SHALL expose no fingerprint and SHALL NOT infer actor identity from the configured username. The system SHALL NOT call the removed `GET /2.0/pullrequests/{selected_user}` endpoint.

Each per-workspace request SHALL carry `state=OPEN`, `sort=-updated_on`, a page length of 50, and the `fields` partial-response parameter adding `participants` and `reviewers` to the list values, with every `+` in that parameter percent-encoded as `%2B`. The workspace listing SHALL request a page length of 100 and SHALL follow the page's `next` link while one is present, up to a fixed bound of five pages, following only links that point back at the official API. Further pages of a workspace's pull requests SHALL be requested only as the *Pull-Request List Paging* requirement states.

A workspace whose request answers HTTP 403 or 404 SHALL be skipped and named by slug in the snapshot; the remaining workspaces SHALL still be listed. Results from all workspaces SHALL be merged and ordered by `updated_on`, most recent first. Because every discovered row is authored by the authenticated actor, each row SHALL expose Comment as its only review decision; approval and request-changes capability SHALL require a future reviewer-discovery source and SHALL NOT be inferred from participant fields.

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

- **WHEN** an authored row's participants include reviewers who approved or requested changes
- **THEN** the row still exposes Comment only to the authenticated author
- **AND** it does not infer that the author is authorised to approve or request changes

## ADDED Requirements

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
