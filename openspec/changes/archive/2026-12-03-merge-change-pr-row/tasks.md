## 1. Model

- [x] 1.1 Add `merged` to `BranchGroup`; set it, and clear `heading`, in `branchGroups` for a worktree's group of one single-instance change and one openable pull request
- [x] 1.2 Add `mergedRowTitle`: the pull-request tooltip, then the branch and the change
- [x] 1.3 Unit tests for the rule's positive case and each excluded case

## 2. Tree

- [x] 2.1 `Row`: `aliasId`, selected under either id, exposed as `data-alias-id`; `rowById` matches it
- [x] 2.2 Extract the pull-request signals and the row time so both rows share them
- [x] 2.3 `MergedRow`: pull-request line 1 and opening, change status on line 2's trailing edge, later-of-two time, favorite and completion rail
- [x] 2.4 Render it in place of the group's rows; no heading; spacing after another group; signals-only stale treatment
- [x] 2.5 Markup tests for the merged row and for the groups that stay unmerged

## 3. Verify

- [x] 3.1 Type-check, lint and the frontend test suite
- [x] 3.2 Look at a merged row in the running app on real data
