# Compact Change Rows and No Second-Level Indent

## Why

Most change rows in the sidebar are a single worktree with a committed spec, and their second line holds nothing on its leading edge: a progress meter and a time sit alone at the far end of an otherwise empty line. The row spends a full line saying what fits beside its title. Second-level rows are also indented beneath their repository, which costs every title 20px of a narrow pane now that each row already leads with a glyph and a rail that say what it is and whose it is.

## What Changes

- A change row with nothing for line 2's leading edge and no status chip is one line: its progress meter (or completion ✓) and relative time end line 1. A row with an instance count, a flat-workspace identifier, a divergence label or an uncommitted spec state keeps two lines.
- On a one-line row the favorite toggle's slot sits before the status, so the time ends on the edge every other row's time ends on.
- Second-level rows (change, pull-request and merged rows) are not indented: their glyph starts on the edge the repository row's swatch slot starts on.
- The rail, the completion wash, selection and hover apply to a change row in either form.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `spec-browser`: *Two-Line Change-Row Layout* gains the one-line form and drops the second-level indent.

## Impact

- `src/components/WorkspaceTree.tsx`, `src/styles/base.css`, and the tree's tests.
- No command, event, setting or Rust code changes.
