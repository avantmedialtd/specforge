# Sidebar Critique Fixes

## Why

Four critics reviewed the workspace tree after the spacing, glyph and compact-row passes. They agreed that the cramming was gone and that what was left was a weak hierarchy and marks whose loudness ran against their urgency:

- a repository's name was lighter than the titles beneath it, and the two levels started on edges two pixels apart;
- a change row's time left its column whenever a label followed it, and the progress meter sat in three places;
- failing and passing checks were one dot in two colours, a finished change was washed green across its whole row, and in Forge and Folio a selected row was a fill one step from hover;
- a pull-request row's author wrapped the signals to a third line at arbitrary points, and "Review" and "Conflicts" had different shapes in three themes;
- a repository's change count was a bare number and its two working-tree marks were 4px dots told apart by colour;
- a flat-workspace change's identifier was cut to fourteen characters on a line it had to itself;
- every change row was announced with the word "Favorite", a completed change was announced as nothing, the focus ring was clipped, and one key press hid a repository with no way back;
- nothing in the tree could be narrowed;
- the specs and comments still described a chevron, an indent and a disclosure parent that no longer exist.

## What Changes

- **Hierarchy.** A top-level row's name is set heavier than the rows beneath it and both levels' labels share one edge. **BREAKING (visual):** the circular colour swatch is replaced by a glyph drawn in the workspace's colour (the repository mark, a folder for a flat workspace, the provider's mark for an other repository), muted when no colour is set, because circles in the tree are status marks. The rows of a workspace with no colour take a neutral rail.
- **Status has one place.** A change row's divergence and uncommitted-spec labels move to line 2's leading edge; the trailing edge is the meter or the completion mark, then the time, which ends the line on every change row and on a merged row. A time within the last hour is set in the primary ink.
- **Loudness follows urgency.** Failing checks read "Failing" in the warning ink, pending checks "Pending" in the ink of the line, passing checks stay a dot. **BREAKING (visual):** a completed change row keeps its rail and disc and loses its green wash. Forge and Folio give the selected row a neutral edge.
- **Pull-request line 2.** The author is the last cell and the one that gives up width. "Review" and the Updated badge take the pill shape "Conflicts" has in Forge, Folio and Caribbean. A stale row steps down to the muted ink and an italic instead of fading under the legibility floor.
- **Repository header.** The change count leads with the document glyph and is named in words; the working-tree marks are a ring and a filled dot.
- **Flat-workspace identifier.** No fourteen-character cap; it gives up width only when the line is full.
- **Accessibility.** Every row is named by its label and its status in words; the focus ring is drawn inside the row; a hidden repository can be shown again from a line beneath the tree, focus stays where the hidden row was, and the shortcut is announced on the row.
- **Filter.** One text field above the tree narrows it to matching changes and pull requests.
- **Leftovers.** Spec text and comments that described the chevron, the indent, the colour dot and the disclosure parent are corrected.

Not changed, and why: the order of rows (specified as independent of time, and the filter and the recent-time ink answer the need); the "?" of an unknown review state (both provider specs require an unknown treatment that is not an absent cell); a link between a change and a pull request that share no branch (nothing but their titles relates them).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `spec-browser`: top-level row presentation, working-tree indicators, the favorite toggle's slot, change-row layout, pull-request row content, the merged row's status order and hiding an other repository change; a tree filter and row accessible names are added.
- `visual-identity`: the selection model, the progress meter's edge and one phrase of the row rhythm change; *Completed-State Styling* is replaced by *Completion Styling*, which has no wash, and the one reference to it is renamed.

## Impact

- `src/components/WorkspaceTree.tsx`, `PullRequestSignals.tsx`, `changeMarks.tsx`; new `src/treeFilter.ts`.
- `src/styles/base.css` and the Forge, Folio and Caribbean theme files.
- `PullRequestSignals` is shared, so the pull-request view's header shows "Failing" as the tree does.
- Frontend only: no command, event or Rust change.
