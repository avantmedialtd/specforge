## Context

Both graphical hosts read the same provider summaries. The workspace tree shares a signal line between merged and ordinary rows. The center pane and detached windows share `PullRequestView`.

## Goals / Non-Goals

Detect actionable differences even under collapsed repositories. Preserve tree ordering, structural sharing and the provider read budget. This is local reading state, not an event history or a server-side notification preference.

## Decisions

### Compare summary signals

Compare the current check rollup and review, unresolved thread and open task counts to the last seen values. Use zero for absent review counts. A timestamp also catches title edits and misses some build changes. Fetching detail for every PR would spend the reader's provider budget.

### Share by canonical PR reference

Keep compact baselines in local storage keyed by `referenceKey`, seeded from the tree's snapshots before placement. Refresh the tree on local acknowledgements and other windows' storage events. Component-local state would disappear on collapse and disagree between clones. Using a shared service setting would mix independent browsers' reading state.

```mermaid
flowchart LR
    Snapshot --> Tree
    Tree -->|First observation| Baselines
    VisibleView -->|Acknowledge| Baselines
    Baselines -->|Compare| Tree
```

### Acknowledge in the PR view

Record the displayed row when visible, including on return from a hidden tab. Click handlers would miss direct navigation and could acknowledge an opening that never happened. Use a passive accent badge in the title line's metadata slot, outside the typeahead label and tab order. In the signal line the badge wrapped onto a line of its own on busy rows.

## Risks / Trade-offs

- Storage may be unavailable or damaged → fall back to an empty or session-local baseline and bound retained history.
- Summary counts miss comment edits or a transition back to the previous value → describe differences in reported signals only, without implying a count of unread comments.
