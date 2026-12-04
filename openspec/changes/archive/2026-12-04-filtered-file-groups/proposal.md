# Keep file groups under a filter, and list only matches

## Why

Two things in the pull-request file navigator read as bugs in daily review:

- Review file groups disappear as soon as a filter other than All is chosen. A reader who works under Unreviewed, the natural filter for a review and a common default, never sees their groups.
- The tree keeps a row for the selected file even when the filter leaves it out. Marking the last unreviewed file viewed under Unreviewed therefore leaves a reviewed file in a list that should be empty.
- A pull request whose first file is skipped opens on that skipped file, the one file the reader asked not to review.

## What Changes

- With no saved place, the view opens on the first file that is not skipped, in the navigator's section order. A saved place on a skipped file is still restored.
- The navigator shows the group sections (and Skipped) under any filter, each holding its matching files. Only a search lists every match flat.
- Under a search or a filter the tree lists matching files only. A selected file that does not match keeps being shown in the diff and named by the existing "Current file is outside this filter" note, but has no row. With no match the tree is empty beside "No matching files."
- Previous and Next already follow the navigator's section order whenever sections show, so under a filter they now step ungrouped files first, then each group's.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pr-review-workspace`: *File Tree Sections* applies under every filter, and states that the tree lists only matches; *Single-File Review Presentation* opens on the first file that is not skipped.

## Impact

- `src/components/PullRequestView.tsx`: passes the groups whenever no query is entered.
- `src/components/DiffView.tsx`: the navigator no longer keeps the selected file's row outside the matches.
- Frontend only: no command, event, setting or provider read changes.
