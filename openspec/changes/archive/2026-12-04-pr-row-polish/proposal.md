# Quieter Pull-Request Rows in the Workspace Tree

## Why

A pull-request row in the sidebar is hard to read at a glance. Every unreviewed pull request carries `✓0 ✗0 ○0`, three zeros that say nothing. Draft, Conflicts and the uncommitted-spec state are all outlined boxes, beside the boxed branch chips of the rows above, so nothing stands out. The zeros and boxes push a merged row's status onto a third line. A glyph runs into its count (`✓2`), and a near-full task meter in a loud theme accent is the heaviest mark in the column.

## What Changes

- **The review cell shows only counts that are not zero**, and nothing when nobody has reviewed. An absent review summary still reads "?".
- **A glyph sits a little apart from its count**, in the review cell, the task count and the conversation count.
- **Draft and the uncommitted-spec state are plain labels.** Conflicts keeps its outline: it is the one marker that asks for action.
- **The task meter is slimmer**: the same outlined track, 4px high all told.

With the zeros and boxes gone, a typical merged row fits on two lines again.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `github-pull-requests`: the review cell leaves out zero counts, and is absent with no reviews.
- `bitbucket-pull-requests`: the same.
- `spec-browser`: the draft marker and the commit-state label lose their outlines.

## Impact

- `src/pullRequestSnapshot.ts`, `src/components/PullRequestSignals.tsx`: the review cell's counts.
- `src/components/WorkspaceTree.tsx`: the commit-state label.
- `src/styles/base.css` and three theme files: the treatments. The pull-request view's header and the change header's chip share them, so they change with the row.
- Frontend only. No command, event or stored state changes.
