## Context

`pull-request-actions` grew two ways of writing to a provider. The older one is the review draft: a durable, revisioned draft per pull request in `pull-request-actions.json`, frozen at submission and run as a journalled operation (a commit-pinned pending review on GitHub, a sequential ledger on BitBucket) with reconciliation, Resume, Abandon, stale recovery and Start over. The newer one is `act_on_pull_request`: one gated provider request per action, nothing stored, used for thread resolution, merge, close, reopen and conversation comments.

The request is to drop the first and move review comments and the review decision onto the second.

## Goals / Non-Goals

**Goals:**

- A comment on lines and a thread reply are posted the moment the reviewer sends them.
- Approve and Request changes are one action each, in a control of their own.
- No local review state survives: no draft file, no journal, no operation to recover.
- The gate that authorises every action stays as strict as it was.

**Non-Goals:**

- Withdrawing an approval or a request for changes. Neither host of SpecForge offered it before.
- Batching comments into one provider review. GitHub's pending review is exactly the workflow being removed.
- Migrating text from an unsent draft. The old file is left where it is, unread.

## Decisions

### D1. Review comments and the decision are `PullRequestAction` variants

`AddInlineComment { path, side, line, startLine?, body }`, `ReplyToThread { threadId, body }` and `SubmitReview { decision, body? }` join the existing enum, so they inherit the one command, the one gate (`authorise_action`, re-checked before each request), the cleared transports, the structured refusal and the frontend's one runner (`usePullRequestOps`). The alternative, new commands per action, would have re-registered four places per command for no gain.

Each asks the gate for its own capability: inline comment, reply, approve or request changes. Every other action keeps asking for comment.

### D2. GitHub: one submitted review per comment

GitHub has no "add a thread" mutation outside a review, so a comment on lines is `addPullRequestReview` with `event: COMMENT`, one entry in `threads`, and `commitOID` set to the cached detail's head. Pinning to the head read is what makes a comment after a push fail at GitHub rather than land on the wrong line. A decision is the same mutation with `APPROVE` or `REQUEST_CHANGES` and the optional note as its body. `event` is always sent: without it GitHub would keep the review pending.

A reply is `addPullRequestReviewThreadReply`. If the account already holds a pending review on the pull request (left by an interrupted submission of the old workflow, or started on github.com), GitHub adds the reply to it instead of publishing. The answer's comment `state` says so, and SpecForge then refuses as `heldPending` rather than reporting a reply nobody else can see as posted. It does not try to submit or delete that review: it did not create it in this session and cannot tell what else it holds.

### D3. BitBucket: comments are plain POSTs behind a commit read

A comment on lines is `POST …/comments` with `inline`, a reply the same with `parent`. BitBucket's comment takes no commit, so, as for its merge, SpecForge first reads the pull request's live commits through the cleared transport and sends the comment only while they equal the cached detail's. A reply names a comment, not a line, and needs no such read. Approve and Request changes are `POST …/approve` and `POST …/request-changes`; neither takes a body, so a note with a BitBucket decision is refused as unsupported and the control offers none.

### D4. Anchors are checked against the cached detail before anything is sent

The service refuses `staleAnchor` unless every line from the start to the line is shown on that side within one hunk of the cached detail's file, or the reply's thread is one the detail lists as replyable. This is the draft's range rule, applied at the moment of sending instead of at save.

### D5. The action state is capabilities and a blocking reason

`ReviewActionState` is `{ reference, capabilities, blockedReason }`. Reading it is infallible and touches no file. `actionStoreCorrupt` leaves `BlockedReason`. `review-action-changed` is kept with a payload of `{ reference }` and is raised after every action that took effect, so another window or tab showing the pull request reads it again; the acting view reads it again itself.

### D6. The outcome control replaces Finish review in the tab bar

A Review control sits where Finish review sat, at the trailing edge of the pinned bar, and opens a small sheet: the two outcomes as a choice, GitHub's note, and one button named after the chosen outcome. It is absent until the state is read and while reviewing is blocked (the notice above the content says why). On the reviewer's own pull request it still opens and shows each outcome with the reason it is withheld, since "why can't I approve" is a question the old sheet answered too. Requesting changes on GitHub waits for a note, because GitHub refuses one without.

Posting needs no second confirmation: a comment is written and sent with its own button, as on both providers, and the outcome sheet's button names exactly what it sends.

### D7. The retired journal is left alone

Nothing opens `pull-request-actions.json` any more. It is neither migrated nor deleted: deleting would destroy unsent prose a user might still want to copy out by hand, and a migration would need a place to put it that no longer exists.

## Risks / Trade-offs

- [A review is no longer atomic: three comments are three notifications to the author] → This is what the change asks for, and how BitBucket has always behaved.
- [Unsent draft text is lost from the UI on upgrade] → The file stays on disk; the release note says so.
- [A pending GitHub review left by an interrupted submission swallows replies] → `heldPending` says where the reply went and what to do on GitHub.
- [A slip posts at once, with no review step] → Edit and delete exist on the provider; conversation comments have always posted this way.
- [The dev log could have shown comment bodies as action arguments] → `apiDiagnostic` shows only the reference and the action's kind.
