# Sidebar Row Glyphs and Always-Open Repositories

## Why

A pull-request row in the sidebar leads with a glyph and a change row beside it leads with nothing, so two rows of one list start on different edges and only one of them says what it is. Every top-level row also carries a disclosure chevron that hides its rows for the session. It is not used: a repository that is in the way is unregistered, and an other-repository row is hidden, so the chevron only spends the row's leading 14px and the keyboard's Enter, Space and arrow keys on a second, weaker way to do the same thing.

## What Changes

- A change row leads line 1 with a document glyph, in the place and at the weight of a pull-request row's glyph. A merged row keeps the pull-request glyph.
- **BREAKING** A top-level row no longer has a disclosure chevron or any disclosure state: it always shows the rows beneath it. Nothing is exposed as expanded or collapsed.
- The swatch leads a top-level row, and a second-level row's glyph starts on the edge its top-level row's label starts on. A top-level row with no swatch keeps the slot empty, so every top-level label shares one edge.
- Keyboard: ArrowRight on a top-level row steps to its first row and ArrowLeft on a second-level row steps to its top-level row, as before; neither opens or closes anything. Enter and Space on a repository or workspace row select it and open the file browser, as a click always did; on an other-repository row they do nothing.
- A navigation reveal selects and scrolls to the addressed row. It has nothing left to open.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `spec-browser`: the workspace tree's hierarchy, keyboard model, change-row layout, pull-request rows and other-repository rows lose disclosure; change rows gain a glyph.
- `view-routing`: a reveal selects and scrolls to a row and opens nothing; disclosure is no longer an interaction to exclude from history.

## Impact

- `src/components/WorkspaceTree.tsx`, `src/components/icons.tsx`, `src/styles/base.css`, and the tree's tests.
- No command, event, setting or Rust code changes. The unread `collapsedTreeNodeIds` / `expandedTreeNodeIds` settings fields stay, so an older settings file still parses.
