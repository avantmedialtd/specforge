## 1. Hierarchy and edges

- [x] 1.1 Set a top-level row's name heavier than second-level titles
- [x] 1.2 Lead a top-level row with a glyph in the workspace's colour, in the box every row's glyph fills (`--row-lead`), in place of the circular swatch
- [x] 1.3 Give the rows of a workspace with no colour a neutral rail

## 2. Change-row status

- [x] 2.1 Move the divergence and spec-state labels to line 2's leading edge; end every change row and merged row with meter or mark, then time
- [x] 2.2 Set a time within the last hour in the primary ink
- [x] 2.3 Give the spec-state and divergence labels tooltips

## 3. Loudness

- [x] 3.1 Word failing checks, quieten pending ones
- [x] 3.2 Drop the completed row's wash; keep the rail and disc
- [x] 3.3 Give Forge and Folio a selection edge
- [x] 3.4 Strengthen the progress track's edge

## 4. Pull-request rows and the repository header

- [x] 4.1 Make the author the last, shrinking cell of line 2
- [x] 4.2 Give "Review" and the Updated badge the conflict marker's shape in Forge, Folio and Caribbean
- [x] 4.3 De-emphasise a stale row without fading its text
- [x] 4.4 Lead the change count with a glyph and name it; draw the working-tree marks as a ring and a dot
- [x] 4.5 Remove the flat-workspace identifier's width cap

## 5. Accessibility

- [x] 5.1 Name every row by its label and its status in words
- [x] 5.2 Draw the row's focus ring inside it
- [x] 5.3 Report a hide beneath the tree with Undo, keep focus where the row was, announce the shortcut on the row

## 6. Filter

- [x] 6.1 Add `src/treeFilter.ts` and its tests
- [x] 6.2 Render the filter field above the tree, with ArrowDown and Escape

## 7. Leftovers and verification

- [x] 7.1 Correct comments that describe the chevron, the indent and the colour dot
- [x] 7.2 Cover the new markup in `WorkspaceTree.test.tsx`
- [x] 7.3 Check the tree in the Storybook Dashboard story in Forge light and dark, with a selected, a focused and a filtered state
