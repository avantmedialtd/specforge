# Immediate Review Comments

## Why

Reviewing a pull request in SpecForge went through a draft: comments and replies were collected locally, a decision and a summary were set in the Finish review sheet, and Submit froze one revision and ran it as a journalled operation that could pause, resume or be abandoned. That bought atomic reviews at the price of a workflow most reviews do not need: a comment was invisible to the author until the whole review was submitted, a push in between left the draft stale and its comments unplaced, and a half-finished submission needed its own recovery screens. Resolving a thread, merging and conversation comments already act at once; review comments should too.

## What Changes

- **BREAKING** The review draft, its optimistic revisions, the frozen submission, the journalled operation with Resume and Abandon, stale-draft recovery, Start over and the Finish review sheet are removed, with the seven commands behind them (`create_`, `edit_`, `recover_review_draft`, `start_review_draft_over`, `submit_review`, `resume_` and `abandon_review_operation`) and the browser's three (`prepare_`, `confirm_`, `cancel_review_submission`).
- A comment on a line or a range of lines, and a reply to a review thread, are **posted at once**: one provider request each, through the existing `act_on_pull_request` command, under the gate every immediate action passes.
- The review's outcome is **a control of its own**: a Review control at the end of the pinned tab bar offers Approve and Request changes, sent at once and apart from any comment. GitHub takes an optional note with an approval and requires one with a request for changes; BitBucket's approval and request for changes are bare marks. A plain "comment" outcome no longer exists: it is a conversation comment.
- The action state shrinks to the reference, the five capabilities and the blocking reason. `review-action-changed` stays, carrying only the reference, raised after every action that took effect; a view that hears it for its pull request reads the pull request again.
- A blocked review still says why above the content, and no longer offers a recovery: refreshing the view is the way on.
- `pull-request-actions.json`, the retired journal, is never read, written or removed. Text left in an unsent draft is not migrated.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pull-request-actions`: drafts, submission, operations and recovery removed; review comments, replies and the review decision become immediate actions; the gate, the invalidation event, the browser boundary and the blocked notice are restated without drafts.
- `pr-review-workspace`: the Finish review sheet, its submission and Start over requirements removed; the tab bar ends with the Review outcome control; threads no longer hold draft replies.
- `pull-request-viewer`: the view's review actions and the Files tab's comment affordances restated for immediate posting; suggested changes render in threads only.
- `web-ui`: the web transport serves two review-action commands, and none of its own; the event carries the reference alone; the draft-sized request body limit goes.
- `github-pull-requests`, `bitbucket-pull-requests`: the privacy requirements bound a pull-request action to its one request, in place of a review operation's reads, reconciliation and pending review.
- `settings-view`, `pr-content-loading`: references and wording follow the renamed requirements and the absence of drafts.

## Impact

- `crates/openspec-app`: `review_actions.rs` and `pull_request_actions.rs` rewritten around immediate actions; `github_review.rs`, `bitbucket_review.rs` and `review_action_store.rs` deleted; `AppService` loses the draft and operation methods.
- `crates/specforge`: seven commands, their permissions and `review_confirmation.rs` removed. `crates/specforge-web`: `review.rs` serves two commands. `crates/specforge-tui`: unchanged behaviour.
- `src/`: the draft editor, composer, status, drafts and sheet components removed; `useReviewComments`, `PullRequestCommentEditor` and `PullRequestReviewOutcome` added; `src/types.ts` and `src/api.ts` trimmed to match.
- A review someone left pending on GitHub from an interrupted submission stays there until they submit or discard it on GitHub; while it exists GitHub adds a new thread reply to it, which SpecForge reports rather than calling posted.
