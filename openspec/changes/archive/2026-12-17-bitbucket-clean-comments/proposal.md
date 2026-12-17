# Publish Clean BitBucket Comments

## Why

BitBucket publishes comments immediately, exposing the `SpecForge-item` prefix to reviewers. Invisible separators hide only themselves.

## What Changes

- Send the reviewer's exact Markdown for each inline comment, reply and summary.
- Check the pull request's comments API after uncertain writes and again before resubmitting. Compare the author, body and placement and exclude known prior comments.

```mermaid
flowchart LR
  A[Uncertain write or Resume] --> B[Read comments]
  B -->|One match| C[Record provider ID]
  B -->|Complete and absent| D[Allow explicit retry]
  B -->|Inconclusive| E[Pause]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pull-request-actions`: Replace BitBucket's marker requirement with API reconciliation of unmodified review text.

## Impact

Update `openspec-app`'s `bitbucket_review.rs`, `service.rs`, local `review_action_store.rs` journal and tests. No GitHub submission, IPC, UI, dependency or existing remote comment changes.
