# Compact One-Sided Diff Gutter

## Why

A newly added file reserves a full column for old line numbers even though every entry is empty.

## What Changes

Use just the populated number column in a unified diff consisting entirely of additions or removals.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `diff-view`: Size unified gutters to the sides present in the file.

## Impact

`src/components/DiffView.tsx` and `src/styles/base.css` change unified row layout without changing the diff model or copy output.
