# Show the Change's Tasks on a Pull Request

## Why

A pull request that carries an OpenSpec change often lands with some of the change's tasks still open. Today the reviewer learns that only by opening the Change tab and scrolling past the proposal and the design to `tasks.md`. Whether the work is finished, and what is left, is one of the first things a review needs.

## What Changes

- The header's status line gains a Tasks item beside Checks and Reviews: a meter and "12 of 20 done", summed over the changes the pull request touches. It leads to the Tasks tab.
- The workspace gains a Tasks tab after Files, offered while a touched change lists a `tasks.md`, carrying the count as Files carries its own: per change, the count, every task under its group's heading, the finished ones ticked and dimmed, and a control that opens the change's `tasks.md` in the Change tab.
- A `tasks.md` that did not arrive whole in the diff is read when the pull request opens rather than when the Change tab first shows, for at most four changes; a pull request touching more offers the rest on request. The read is the one the Change tab would have sent, and is sent once for both.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pr-review-workspace`: a Tasks tab and the header show the tasks of the changes a pull request touches; the Change tab shares its reads with them.

## Impact

Frontend only: `src/pullRequestChange.ts`, a reads hook lifted out of `PullRequestChangeTab.tsx`, a new tab in `PullRequestView.tsx` and `pullRequestWorkspace.ts`, and styles. No new command, setting or provider endpoint. Opening a pull request whose `tasks.md` is modified now sends one file text read it used to send only on the Change tab's first visit; it counts against the detail budget as before.
