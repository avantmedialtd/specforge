## Context

`App` persists sidebar visibility. `SplitPane` unmounts the entire sidebar when hidden, which would also remove important navigation during review.

## Goals / Non-Goals

Start each main-pane review with a visible icon strip on its first frame and preserve explicit hiding. Keep visibility out of routing and provider state.

## Decisions

### Track the active review by reference

Compare the displayed pull request with `sameReference`. A click handler alone misses direct visits and history navigation; comparing address objects would reset a manual restore when spelling is canonicalized. Use no reference when an unaddressed commit or empty change replaces the review.

### Separate automatic collapse from the saved choice

Keep the existing hidden state and shortcut independent. Remember only which review has been manually expanded. Writing collapse to storage would hide the workspace tree on the next launch.

### Render the same sidebar at a fixed compact width

Use the existing buttons with accessible names and titles. Hide the tree, text and quota strips with CSS while collapsed instead of unmounting them, preserving tree state and quota subscriptions. Remove the resize handle and use the compact width for rail constraints rather than overwriting the reader's expanded width.

## Risks / Trade-offs

- A hidden tree cannot scroll to the current selection → run the existing reveal on expansion.
- The commit rail can grow into the space freed for review → clamp the rendered sidebar width on expansion.
