## Context

The sticky header and Overview measure the same pane independently. The tab bar also determines jump offsets and covers the macOS drag strip.

## Goals / Non-Goals

Align the reading frame without changing the scroll port, focus order, file viewer width or action state machine.

## Decisions

### Share the width across sibling containers

Use one pane query and shared width values on the existing header and Overview containers. Keep the bar itself full width for the titlebar cover. Sizing the header to the active tab instead would move the tabs under the pointer when switching to Files.

### Distinguish summary from detail

Use the snapshot's nonzero counts for the status shortcut, with words rather than glyphs alone so the decision is legible without a tooltip. Keep all counts together in Reviews. Removing the shortcut would lose keyboard navigation from Files.

## Risks / Trade-offs

- The full reading width uses `none`, not a length. Handle it explicitly and check each reading width.
- Tall check lists can exceed the pane. Keep the side column independently scrollable and test expansion and confirmation at narrow widths.
