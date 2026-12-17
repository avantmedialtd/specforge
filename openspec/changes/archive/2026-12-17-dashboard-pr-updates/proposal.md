# Surface Pull Request Updates on the Dashboard

## Why

A passing build or a new comment can go unnoticed: the PR may not need action, and the sidebar hides its tree during review.

## What Changes

- Show recently updated PRs across enabled providers, newest first, with what changed and a direct way to read each one.
- Badge the collapsed Dashboard icon while updates remain unseen.

```mermaid
flowchart LR
    U[Unseen PR updates] --> D[Dashboard list]
    U --> B[Collapsed sidebar badge]
    D --> R[Read PR]
    R -->|Acknowledge| U
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `dashboard`: Add a conditional updates card before Waiting on you.
- `spec-browser`: Signal those updates on the collapsed Dashboard button.

## Impact

Desktop and web frontend only: `src/reviewQueue.ts`, `src/App.tsx`, `src/components/{DashboardView,WorkspaceTree}.tsx`, `src/styles/base.css` and tests. Reuse existing update baselines and navigation. No changes to provider reads, review eligibility, Rust, IPC, dependencies or terminal UI.
