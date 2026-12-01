# Resolve Threads, Merge, Close and Reopen from SpecForge

## Why

A reviewer could read and answer a pull request's threads in SpecForge but had to go to the provider's site to resolve them, merge, close or reopen. The review requirement forbade those actions outright.

## What Changes

- Resolve conversation and Unresolve conversation on every review thread, in Files and in Overview's thread index.
- A Merge section in Overview's side column: the merge method (merge commit, squash, rebase or fast-forward), Merge and Close (BitBucket: Decline), each confirmed once in the page; Reopen for a GitHub pull request that is no longer listed.
- Each is one immediate provider request through the review transport's clearance, gated like a new draft; nothing is journalled or retried. A GitHub merge is pinned to the head commit last read.
- One new command on both transports, `act_on_pull_request(reference, action)`, rejecting with a structured `PullRequestActionRefusal`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pull-request-actions`: adds *Immediate Pull-Request Actions*; the review requirement no longer forbids them, only folds them out of a review's submission; the browser boundary covers eight shared commands.
- `web-ui`: the command transport answers `act_on_pull_request`.

## Impact

- `openspec-app`: new `pull_request_actions.rs` (documents, paths, reply reading), `AppService::act_on_pull_request`, a DELETE on the BitBucket action transport and `usage_http::delete`.
- `specforge`: the command, its registration and both capabilities. `specforge-web`: the arm in `review.rs` and its refusal envelope.
- Frontend: `src/pullRequestActions.ts`, `src/components/PullRequestStateActions.tsx`, the thread controls and the Merge section.
