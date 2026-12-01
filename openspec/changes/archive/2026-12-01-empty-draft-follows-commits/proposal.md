# An Empty Draft Follows the Commits

## Why

After a review is submitted its draft stays, emptied, on the commits it was written against. The next push makes that draft stale, and a stale draft blocks every comment and reply. So the second review round of any pull request opened with no comment action on any line, and the only explanation and the only way out were inside the Finish-review sheet. A reviewer reading the diff saw a read-only page and no reason for it.

The block protects inline comments from being moved to a line they were not written on. An empty draft holds none, so blocking on it protects nothing.

## What Changes

- A stale draft that holds no summary and no item is moved onto the current commits by the service when its review-action state is next read, through the recovery an explicit click already runs. No reviewer action is needed, and nothing is sent to the provider.
- A draft that holds a summary or any item still waits for the explicit recovery, exactly as before.
- While a review is blocked, the pull-request view says so above its Overview and Files content, in the composer's wording for the reason. For a stale draft it offers "Recover onto current commits" in place.
- A summary or decision being edited when the draft moves to a newer revision that still holds the stored summary and decision is saved onto that revision, instead of being discarded as a conflict with another window.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pull-request-actions`: an empty stale draft recovers by itself on the state read; a blocked review is stated in the view, outside the sheet; an unsaved form edit follows a revision that left its fields alone.

## Impact

- `crates/openspec-app/src/review_actions.rs` (the rule) and `service.rs` (`review_action_state` applies it through `recover_review_draft_stale_basis`). The state read can now write one draft revision and raise one `review-action-changed`. No command, event, wire shape or setting changes; both transports get it through the shared service.
- `src/reviewActions.ts`, the new `src/components/PullRequestReviewBlocked.tsx`, `src/components/PullRequestView.tsx`, `src/hooks/useReviewDraftEditor.tsx`, `src/styles/base.css`.
