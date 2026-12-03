# Merge a change and its pull request into one sidebar row

## Why

A piece of work that has both an OpenSpec change and an open pull request takes three stacked items in the workspace tree: a branch heading, the change's row and the pull request's row. When the branch, the change and the pull request are all named after the same work, the three say one thing three times, and the tree is a third longer than what it lists.

## What Changes

- Where a branch group holds exactly one single-instance change and exactly one pull request that can be opened, the tree draws them as **one merged row**. The heading, the change row and the pull-request row are not drawn.
- Line 1 of the merged row is the pull request's glyph and title. Line 2 leads with the pull request's number and signals and trails with the change's status: progress or the completion mark, one time (whichever of the two moved last), the divergence label and the uncommitted-spec chip.
- Activating the row opens the pull request. The change is reached from the pull-request view's header, which already links to it.
- The row keeps the change's favorite toggle and completion rail, and is the selected row whether the address names the pull request or the change.
- The branch is no longer on screen for such a group; the row's tooltip names it, with the change's name.
- Every other group is unchanged: two pull requests, two changes, a change living in several worktrees, or a branch that is not checked out keep a heading and a row each.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `spec-browser`: adds *Merged Change and Pull-Request Row*; *Workspace Tree Hierarchy*, *Branch Groups in a Repo Group* and *Pull-Request Rows in the Workspace Tree* each gain the exception it makes.

## Impact

- `src/pullRequestTree.ts`: `BranchGroup.merged`, decided in `branchGroups`; `mergedRowTitle`.
- `src/components/WorkspaceTree.tsx`: `MergedRow`; `Row` gains an alias id for selection and reveal.
- `src/styles/base.css`: spacing above a merged group, and the stale treatment for its signals.
- Desktop application and browser skin (one frontend). The terminal frontend's tree is not changed.
- No Rust, IPC or settings change.
