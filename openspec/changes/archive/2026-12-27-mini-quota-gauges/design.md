## Context

The 48px review sidebar fits a 40px ring with room for a short window label and a figure on separate lines.

## Goals / Non-Goals

Make each limit readable without a pointer. Keep the expanded footer, subscription lifetime and review navigation unchanged.

## Decisions

### Reuse the expanded rows

Both providers supply ordered rows to the same gauge. `WindowRow` calculates the figure, fill and time marker once for either presentation. Independent provider-specific rings could drift from the expanded bar's countdown and thresholds.

### Put each reading inside a ring

Unlabelled bars require remembering the window order. A label and percentage side by side can wrap in some themes. A ring gives each figure its own line and keeps the time marker separate from the text. Draw its arc clockwise from noon and rotate a tick around the same centre for elapsed time. Leave segment divisions to the expanded bar to keep the small arc legible.

## Risks / Trade-offs

- Long model names can overflow → truncate the visible label and preserve the full text in the accessible name and tooltip.
- Extra windows increase the height → allow vertical scrolling in a short collapsed sidebar so every control and gauge stays reachable.
