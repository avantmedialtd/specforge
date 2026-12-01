# Design

## Context

`pull-request-actions` keeps one draft per pull request. *Submitted content leaves the draft* empties it after a submission and keeps its UUID and its commit basis. *Stale Commit Recovery Never Remaps an Inline Comment* then makes it stale on the next push: `review_action_state` reports `blockedReason: staleCommits`, the editor reads that as not editable, and `PullRequestView` builds no line comment action and no reply control. The recovery control lives in `PullRequestReviewStatus`, which only the Finish-review sheet renders.

Observed on a real pull request: a review was submitted, the author pushed, and the reviewer could not comment and could not tell why.

## Decisions

### D1. The service moves an empty stale draft when the state is read

`review_action_state` calls `recover_review_draft_stale_basis` for a draft that `review_actions::empty_and_stale` accepts: no summary, no item, and current commits that are known and differ from its basis. Recovery already does everything the move needs: the stale-recovery gate (recorded fingerprint and actor still current), the current authorised detail, one new revision of the same draft, the decision kept only while available, and the `review-action-changed` invalidation. Reusing it means there is no second code path that can move a basis.

If the recovery refuses, the draft stays as stored and the read reports whatever the bound gate says, as before.

Alternatives considered:

- **Rebase inside `edit_review_draft`.** No read would write, but the rule would have to be repeated in the state read (to report "not blocked") and in the freeze (an empty approval is a valid review), three places agreeing on one exception.
- **Delete the draft after a submission.** *Edits made during the run survive completion* needs the draft to outlive the submission, and a draft created and left empty would still block after a push.
- **Have the view click Recover for the reviewer.** The rule would live in one frontend, and a view that is not open could not apply it.

The state read already writes: it normalises crash residue and reconciles a paused operation. Every view reads the state on mount and after each detail read lands, which is when new commits become known, so the move happens before the reviewer can reach a control.

### D2. Empty means no summary and no item

The decision is not content: recovery keeps it only while it is still offered, which is the rule the explicit recovery applies. An unplaced item is content, since it is prose waiting for a line.

### D3. An unfinished operation does not hold the draft back

The operation acts on its own frozen copy and its own stamp. Moving the current draft's basis changes neither, and the explicit recovery has never been fenced by one.

### D4. A blocked review is stated above the content

`PullRequestReviewBlocked` renders `reviewBlockNotice(state)` beside the view's other banners, above both tabs, because both lose controls: Files its line actions, Overview its thread replies. It uses the composer's `blockedReasonText`, so the sheet and the banner cannot disagree. For `staleCommits` with a stale draft it offers the editor's own `recover`.

`detailRequired` is left out. It is what the state reports on opening, before the view's own detail read lands, and a banner for it would flash on every open.

### D5. A form edit follows a revision that left its fields alone

With D1 the service can advance the revision while a reviewer is typing a summary. The editor used to keep the edit's starting revision, so the save was refused as a conflict and the adopted draft replaced what was typed. The editor now remembers the stored summary and decision an edit started from; when a newer revision of the same draft still holds both, the edit moves onto it. A revision that changed either is a conflict as before. Items never mattered here: every save carries them from the latest draft.

## Risks

- **A read that writes.** The write is local, bounded to one revision, and a second read finds nothing to move, so the invalidation it raises ends after one re-read.
- **Two desktop processes with different cached details** can each move the draft onto its own commits when it reads. Each move is one revision on that process's own read, there is no cross-process trigger, and the draft is empty, so nothing is lost.
- **An edit that arrives before any state read** of a just-pushed pull request is still refused as stale. The refusal re-reads the state, which moves the draft, and the second attempt succeeds.
