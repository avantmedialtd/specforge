# Say What Changed on a Pull Request

## Why

The tree's "Updated" badge compares checks, approvals, requested changes, pending reviews, unresolved conversations and open tasks. Two common kinds of news change none of them:

- a push of new commits;
- a reply in a thread that was already unresolved.

When the badge does show, it says only "Feedback updated". Once the reader opens the pull request, nothing points at the files a push changed since they last viewed them, though review progress already knows which those are.

## What Changes

- **Rows carry the head commit and counts.** Each provider's list read already returns them:
  - GitHub rows gain the head commit (`headRefOid`), the number of commits and the number of comments (`totalCommentsCount`: conversation and review comments) from the poller's one query, at no extra cost.
  - BitBucket rows gain the head commit (`source.commit.hash`) and `comment_count` from the listing they already read.
- **The badge says what is new.** It also compares the head commit and the comment count. On hover, and to assistive technology, it names the news: "2 new commits · 3 new comments · Build updated". BitBucket says "New commits", since its listing carries no commit count.
- **Changed files are one click away.** When a pull request opens with files changed since the reader viewed them, Files shows a notice, "3 files changed since you viewed them", with a Show them control. The control applies the Changed since review filter and selects the first such file. Opening never switches tab or filter by itself.

```mermaid
flowchart LR
    P[Poll] --> R[Row: head, commits, comments]
    R --> B{Differs from baseline?}
    B -->|yes| U["Updated: 2 new commits · 3 new comments"]
    U -->|open| N["3 files changed since you viewed them → Show them"]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `github-pull-requests`: rows carry the head commit, commit count and comment count.
- `bitbucket-pull-requests`: rows carry the head commit and comment count.
- `spec-browser`: the Updated badge also compares commits and comments, and names what changed.
- `pr-review-workspace`: Files offers the changed-since-viewed files on opening.

## Impact

- `crates/openspec-app`:
  - `github.rs`: the query's `Row` fragment gains `headRefOid`, `totalCommentsCount` and `commits(last: 1) { totalCount … }`. Reading each review thread's `comments { totalCount }` instead would add a connection per thread, 100 per row, about 100 points per refresh against today's 4.
  - `bitbucket.rs`: row parsing.
  - `pull_requests.rs`: `PullRequestSummary` gains `headCommit`, `commits` and `comments`.
  - `tests/wire_shape.rs`.
- Frontend: `src/types.ts`, `src/pullRequestUpdates.ts` (signals, baselines and reasons; old baselines still read), the tree badge, `src/components/PullRequestView.tsx` (the notice), stories.
- No new request: the GitHub poller still sends one query per refresh, and BitBucket's listing requests are unchanged. The terminal frontend's rows ignore the new fields.
