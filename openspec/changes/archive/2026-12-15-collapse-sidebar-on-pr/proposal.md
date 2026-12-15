# Collapse the Sidebar When Opening a Pull Request

## Why

The workspace tree takes up space next to the pull request's own file navigator. Starting a review with the tree collapsed gives the diff more room without a manual layout change.

## What Changes

- Collapse the workspace sidebar on entry to a pull request in the main pane, including direct links and history navigation.
- Keep a narrow strip with Expand, Dashboard, Archive and Settings. Readers can expand the workspace tree while reviewing and return to the strip.
- Keep the existing hide/show shortcut and saved visibility independent of collapse.

```mermaid
flowchart LR
    A[Expanded sidebar] -->|Open PR| B[Icon strip]
    B -->|Expand| C[Full workspace tree]
    C -->|Collapse| B
    C -->|Open another PR| B
    B -->|Leave review| A
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `spec-browser`: Add a compact presentation of the visible sidebar for pull requests, including icon-only footer actions.

## Impact

The shared desktop and web shell in `src/App.tsx`, sidebar state and tests in `src/hooks/`, `src/components/SplitPane.tsx`, `src/components/icons.tsx` and `src/styles/base.css` change. The diff navigator, detached windows, routing format, Rust, IPC and dependencies stay unchanged.
