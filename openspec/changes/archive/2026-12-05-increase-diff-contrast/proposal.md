# Increase Dark Diff Contrast

## Why

Tinted lines compete with the code when reading a long dark-mode diff.

## What Changes

Deepen addition and removal tints and brighten source text, including comments, in both diff layouts.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `diff-view`: Increase foreground contrast in the dark scheme.

## Impact

Frontend CSS only: `src/styles/base.css` and `src/styles/themes/*.css`. No changes to light colours, diff parsing or IPC.
