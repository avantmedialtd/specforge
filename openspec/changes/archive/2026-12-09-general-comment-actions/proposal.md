# Comment on the Pull-Request Conversation

## Why

The Discussion tab's thread index now acts on review threads as Files does, but the general conversation above it is read-only. A reviewer can't add a comment that isn't attached to a file, can't answer one, and can't correct or remove their own, so a pull request's main discussion still sends them to github.com or bitbucket.org.

## What Changes

- Four immediate actions join *Immediate Pull-Request Actions*: add a conversation comment, reply to one, edit one's own, and delete one's own. Each takes effect at once, outside the review draft, as github.com and BitBucket do for conversation comments.
- A reply on BitBucket is threaded under the comment it answers. GitHub's conversation has no threads, so Reply there starts a new comment quoting the one it answers, as github.com's Quote reply does.
- Each conversation comment says whether the reader may edit or delete it: on GitHub from the provider's own `viewerCanUpdate` and `viewerCanDelete`, on BitBucket by comparing the comment's author with the authenticated account. On GitHub a submitted review's summary is editable but never deletable.
- The Discussion tab's conversation gets a comment box after its last entry, and each comment gets Reply, plus Edit and Delete where allowed. Delete asks in place first.
- `PullRequestComment` gains `viewerCanEdit` and `viewerCanDelete`. No new command: the actions are new kinds of `act_on_pull_request` on both transports.

## Capabilities

### New Capabilities

### Modified Capabilities

- `pull-request-actions`: conversation comment actions.
- `pr-review-workspace`: the conversation takes comments.

## Impact

- `openspec-app`: `pull_request_actions.rs`, `service.rs`, `github_detail.rs`, `bitbucket_detail.rs`, `pull_request_detail.rs`, `review_action_io.rs` (a BitBucket PUT), `bitbucket.rs` (the actor ids for the ownership stamp).
- Frontend: `src/types.ts`, `src/pullRequestActions.ts`, `src/components/PullRequestDiscussion.tsx`, a new conversation-comment component, `src/components/PullRequestView.tsx`, styles and tests.
- `crates/openspec-app/tests/wire_shape.rs` fixtures for the new fields and variants.
