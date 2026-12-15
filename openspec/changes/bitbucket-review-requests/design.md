## Context

The BitBucket poller (`crates/openspec-app/src/bitbucket.rs`) runs `GET /2.0/user`, `GET /2.0/user/workspaces`, then `GET /2.0/workspaces/{ws}/pullrequests/{account}` per workspace. That last endpoint returns only pull requests the account **authored**. GitHub's poller lists review requests through `review-requested:@me` search, and its rows carry a private provenance and author id that the review-action gate (`review_actions.rs`) reads to allow Approve and Request changes.

A live probe of the API (2026-12-15) established:

- `GET /2.0/workspaces/{ws}/pullrequests` without a user answers 404: there is no workspace-wide list.
- `GET /2.0/repositories/{ws}/{repo}/pullrequests?q=state="OPEN" AND reviewers.uuid="{uuid}"` answers 200, so the `q` filter accepts `reviewers.uuid`.

The only reviewer source is therefore one query per repository.

## Goals / Non-Goals

**Goals:**

- List open pull requests on which the account is a reviewer, at a bounded, predictable cost.
- Make those rows behave as GitHub's review-requested rows: Review tag, author, decisions.

**Non-Goals:**

- A complete scan of every repository: a workspace with hundreds of repositories cannot be scanned within the hourly allowance.
- Dropping a row once the account has approved it. BitBucket keeps the account among `reviewers` after it responds, and its own dashboard keeps such pull requests listed. The review cell already shows the approval.
- Paging a repository's reviewer query: one page of 50 is far beyond what one repository holds for one reviewer.

## Decisions

### D1. Recently active repositories, bounded

For each workspace that was not skipped, one `GET /2.0/repositories/{ws}?sort=-updated_on&pagelen=15&fields=values.slug,values.updated_on` (one page, never paged). A repository is kept when its `updated_on` lies within the last 30 days. Workspaces are taken in listing order, and the kept repositories are capped at **15 across all workspaces**: once the cap is reached, no further workspace's repositories are listed.

Alternatives were scanning every repository (unbounded) or only repositories registered in SpecForge (misses repos not cloned). The user chose this option. Repository `updated_on` moves on a push, and a pull request under review normally had a push within 30 days, so the window rarely hides one. One pushed more than 30 days ago in a quiet repository is missed. That trade-off is accepted.

### D2. The reviewer query

Per kept repository: `GET /2.0/repositories/{ws}/{repo}/pullrequests?q={filter}&sort=-updated_on&pagelen=50&fields={REVIEW_FIELDS}`. The filter is `state="OPEN" AND reviewers.uuid="{uuid}"` when the account carries a `uuid`, and `reviewers.account_id="{account_id}"` otherwise, so the field matches the identifier the actor goes by. Rows parse through the authored list's own parser, plus the author's display name in the row's `author` field.

A row whose canonical reference (`workspace/repo#id`, case-insensitive) is already authored is dropped from the review list. Each list is ordered newest-updated first.

### D3. Cadence and carry-forward

A scan is **due** when none has succeeded under the current credential, or when `max(600 s, refresh interval)` has passed since the last one. When a refresh does not scan, the snapshot keeps the previous snapshot's review rows and their private provenance. The poll loop owns the timer, and a credential change or a non-ok snapshot makes the scan due again. A changed credential cannot carry rows forward, because carry-forward requires the private credential context to be unchanged.

### D4. The budget

BitBucket allows 1,000 requests an hour to `/2.0/repositories/*`. The existing arithmetic charges the poller's `2 + W` against it too, at the 60-second floor with W = 7: 540. One scan sends at most `W + 15 = 22` requests. At most six scans run an hour, sending 132. The detail budget falls from 400 to 280:

$$280 + (2 \times 23 - 1) + 60 \times 9 + 6 \times 22 = 997 \le 1000$$

The authored paging bound (`fewer than 9 requests`) counts only the authored part: the scan runs after authored paging and does not consume that bound.

### D5. Failures

The scan is a part of an ok refresh, never a cause of a failed one:

- A repository listing or reviewer query that answers 403 or 404 skips that workspace or repository silently. Repositories are not named, and the snapshot's `skippedWorkspaces` stays the authored list's.
- Any other failure (transport, 401, 5xx, an unparseable body) ends the scan. The previous scan's rows are kept, and the scan stays due, so the next refresh tries again.
- A 429 ends the scan the same way, and sets the provider deadline as any poller 429 does.
- A failed scan writes one standard-error line naming the request by its template when its reason changes, through the existing `FailureLog`.

### D6. Snapshot shape and authorisation

`BitbucketPullRequestsState` gains `review_requested: Vec<PullRequestSummary>`, with `pullRequests` keeping its meaning: authored. A `rows()` iterator chains both, as GitHub's does, and every consumer that looks a row up uses it.

The private snapshot side gains a map from canonical reference to the row author's `uuid` and `account_id`. `authorisation_context` marks a review row `RowProvenance::ReviewRequested`, and gives as its author the author's id of the same kind as the actor's request identifier: `uuid` if the actor has one, else `account_id`. A missing id yields `None`, which the gate already treats as own authorship (Comment only). Authored rows stay `Authored`.

### D7. Frontends

Every row type is shared, so the tree, routing and links need only read the new list. `pullRequestTree.ts` tags it `reviewRequested`, as it does GitHub's. The links input gives those rows `PullRequestRole::ReviewRequested`. The Settings copy drops "authored-only discovery exposes Comment only" and says that review-requested rows expose Approve and Request changes with the write scope.

## Risks / Trade-offs

- **Missed requests outside the window or cap** → documented in D1. The cap is a constant that a later change can make a setting.
- **Ten-minute lag** for a new review request, or for a carried row's review cell → acceptable for a sidebar list. The detail view reads fresh state when opened.
- **A smaller detail budget** (280/h) → a detail read costs about 5 requests in the common case, so this is still around 50 reads an hour.
- **Author also listed as reviewer** → BitBucket refuses the author as a reviewer. If it ever happens, the authored dedupe keeps the row authored.
