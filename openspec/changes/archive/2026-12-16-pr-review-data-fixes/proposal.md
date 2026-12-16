# Fix What the Pull-Request View Gets Wrong

## Why

A review of the pull-request view found five places where it shows wrong or missing information, not just awkward presentation:

- GitHub reviews without a body are dropped from the detail, and Overview builds its reviewer list from what is left. A reviewer who approves without writing anything is never named, and one who requested changes with a comment and later approved silently is still shown as "Changes requested".
- The GitHub detail query asks for the *first* 100 comments, 100 review threads and 50 reviews, with no total. On a busy pull request the newest activity is what gets cut, nothing says so, and Discussion shows newest first.
- The detail carries no open, closed or merged state. Every GitHub pull request that leaves the list is offered Reopen with "If it was closed, it can be reopened", merged ones and ones whose review request was merely withdrawn included.
- A review thread on a range of lines renders at the top of its file, not beside its lines, even a range SpecForge's own composer created.
- The "not in the list" notice still says SpecForge reads only the BitBucket pull requests you authored, though it now reads review requests too.

Requested reviewers also appear only as a count ("1 pending") with nobody named, and BitBucket names no reviewer at all, since its approvals are not conversation entries.

## What Changes

- **Keep every submitted review.** A GitHub review without a body becomes a one-line event in Discussion's conversation ("priya-raman approved"), with no comment card and no Reply, Edit or Delete.
- **Name the reviewers from the detail.** The service derives the reviewer list per provider: on GitHub each reviewer's latest decision over all submitted reviews, else that they commented; on BitBucket the participants who approved or requested changes. It also names who is still awaited: GitHub's outstanding review requests for people (a team is counted, since naming one needs a token scope SpecForge does not ask for) and BitBucket's reviewers who have not responded. Overview shows both. Neither adds a provider request: the GitHub query gains fields, and BitBucket's pull-request payload already carries them.
- **Keep the newest entries and count the rest.** The GitHub query asks for the newest comments, reviews and review threads (each thread's first comment and its newest replies) with their totals. The view says how many comments and threads are not shown, with the way to the provider's page. A BitBucket read counts the comments its page cap left out the same way.
- **Read the pull request's state.** The detail carries open, closed or merged (BitBucket's declined and superseded read as closed). The header names a merged or closed pull request. Merge and Close are offered only while the last read says open and the pull request is listed. Reopen is offered only for a GitHub pull request whose last read says closed without merging. A pull request that left the list while its last read said open offers neither, and says why it may have left.
- **Anchor range threads at their lines.** A current thread on a range renders in the line slot of the range's last line, as a draft on a range already does, its heading naming the range. Outdated threads, and ranges whose last line is not rendered, stay in the preamble.
- **Fix the BitBucket "not in the list" wording.**

```mermaid
flowchart LR
    Q[Detail read] --> S[state]
    Q --> R[reviewers + awaited]
    Q --> N[newest entries + totals]
    S --> H[Header chip]
    S --> A[Merge / Close / Reopen gating]
    R --> O[Overview reviewer list]
    N --> D[Discussion & Files notices]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pull-request-viewer`: the conversation keeps bodyless reviews as one-line events; a range thread renders at its last line; the detail carries the pull request's state, its reviewers and its awaited reviewers, keeps the newest entries of each list with their totals, and the view says what it could not show.
- `pull-request-actions`: Merge and Close follow the last-read state while listed; Reopen is offered only for a GitHub pull request last read as closed without merging.
- `pr-review-workspace`: Overview names awaited reviewers beside those who submitted, derived from the detail rather than its conversation; a ranged thread's jump reveals its line.

## Impact

- `crates/openspec-app`: `pull_request_detail.rs` (detail model: `state`, `reviewers`, `awaitedReviewers`, `awaitedTeams`, `omittedComments`, `omittedThreads`), `github_detail.rs` (query text and parsing), `bitbucket_detail.rs` (payload parsing, comment count), `tests/wire_shape.rs` fixtures.
- Frontend: `src/types.ts`, `src/pullRequestView.ts`, `src/reviewAnchors.ts`, `src/pullRequestActions.ts`, `src/components/PullRequestView.tsx`, `PullRequestConversation.tsx`, `PullRequestComment.tsx`, `PullRequestDiscussion.tsx`, `PullRequestStateActions.tsx`, `src/styles/base.css`, Storybook fixtures and stories.
- No new provider request and no new command or event. Detail reads stay scoped to listed pull requests: a pull request that has left the list is still never read, so its state stays whatever its last read said.
- Unchanged: the list rows and their review summaries, review drafts and submission, the terminal frontend.
