## Context

The Files tab is the review's working surface: one selected file, the toolbar's Previous/Next, the navigator, and (in the identity row above it) Finish review. Counts come from one service read, `ReviewProgress` (`total`, `viewed`, `skipped`, `changedSinceViewed`), but each surface words them its own way (`progressWords`, the tab's `fileTab`, the toolbar's position, the sheet's inline template). Line actions are host-supplied buttons that `DiffView` places in each line's gutter (`lineActionBox`), each a native Tab stop.

## Goals / Non-Goals

**Goals:** one count model with one verb; Finish review reachable while reading; focus never dropped to the body by a selection move; a keyboard path through a diff that costs one Tab per file.

**Non-Goals:** relabelling "Next unreviewed" (declined before); changing the navigator's matching count; new commands or settings; keyboard shortcuts outside the pull-request view.

## Decisions

### D1. One count model, one module

A pure `fileCounts(detail, progress)` in `src/pullRequestView.ts` returns the listed, unlisted, to-view, viewed, skipped, left and changed-since-viewed counts, and every surface words them from it:

$$\text{toView} = \text{listed} - \text{skipped}, \qquad \text{left} = \text{toView} - \text{viewed}$$

| Surface | Progress known | Progress unknown |
|---|---|---|
| Files tab | `1/5`, or the completion mark | total changed files, `44` |
| Header | `1 of 5 files viewed · 2 skipped` | nothing |
| Toolbar | `4 left`, or `All viewed` | nothing |
| Sheet | `1 of 5 files viewed · 4 left · 2 skipped` | "Review progress unavailable." |

- *Rejected: keep the toolbar's position ("File 3 of 7").* Its denominator counts skipped files. It says where the reader is, which the tree already marks. "4 left" says how far the reader has to go, in the same terms as every other count.
- *Rejected: keep both the total and the figures on the tab.* Two numbers on one tab are what read as a contradiction. The total stays in the tab's accessible name and tooltip.

### D2. Finish review moves into the tab bar

The control renders at the trailing edge of `.pr-workspace-bar`, after the pinned title, and no longer in the identity row. The bar is the one part of the header that pins, so the control is reachable at every depth, as *Persistent Finish-Review Sheet* already requires. The pinned title flexes and truncates; the control does not shrink.

- *Rejected: a second copy in the bar shown only while stuck.* Two controls for one sheet would mean two focus-return targets and two live counts.

### D3. Focus follows a selection move only when it would be lost

After a selection change, `PullRequestFiles` checks where focus is. If it is inside the section being hidden, or on the body, focus moves to the newly selected file's heading (`tabIndex={-1}`, named by its path) without scrolling. If it is anywhere else (the tree, the toolbar), it stays where it is.

- *Rejected: always focus the new heading.* That would yank focus out of the tree while the reader walks it, and off the Next button they are about to press again.

### D4. A roving Tab stop over a file's line actions

`DiffView` owns it, so hosts change nothing. After each render of a file section, exactly one of its line-action controls has `tabIndex=0`: the last one focused, else the first. All the others have `-1`. A keydown handler on the section moves focus:

- ArrowUp and ArrowDown go to the previous and next line action in reading order; in side by side they stay on the focused half, since Left and Right are what cross.
- Home and End go to the first and last.
- Side by side, ArrowLeft and ArrowRight go to the other half's action on the same row.

Enter and Space keep the buttons' own activation, which opens the composer. Controls inside threads and drafts keep their own Tab stops.

- *Rejected: focusable line rows plus a `c` key.* The comment button is already the focusable thing on a line, and Enter on it is the standard activation. A second key and a second focus model would add nothing a screen-reader user can't already reach: the line's number cell names its side, number and kind.

### D5. `p` and a key sheet

`reviewShortcut` gains `p`, the previous unresolved thread, the mirror of `n`, wrapping once. `?` opens a dialog listing every key of the view (`j`, `k`, `v`, `n`, `p`, `?`, and the diff's arrows, Home, End and Enter). Escape closes it, and focus returns to where it was. The same guards apply as for the other keys: no modifier other than the Shift that `?` itself needs, nothing while the reader is typing, and nothing while another dialog is open.

## Risks / Trade-offs

- **Hidden total.** A reader who relied on the tab's total now finds it in the tooltip and accessible name. → The header keeps the not-listed count where it is explained.
- **A roving stop in host-supplied content.** `DiffView` sets `tabIndex` on elements a host renders. → It only touches elements inside its own line-action boxes, and a host that supplies none is untouched.
- **Tight phone bar.** Tabs plus Finish review fill a 390 px bar. → The pinned title hides first, and the control keeps its label with the count in a badge.
