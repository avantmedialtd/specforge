# Rework the sidebar's status marks

## Why

The sidebar said one thing in several ways and several things in one way. A pull request's build was a green dot when passing and a word when pending or failing, and it floated mid-line behind the number, the target and the review counts, so the builds of a column of rows could not be scanned. A dot meant a passing build on one row, a dirty working tree on another and uncommitted specs on a third. On a row carrying a change and its pull request, a green build dot and the green tasks-complete tick sat side by side. And nothing rolled up: finding the repository with a broken build meant reading every row.

## What Changes

- **One build mark.** A check, a cross or a ring around a dot (passing, failing, pending), each its own shape, replaces the dot and the words "Pending" and "Failing". The tree's rows, the pull-request view's header (which adds the state's word) and the change header's chip draw the same mark.
- **One place for it.** On a pull-request row and a merged row the build mark ends line 1, after the Updated badge, and leaves line 2's cells. The favorite toggle moves ahead of it so the marks share one edge.
- **Failing builds roll up.** A repository row shows a cross and the number of its pull requests with failing checks, before its counts.
- **Tasks are always the meter.** A workspace-tree row shows a finished change as the full meter in the done green and no completion disc, so a check on a row only ever means its build. An unfinished meter is never drawn past 88% of its track. The disc stays where a surface marks completion with a glyph (the Tasks tab, a completed section).
- **Dots mean working-tree state only.** A change row's "modified" / "untracked" label is led by the warn dot its repository row carries for the same thing.
- **A change count of zero steps back**: faint ink, no box, same footprint.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `spec-browser`: adds *Build Mark*, *Failing-Build Rollup on a Repository Row* and *A Count of Nothing Steps Back*; changes where a pull-request row and a merged row state their build, how a change row shows completion, and what leads the uncommitted-spec label.
- `visual-identity`: the task-progress meter gains its complete state and its in-progress ceiling; completion on a tree row is the full meter, not the disc.
- `github-pull-requests`: pending checks are the build mark's pending glyph, not the word "Pending" (the header keeps the word beside it).

## Impact

- `src/components/PullRequestSignals.tsx` (`ChecksMark`), `PullRequestChip.tsx`, `WorkspaceTree.tsx`, `changeMarks.tsx`, `src/styles/base.css`, and their tests.
- Frontend only: no command, event, type or Rust change. The terminal frontend is untouched.
- The Dashboard's "Waiting on you" card groups by failing checks in words and is unchanged.
