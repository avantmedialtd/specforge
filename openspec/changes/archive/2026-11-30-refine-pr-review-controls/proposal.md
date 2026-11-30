# Refine the Pull-Request Review Controls

## Why

The pull-request Files tab drew buttons, passive labels, counts and inputs as the same outlined box at one type size, in six different heights, with its loudest ink on the diff-layout choice. The file tree spent its rows on directories and on a ring for every unviewed file, in a monospace face that cut names short, and on a phone the header wrapped into a stack of uneven boxes. Three independent design critiques agreed on these points.

## What Changes

- Every control in the Files toolbar, the header's actions and the navigator's search and filter takes one height; Previous and Next are a joined pair with the file position as plain text beside them; the layout choice is one segmented control whose chosen segment is a fill, not the loudest block on the page.
- Bordered buttons share one resting treatment: a frame and no fill, filled on hover. The status items (Checks, Reviews, Threads) and the per-file Viewed control join that family, so what is clickable looks it.
- The file tree is set in the interface's typeface at the existing size, in rows of one height. Directories recede, the file being read is a filled row, a viewed file's name recedes and the unviewed ring is faint, so the marks that report something lead. A file group's header is a label over a rule.
- The navigator opens 280px wide instead of 240px, and its search and filter share one row.
- A narrow header (a phone, a narrow pane) keeps each chip on one line with an ellipsis, shows the status items as one joined full-width list, and the base branch never breaks inside its name. Under a coarse pointer the toolbar's controls keep the 44px target.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pr-review-workspace`: the navigator's opening width, typeface and row emphasis, and its controls sharing one row.

## Impact

- `src/styles/base.css`, `src/styles/themes/avant.css`, and the navigator's initial width in `src/diffLayout.ts`. No markup, command, event or setting changes.
- The navigator's opening width, the segmented layout control and the buttons' resting treatment belong to the shared diff view and its classes, so commit detail takes them too.
