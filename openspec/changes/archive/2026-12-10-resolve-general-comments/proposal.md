# Resolve General Comments on BitBucket

## Why

BitBucket lets a reviewer resolve any top-level pull-request comment, not just an inline one: its REST API resolves `/comments/{id}/resolve` for every top-level comment and refuses only replies. SpecForge offers Resolve conversation only on review threads, which on BitBucket are inline comments, so a general comment in Discussion's conversation has no Resolve control and the reviewer has to go to bitbucket.org to close it.

## What Changes

- A BitBucket conversation entry that is a top-level comment carries its resolution. Replies, GitHub comments and review summaries carry none, since neither provider can resolve them.
- The existing resolve and unresolve actions accept such a comment's number as well as a review thread's. The BitBucket request does not change: it is the same `/comments/{id}/resolve` POST and DELETE.
- Discussion's conversation offers Resolve on an unresolved top-level BitBucket comment and Unresolve on a resolved one, beside Reply. A resolved comment starts folded to its heading, as bitbucket.org shows it, with a control to show it again.
- `ConversationEntry` gains `resolved: boolean | null`.

## Capabilities

### New Capabilities

### Modified Capabilities

- `pull-request-actions`: a thread action may name a resolvable BitBucket conversation comment.
- `pr-review-workspace`: the conversation offers Resolve and Unresolve.

## Impact

- `openspec-app`: `pull_request_detail.rs`, `bitbucket_detail.rs`, `github_detail.rs`, `service.rs` (the known-thread guard), plus fixtures in `pull_request_cache.rs`, `pull_request_actions.rs` and `tests/wire_shape.rs`.
- Frontend: `src/types.ts`, `src/components/PullRequestConversation.tsx`, styles and tests.
- No new command, no new request shape. The TUI does not act on pull requests, so it is unaffected.
