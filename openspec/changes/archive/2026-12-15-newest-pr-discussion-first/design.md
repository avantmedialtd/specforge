## Context

`reviewerStates` reads the general conversation from oldest to newest to find each reviewer's last decision. Files also uses the thread list for navigation.

## Goals / Non-Goals

Give Discussion its own reading order while preserving the shared detail and existing thread structure.

## Decisions

### Sort only the displayed lists

Sort copies by descending post time, preserving input order on ties. Changing the service order would also change reviewer state. CSS reversal would leave keyboard navigation out of sync with the screen.

### Use the latest posted comment for each thread

Use the largest timestamp across the root and replies. Sorting only by the root would bury recent replies. Drafts have no effect on order.

## Risks / Trade-offs

An unreadable timestamp could hide a recent thread. Use zero for missing times so any dated comment still counts.
