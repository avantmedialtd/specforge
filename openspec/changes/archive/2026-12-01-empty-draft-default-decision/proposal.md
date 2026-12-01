# Only a Draft on the Default Decision Follows the Commits

## Why

`empty-draft-follows-commits` moves a stale draft that holds no summary and no item onto the current commits by itself. It counted the selected decision as nothing, so a draft on which the reviewer had selected Approve, and not yet submitted, was moved too. The approval then sat preselected for commits it was not chosen about, with nothing saying the branch had moved. Submitting still needs a confirmation, so nothing is posted unasked, but the explicit recovery exists so that a reviewer learns of a push before acting on an earlier judgement.

## What Changes

- Only a draft whose decision is Comment, the decision every draft starts with and returns to after a submission, moves by itself.
- A draft on Approve or Request changes stays stale after a push, like a draft with content. The view's blocked banner says why and offers the recovery.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pull-request-actions`: *An Empty Draft Follows the Commits* requires the Comment decision.

## Impact

- `crates/openspec-app/src/review_actions.rs` (`empty_and_stale`) and its tests; one service test. No frontend change: the banner already offers the recovery for any stale draft.
