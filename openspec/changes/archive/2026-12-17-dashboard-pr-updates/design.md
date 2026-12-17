# Design

## Context

`WorkspaceTree` and `WaitingOnYouCard` each subscribe to the same PR baselines. The sidebar strip is rendered by `App`, even while Dashboard is unmounted.

## Goals / Non-Goals

Keep one definition of unseen activity and one acknowledgement path. Avoid a new time window, polling loop or notification store.

## Decisions

### Share the marked rows

Lift the baseline subscription and memoized queue to `App`. Select updates before applying the queue's action filters. Counting rendered tree rows instead could count multiple clones and would miss unplaced PRs.

```mermaid
flowchart LR
    S[Snapshots and baselines] --> Q[Marked rows]
    Q --> W[Waiting on you]
    Q --> U[Recently updated]
    U --> B[Badge]
```

### Separate activity from action

Reuse the queue row control in a separate panel with visible update reasons. Moving updated PRs out of the action groups would hide outstanding reviews. Use provider timestamps for ordering only: a timestamp cutoff misses build changes and can flag metadata edits.

## Risks / Trade-offs

- A PR can serve both purposes → scope focus restoration to each panel, and keep activity reasons distinct from action labels.
- A stale provider can retain news → reuse stale row styling and the existing provider notice.
