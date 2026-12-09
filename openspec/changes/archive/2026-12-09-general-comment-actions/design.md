## Context

`act_on_pull_request` already carries five immediate actions through one gate (`authorise_creation` with the Comment capability) and one cleared transport request per action, on both transports (`review.rs` on the web). Review threads get their replies through the review draft, whose items are inline comments and thread replies only (`pull-request-actions`: *Draft Items and Decisions Are Explicit and Valid*). The general conversation has no write at all.

## Decisions

### D1. Immediate, not drafted
Conversation comments post at once, as both providers' own pages post them. GitHub cannot attach a general comment to a review except as its summary, and the summary already exists in Finish review; drafting them would need a new item kind and a new submission step on both providers for no gain.

### D2. New `PullRequestAction` kinds, no new command
`addComment { body, replyTo? }`, `editComment { commentId, body }` and `deleteComment { commentId }`. They ride `act_on_pull_request`, which both transports and every window capability that offers review actions already grant, so there is no registration in four places and no capability change.

### D3. Requests
- GitHub (GraphQL, the action's fixed documents): `addComment(subjectId: <trusted PR node id>, body)`; `updateIssueComment(id, body)`; `deleteIssueComment(id)`; a review summary's edit is `updatePullRequestReview(pullRequestReviewId, body)`. Which edit document applies is decided by the cached conversation entry, never by the caller.
- BitBucket (REST beneath the pull request's resource): `POST comments` with `content.raw` and, for a reply, `parent.id`; `PUT comments/{id}`; `DELETE comments/{id}`. A comment id must be digits, as a thread id must. `BitbucketMethod` gains `Put`, and the cleared transport a `put`.

### D4. Reply on GitHub is a quote
GitHub's issue comments have no parent. Reply opens the conversation's comment box pre-filled with the answered comment's body as a Markdown quote, attributed to its author, and posts `addComment`. The action carries no `replyTo` on GitHub; one sent anyway is refused as unsupported.

### D5. Who may edit or delete
GitHub states it per comment (`viewerCanUpdate`, `viewerCanDelete`; a review has `viewerCanUpdate` only), read with the detail under the same credential as the cache entry. BitBucket states nothing, so its detail read keeps each comment's author `uuid` and `account_id` (never on the wire) and the service stamps both flags when it answers a detail: true exactly when one equals the actor identity the BitBucket snapshot holds and the comment is not deleted. The flags only decide which controls show; the action re-checks against the cached detail under the current credential (on BitBucket against the gate's stamped actor) and refuses `notPermitted` otherwise, before anything is sent.

### D6. Validation and refusals
A body is refused when empty after whitespace is ignored or over 30 KiB, the review body limit, before authorisation. A comment that is not in the cached conversation is `unknownComment`; a reply target on BitBucket must be a conversation comment. New refusal kinds: `unknownComment`, `notPermitted`, `invalidBody { reason }`.

## Risks

- A provider-side permission the flags capture beyond authorship (a GitHub repository admin may edit others' comments, and `viewerCanUpdate` says so) is honoured as GitHub states it; on BitBucket only one's own comments are offered.
- Deleting is irreversible: the page asks once in place, focus on Cancel.
