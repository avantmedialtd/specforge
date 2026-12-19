# Start the workspace rail at the top-level row

## Why

The repository and folder icons that replaced the swatch circle put a line drawing at the head of every row in the tree: a book on each repository, a document or a pull-request mark on each row beneath it. The leading column became visual noise, and a heading no longer stood apart from its rows.

## What Changes

- A registered top-level row (repository group or flat workspace) leads with no glyph. Its inline-start edge carries the workspace's rail, thickened into a solid bar for the height of the row, continuous with the rail of the rows beneath it. A workspace with no colour takes the neutral rail.
- The row's name starts on the edge the glyphs beneath it start on.
- The repository and folder icons are removed.
- An other-repository row keeps its provider mark and carries no rail.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `spec-browser`: *Top-Level Row Display Name and Swatch* makes the swatch the head of the rail in place of the repository and folder glyphs.

## Impact

`src/components/WorkspaceTree.tsx`, `src/components/icons.tsx`, `src/styles/base.css`, and the tree's markup tests.
