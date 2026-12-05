# Discussion Tab Design

## Context

The tab list, stored selection and section jumps currently assume two panels. In particular, stored `discussion` selections map to `overview`, and a jump to a missing review item opens Overview. Moving the markup alone would leave these paths pointing at the wrong panel.

## Goals / Non-Goals

Keep the selected tab, scroll position and file anchor independent in each presentation. Reuse the existing conversation, thread index and diff; their ordering, filtering, moderation and review actions do not need new implementations.

## Decisions

### Restore the existing tab identifier

Accept `discussion` in the same stored record as `overview` and `files`. A record that still contains `discussion` can resume there without rewriting storage. Keep records already saved as `overview` on Overview: trying to infer which of those readers previously used Discussion would move people unexpectedly.

### Use one unresolved count

Move the existing header indicator to the tab and use the displayed detail's unresolved thread count, with the existing row signal before detail loads. Do not count filtered entries, replies or general comments. Recomputing from the filtered index would let changing a filter change the tab label. Unknown data must not announce zero.

### Route jumps to their owning panel

Keep reviews and checks in Overview. Put the existing discussion component in its own labelled panel, keeping per-tab reading state. An ordinary tab switch retains the reader's filter; it does not force Unresolved. A contextual jump from the index still selects Files; a vanished target reveals the index in Discussion. A second copy in Overview would duplicate focus targets and create two places to maintain the same state.

## Risks / Trade-offs

- **Scroll or focus lands in a hidden panel:** reveal the destination panel before applying the existing section jump; exercise both directions with keyboard navigation.
- **A third tab crowds a narrow pinned bar:** verify at narrow widths with a nonzero badge and Files progress visible; preserve access to all three tabs.
