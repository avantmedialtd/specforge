## Context

The workspace tree's rows carry seven kinds of state: a pull request's build, its review, its lifecycle markers, its news, a change's task progress, working-tree state, and time. Before this change three of them shared the dot, two shared a green check-like mark, and the build alone had three forms. The marks are shared with the pull-request view's header and the change header's chip through `PullRequestSignals.tsx`.

## Goals / Non-Goals

**Goals:**
- One form and one position per kind of state, so a column of rows can be scanned for one thing.
- No state told from another by colour alone.
- A failing build findable from the repository row.

**Non-Goals:**
- A default-branch build status: the providers' snapshots carry checks for pull requests only.
- Changing the review cell, the markers, the Updated badge or the target branch.
- The terminal frontend and the Dashboard.

## Decisions

- **Provider glyphs for the build** (check, cross, ring around a dot) rather than words or dots. They are what GitHub and BitBucket draw, the three shapes differ without colour, and a glyph is narrow enough to own a fixed slot. The header, which has room, keeps the word beside the glyph.
- **The build ends line 1.** Line 2's leading cells vary from row to row (number, target, markers, review), so anything among them has no fixed x. Line 1's trailing edge is the one place every pull-request row has free. The favorite toggle is rendered before the row's meta on a two-line row so a merged row's mark lands on the same edge as a plain row's.
- **The full meter replaces the disc on tree rows.** Alternative considered: keep the disc and rely on position to tell it from the build check. Rejected: on a merged row the two sat an inch apart in the same green. With the meter, a row's tasks are one mark in every state. The colour-independent signal the disc gave is kept by never drawing an unfinished meter past 88% of the track, so only a finished one is full; the completion rail still reinforces it. The disc stays on surfaces with no build mark.
- **Only failing builds roll up.** Passing and pending ask for nothing; rolling them up would put a mark on most repository rows.
- **The rollup is its own unboxed figure**, not a tint on the pull-request count: "✗ 4" on the count read as four failing where two of four were.
- **A complete fill outranks the themes' in-progress fill by specificity** (`.task-progress.task-progress--complete > .task-progress-fill`), since four themes restyle the in-progress fill behind a `[data-theme]` prefix and no theme file needed a new rule or token.

## Risks / Trade-offs

- The build mark and the Updated badge both sit on line 1 and cost the title width in a narrow sidebar → the title already ellipsizes and the tooltip carries it whole.
- A 95% meter is drawn at 88% → the exact count stays in the tooltip and the `progressbar` attributes.
- Forge's accent (pending) and warn (failing) inks are both warm → the shapes differ, which is the rule the marks are held to.
