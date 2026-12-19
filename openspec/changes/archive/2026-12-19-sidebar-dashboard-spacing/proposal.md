# Sidebar and Dashboard Spacing

## Why

The sidebar and the Dashboard read as crammed. Tree rows sit 5px apart with their two lines 3px from each other, the last row of a repository rests on the hairline that starts the next one, and the Dashboard's cards are 12px apart with 16px of padding while its sections use three different gaps. Inside a card, the title, the group headings and the rows start on three different edges, and in the browser skin a queue row runs 16px past the card's right edge.

## What Changes

- Tree rows take `--space-2` (8px) vertical padding, `--space-1` (4px) between their two lines, and inline padding that puts their content on the edges the sidebar's Dashboard, Archive and Settings buttons use.
- The rows of an open top-level row end `--space-2` short of the next top-level row's hairline.
- The sidebar's Dashboard, Archive and Settings buttons and the quota strips get a step more room.
- The Dashboard becomes one column with one gap (`--space-5`) between every section; no section sets a margin of its own.
- Cards and haul tiles take `--space-5` padding; a pane 720px or narrower keeps `--space-4` and gives up most of the page's side margin.
- A card's title, group headings and row text share one leading edge; a row's hover wash extends into the card's padding instead of indenting its text.
- A queue row no longer overflows its card (`box-sizing: border-box` on the link form of the row).
- The greeting keeps a 1.2 line height, so a wrapped greeting reads as one block.

No colour, type size, radius, shadow or markup changes, and no theme file changes: every value is structure in `src/styles/base.css`, so all themes take it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `visual-identity`: the tree row's vertical padding moves from 5px to `--space-2`, and the Dashboard's section rhythm and card alignment become requirements.

## Impact

- `src/styles/base.css` only.
- `.tree-row` is shared by the archive and file-browser lists, which take the same padding.
