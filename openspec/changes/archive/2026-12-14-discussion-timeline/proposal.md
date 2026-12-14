# Discussion Timeline

## Why

Discussion draws every conversation entry as the same bordered card, with its
time at the pane's far edge and a row of outlined buttons under each. On a pull
request with thirty long comments from one author the page is a wall: nothing
says where one comment ends and who wrote the next, a resolved comment is a box
that says only "Resolved", and the review threads the tab's count names sit
below all of it with no way to reach them but scrolling.

## What Changes

- **The conversation reads as a timeline.** Each comment is its author's
  initials on a rail beside a heading (name, verdict, time, in one line) and a
  body held to a readable measure, with no box of its own. Reply, Edit, Delete
  and Resolve are text controls under the body, as BitBucket and GitHub draw
  them.
- **A folded comment says how it begins.** A resolved comment's heading keeps
  the first line of its body as plain text, so the reader can tell which
  comment it is without opening it. Resolved comments in a row close up.
- **A way to the review threads.** While the pull request has review threads,
  Discussion opens with one control that moves to the thread index and names
  how many threads are unresolved.
- **A thread is one card.** In the thread index and in Files, a thread is a
  card holding its comments; the index entry's heading strip carries its place
  and its state as chips, and an unresolved thread is marked at its leading
  edge.

No command, event, provider read or stored state changes: this is markup and
styles over the same data, in all six themes.

## Capabilities

### Modified Capabilities

- `pr-review-workspace`: two added requirements, *A Folded Comment Keeps Its
  First Line* and *Discussion Offers a Way to Its Threads*.

## Impact

- `src/components/PullRequestComment.tsx`, `PullRequestConversation.tsx`,
  `PullRequestDiscussion.tsx`, `src/pullRequestView.ts`, `src/styles/base.css`.
- Files shares `CommentBlock`, so inline threads take the same comment layout.
