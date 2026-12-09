## 1. Service

- [x] 1.1 Add `viewerCanEdit` / `viewerCanDelete` to `PullRequestComment`; read GitHub's `viewerCanUpdate`/`viewerCanDelete` for comments and reviews; keep BitBucket's author ids off the wire and stamp the flags in the detail outcome from the snapshot's actor identity.
- [x] 1.2 Add `addComment`, `editComment`, `deleteComment` to `PullRequestAction`, the new refusals, GitHub documents and BitBucket requests (`BitbucketMethod::Put` and a cleared `put`).
- [x] 1.3 Validate body and target in `act_on_pull_request` against the cached conversation before sending.
- [x] 1.4 Tests: request shapes, refusals, ownership stamping, service checks; extend `wire_shape.rs`.

## 2. Frontend

- [x] 2.1 Mirror the types and word the refusals in `src/pullRequestActions.ts`.
- [x] 2.2 Conversation comment box, Reply (quote on GitHub, threaded on BitBucket), Edit, Delete with in-place confirm, in Discussion.
- [x] 2.3 Tests for the conversation controls.

## 3. Verification

- [x] 3.1 `cargo test`, clippy, fmt, mutation sweep of the changed lines; `bun test`, lint, build; browser check with faked actions.
