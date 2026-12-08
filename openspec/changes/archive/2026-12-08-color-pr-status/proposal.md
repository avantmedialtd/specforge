# Make Pending Checks Visible

## Why

The spinning half-disc beside a pull-request number is too small to identify at a glance.

## What Changes

Show `Pending` in accent ink wherever the graphical interface shows pending pull-request checks.

```mermaid
flowchart LR
    Checks[Pending checks] --> Label[Static colored Pending label]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `github-pull-requests`: Give pending checks a visible word and color.

## Impact

The shared indicators in `src/components/PullRequestSignals.tsx`, `src/components/PullRequestChip.tsx` and `src/styles/base.css` change. Passing and failing checks, provider data and terminal rendering stay as they are.
