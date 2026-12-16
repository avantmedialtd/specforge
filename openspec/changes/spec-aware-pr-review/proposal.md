# Review the Spec Beside the Code

## Why

SpecForge's case is that agent-built work should be reviewed against what was intended. The pull-request view shows a pull request's change only when a local worktree is linked to it, and then only as a link out of the view. A pull request that adds or updates an OpenSpec change already carries the intent: its proposal, design, tasks and spec deltas are among its changed files. Today they show only as diffs of Markdown among the code, and the reviewer has to read the proposal as a column of green lines.

## What Changes

- **The pull request's own change.** The view derives the OpenSpec changes a pull request touches from its changed files:
  - `openspec/changes/<id>/…`;
  - `openspec/changes/archive/<date>-<id>/…` for a change it archives.
  
  This needs no local worktree.
- **A Change tab.** When a pull request touches a change, a Change tab sits after Overview. It renders each of the change's artifacts the pull request adds or modifies, as of the head commit: proposal, design, tasks (with their completion count) and spec deltas. Rendering uses the untrusted pull-request Markdown mode. With several changes, a selector picks one.
- **Each artifact links to its diff.** A "Diff" control on each artifact opens that file in Files.
- **Reading the text.**
  - An added artifact whose lines all arrived in the diff is rendered from them, sending nothing.
  - Any other artifact is read once through the file text read (see `diff-context-expansion`), on opening the tab.

```mermaid
flowchart LR
    F[Changed files] --> D{openspec/changes/<id>/…?}
    D -->|no| N[No Change tab]
    D -->|yes| T[Change tab]
    T --> A[Added, whole in diff → render from hunks]
    T --> M[Modified → one text read each]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pr-review-workspace`: a fourth, conditional tab, Change, between Overview and Discussion, rendering the pull request's own OpenSpec change artifacts.

## Impact

- Frontend only:
  - `src/pullRequestChange.ts` (pure, tested): which changes and artifacts the files name, reconstructing an added file from its hunks, and tasks progress.
  - `src/pullRequestWorkspace.ts` (tabs).
  - A `PullRequestChangeTab` component.
  - `src/components/PullRequestView.tsx`.
  - Stories.
- Builds on the file text read from `diff-context-expansion`. No new command, request kind or Rust change.
- Unchanged:
  - the linked-worktree chip (*Linked Change in the Pull-Request View*);
  - untrusted-content rendering (mermaid stays source, no raw HTML);
  - the terminal frontend.
