# BitBucket Review Requests

## Why

BitBucket tracking lists only the pull requests the account authored. A pull request a teammate asked you to review never reaches the tree, so the work that waits on you is the work SpecForge does not show. GitHub already lists review requests beside authored rows. BitBucket's list cannot be reviewed from SpecForge beyond a comment either, because discovery has no row that authorises an approval.

## What Changes

- Discover the open pull requests on which the account is a reviewer, and list them in the workspace tree beside its authored rows.
- BitBucket Cloud has no account-wide reviewer query (the workspace endpoint is author-only). Instead, the reviewer scan asks each **recently active** repository: one repository listing per workspace, newest updated first, keeping repositories updated in the last 30 days, at most 15 in all. Then it sends one `state="OPEN" AND reviewers.uuid="{account}"` query per kept repository.
- The scan runs at most every ten minutes, or at the refresh interval when that is longer. Between scans its rows are carried forward. Its cost fits BitBucket's hourly allowance because the detail budget drops from 400 to 280 requests an hour.
- A review-requested row shows the "Review" tag and its author's display name, as GitHub's does. A pull request that is both authored and review-requested is listed once, as authored.
- A review-requested row whose author is known and is not the authenticated actor exposes Approve and Request changes as well as Comment. The author's stable id is kept privately, as GitHub's is.
- A failed scan never fails the authored list: the previous scan's rows are kept, and the next refresh scans again.

```mermaid
flowchart LR
    U["GET /2.0/user"] --> W["GET /2.0/user/workspaces"]
    W --> A["authored list per workspace"]
    A --> D{scan due?}
    D -->|no| K[carry last scan's rows]
    D -->|yes| R["GET /2.0/repositories/{ws}<br/>newest updated first"]
    R --> F["≤ 15 repos updated in 30 days"]
    F --> Q["GET …/{repo}/pullrequests<br/>q=state OPEN AND reviewers.uuid=me"]
    Q --> S[review-requested rows]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `bitbucket-pull-requests`: add reviewer discovery, its cadence, cost and failure handling, the snapshot's review-requested list, the Review tag and author on the row, and the Settings copy that no longer calls discovery authored-only.
- `pull-request-actions`: BitBucket review-requested rows expose Approve and Request changes on the same terms as GitHub's.

## Impact

- `crates/openspec-app/src/bitbucket.rs`: the scan, its URLs and parsers, the snapshot's `reviewRequested` list, the private per-row provenance, the cadence and carry-forward, and the detail budget constant.
- Consumers of the BitBucket rows read both lists: `pull_request_detail.rs`, `service.rs` (the open check, the links input, the update signals) and `pull_request_links.rs` role assignment.
- `src/types.ts`, `src/pullRequestTree.ts`, `src/routing/resolve.ts`, `src/changeNavigation.ts` and the Integrations Settings copy.
- `crates/openspec-app/tests/wire_shape.rs` fixtures.
- Request volume: up to `W + 15` more GETs every ten minutes for an account that turns the feature on.
