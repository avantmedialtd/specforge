# Align the Pull Request Overview

## Why

The title, tab strip and description start at three different positions on a wide pane. The reviews sentence repeats and wraps in the sidebar, and the merge method looks disconnected from its button.

## What Changes

- Give the header rows, tabs and Overview the same reading-width-aware edges.
- Use a compact review signal in the header and keep the full counts in Reviews. Group the sidebar sections and pair the merge method with Merge, separate from Close or Decline.

```mermaid
flowchart TD
    H[Title, metadata and status] --> T[Tabs and Finish review]
    T --> D[Description]
    T --> S[Reviews, checks and actions]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pr-review-workspace`: Align Overview with the header and make summary and action groups legible across pane sizes.

## Impact

Frontend only: `src/styles/base.css` and `src/components/PullRequestView.tsx`, using the existing review counts and action controls. No Rust, IPC, dependency, provider action or diff layout changes.
