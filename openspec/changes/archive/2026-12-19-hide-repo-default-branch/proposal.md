# Drop the default branch from the repository row

## Why

Every repository row in the workspace tree carried its default branch as a chip. It is almost always `main` or `master`, it says nothing about the work under the row, and it took room from the repository's name and counts.

## What Changes

- A top-level repository row no longer shows its default branch, and its accessible name no longer says it.
- A pull-request row still names its target only when that is not the repository's default branch. The rule is unchanged; its rationale no longer rests on the top-level row naming the branch.
- The default branch is still resolved and still decides divergence labels and the pull-request target rule.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `spec-browser`: *Tree Row Accessible Names* drops the default branch from a top-level row's status; *Pull-Request Rows in the Workspace Tree* rewords why a pull request into the default branch names no target.

## Impact

`src/components/WorkspaceTree.tsx`, `src/styles/base.css`, and the tree's markup tests. No Rust or wire-shape change.
