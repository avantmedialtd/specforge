# Mark Viewed From the Tree, and Move On

## Why

Reviewing a pull request file by file took two actions per file: mark it viewed, then step to the next. The file tree showed each file's review state as an icon that looked pressable and was not, and only the `v` key marked and moved on. The reader asked for the tree's mark to be a control and for marking a file viewed to move to the next file still to review.

## What Changes

- The review-state icon on a file's row in the tree becomes a control: a click marks that file viewed, or unmarks a viewed one, without selecting it. It is a pointer's shortcut, so it adds no Tab stop, and the icon of a skipped file or of unknown progress stays passive.
- Marking the file being read viewed selects the next unreviewed file, the one Next would go to, whichever control made the mark: the file's Viewed box, its mark in the tree, or `v`. With nothing left to review the selection stays. **This reverses** the rule that only `v` moves on.
- A hunk's mark that completes the file being read moves on the same way, once the progress after it shows the file viewed.
- Unmarking, marking a file other than the one being read, a mark from another window and filtering still never move the selection.
- A file mark in flight shows in the tree as the state it asks for, as the file's own Viewed box already does.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pr-review-workspace`: *Review-Aware File Navigation* (the review-state icon as a control) and *Single-File Review Presentation* (marking advances).

## Impact

- `src/components/DiffView.tsx` (the navigator row and `DiffNavigation.onMark`), `src/components/PullRequestView.tsx` (the advance rule), `src/pullRequestWorkspace.ts` (`reviewFileList` takes the marks in flight), `src/styles/base.css`, and `src/CLAUDE.md`.
- No command, event, setting or stored data changes: the tree's mark calls the existing `set_file_viewed`. Commit detail, which passes no navigation, is unchanged.
