## Context

The detail read (`crates/openspec-app/src/github_detail.rs`, `bitbucket_detail.rs`) builds the `PullRequestDetail` the view renders. Four of the five defects live in what that read asks for or keeps; the fifth (range threads) is a placement rule in `src/reviewAnchors.ts`. Reads stay scoped to pull requests the account lists (`pull-request-viewer`: *Detail Reads Are Scoped to the Snapshot*), which bounds what the view can know about a pull request that has left the list.

```mermaid
flowchart TD
    subgraph GitHub query
      G1["reviews(last: 50) + totalCount"]
      G2["comments(last: 100) + totalCount"]
      G3["reviewThreads(last: 100) + totalCount<br/>root: comments(first: 1)<br/>latest: comments(last: 49) + totalCount"]
      G4["state · reviewRequests"]
    end
    subgraph BitBucket payload
      B1["state · participants · reviewers"]
      B2["comments pages (≤10) + size"]
    end
    G1 & G2 & G3 & G4 --> D[PullRequestDetail]
    B1 & B2 --> D
    D --> V["state · reviewers · awaitedReviewers · omittedComments · omittedThreads"]
```

## Goals / Non-Goals

**Goals:** name every reviewer and every awaited reviewer; never drop the newest activity silently; know a pull request's state as of its last read; place range threads beside their lines; fix the BitBucket notice.

**Non-Goals:** reading a pull request after it leaves the list; paging comments or threads beyond one query; changing list rows or their review summaries; showing bodyless BitBucket approvals in the conversation (BitBucket approvals are not comments).

## Decisions

### D1. Newest-first windows with totals, not paging

The query asks for the newest entries of each list (`last:`) and each list's `totalCount`. The detail carries how many conversation entries (comments, reviews, thread replies) and threads it could not include, and the view says so.

- *Rejected: page every list with follow-up queries.* Each page is another request against the hourly detail budget, spent exactly on the busiest pull requests, and the *GitHub Detail Reads* requirement fixes the read at one query plus file pages.
- *Rejected: keep `first:`.* It keeps the oldest entries, so the activity a returning reviewer needs is what disappears.

### D2. A thread keeps its first comment and its newest replies

Each review thread asks for two aliased windows of its comments: `root: comments(first: 1)` and `latest: comments(last: 49) { totalCount … }`, merged by id. A long thread then keeps the question it answers and its latest replies; the replies in between are counted.

- *Rejected: `comments(last: 50)`.* A 60-comment thread would lose its opening comment, which is what makes the rest readable.

### D3. Reviewers are derived by the service, per provider

`PullRequestDetail` gains `reviewers` (a name and where they stand: approved, changes requested, dismissed or commented) and `awaitedReviewers` (names). GitHub: per author, over all submitted reviews in submission order, the latest approval, request for changes or dismissal wins, else commented; the pull request's author and deleted accounts name no reviewer; awaited are the outstanding review requests for people, bots and mannequins, by login; a team request (or a reviewer kind this version does not know, such as the newer `EnterpriseTeam`) is counted by its `__typename` alone, so the detail carries `awaitedTeams`. BitBucket: participants who approved or requested changes, the author excluded as the list summary excludes them; awaited are `reviewers` who have done neither.

- *Rejected: keep deriving in the frontend from the conversation.* BitBucket approvals are not conversation entries, and awaited reviewers are not in the conversation on either provider.

### D4. State is what the last read saw

`PullRequestDetail.state` is `open`, `closed` or `merged` (BitBucket `DECLINED` and `SUPERSEDED` read as closed; an unknown value reads as open, today's assumption). A pull request that leaves the list is never read again, so its state stays what its last read saw. An immediate action already drops the cached detail and reads again (`pull-request-actions`: *Immediate Pull-Request Actions*); while the pull request is still listed that read sees `merged` or `closed`.

| Last read | Listed | Offered |
|---|---|---|
| open | yes | Merge, Close |
| open | no | nothing; explains it may have been merged or closed, or the review request withdrawn |
| closed | either | Reopen (GitHub only) |
| merged | either | nothing; says it was merged |

- *Rejected: one final-state read after a pull request leaves the list.* It relaxes the snapshot scoping, a deliberate security boundary, and is left for an explicit decision.

### D5. A range thread sits under its last line

A current thread whose start differs from its line renders in the slot of its `line` on its `side` when that line is rendered, as a draft on a range already does and as GitHub shows one. Its heading names the range (`threadPlace` already spells it). Outdated threads, threads with no usable line, and ranges whose last line is not rendered keep the preamble.

- *Rejected: the range's first line.* GitHub and BitBucket place the comment after the last line of the range.

### D6. Bodyless decisions are events, not comments

A GitHub approval, request for changes or dismissal without a body becomes a conversation entry with an empty body. A bodyless `COMMENTED` review is dropped: github.com creates one per inline comment and reply, so keeping them would fill Discussion with empty lines and crowd decisions out of the reviews window. For the same reason reviewers' decisions come from `latestOpinionatedReviews(first: 100)`, not the 50-review window. The conversation renders such an entry as one line: the reviewer, their decision and its time, with no card, no Reply, no Edit and no Delete.

### D7. Teams are counted, not named

Reading any field of a `Team` likely needs the `read:org` scope on a classic token, which the documented `repo` token lacks. GitHub answers a query that asks for a field beyond the token's scopes with `INSUFFICIENT_SCOPES`, which the detail read classifies as unauthenticated, so naming teams would risk breaking every detail read for those tokens. The query reads `requestedReviewer { __typename … on User { login } … on Bot { login } … on Mannequin { login } }` and counts every other type.

- *Rejected: `… on Team { combinedSlug }`.* Useful, but it trades the whole view's availability for a name.
- *Rejected: a REST `requested_reviewers` read.* Another request against the detail budget for one name.

## Risks / Trade-offs

- **Query cost.** 100 threads × (1 + 49) comments is the same order as today's 100 × 50 nodes, well under GitHub's node limit. → Kept at today's magnitudes.
- **Counts can overstate slightly.** A thread's `totalCount` may include the account's own pending comments, which are dropped. → The omitted count is taken before pending comments are dropped, so it counts only comments the query left out.
- **A PR merged elsewhere still reads as open.** → The view no longer offers Reopen or Merge for it once it leaves the list, and says it may have been merged or closed.
