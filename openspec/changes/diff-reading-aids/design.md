## Context

`DiffView.tsx` renders every diff through one component tree. Highlighting (`src/diffHighlight.ts`) runs `lowlight` once per hunk side and splits the result into per-line token trees. Side by side pairs a run of removed lines with the run of added lines that follows (`splitRows` in `src/diffLayout.ts`). The layout choice is per-surface view state in `localStorage` (`specforge.diffLayout`). Under host-selected visibility (`selection`), every `FileSection` renders, the unselected ones `hidden`.

## Goals / Non-Goals

**Goals:** see the changed words of a changed line, wrap long lines on request, and build only the sections the reader has opened.

**Non-Goals:** character-level emphasis inside words, emphasis across non-adjacent lines (moved code), a wrap setting shared across surfaces, windowing within a file (declined before).

## Decisions

### D1. Word pairs come from side by side's own pairing

A removed line and an added line are compared only when `splitRows` would put them on one row. The comparison tokenizes both lines into words, runs of whitespace and single punctuation characters, and takes an LCS over the tokens. The differing tokens become emphasis ranges. A pair is left unemphasised when either line passes 500 characters or 200 tokens, or when more than 60% of the longer line differs, since there the emphasis would be noise.

$$\text{emphasise} \iff \max(|a|,|b|) \le 500 \;\wedge\; \text{tokens} \le 200 \;\wedge\; \frac{\text{differing chars}}{\max(|a|,|b|)} \le 0.6$$

- *Rejected: a character-level diff.* It lights up scattered single letters in renamed identifiers, which reads worse than whole words.

### D2. Emphasis is an overlay on the highlighted tokens

`diffHighlight.ts` gains a pure function that splits a line's token tree at the emphasis range boundaries, wrapping each emphasised piece in a span with a class. Syntax colours stay. Copy text is built from the model, never the DOM, so it is unchanged.

### D3. Wrap is view state beside the layout

`specforge.diffWrap` holds `on` or nothing. It is read when a diff opens, written on change, and applied at once in the view where it changes, with the same best-effort rules as the layout. It never goes into the Address. Wrapped code uses `white-space: pre-wrap` and `overflow-wrap: anywhere`. The number gutter and the marker align to the first visual line. Side by side, each half wraps within its own column.

- *Rejected: an application setting.* It would leak between the desktop and every browser sharing a served instance, the reason the layout is per-surface too.

### D4. Mount on first selection, keep forever

`DiffView` keeps a set of keys that have been selected or revealed. Under `selection`, a `FileSection` renders only for keys in that set, and a key is never removed: a new `files` array keeps it, and a key the new model lacks simply renders nothing, so a re-read after a push never drops a shown file's unsent reply or edit.

- *Rejected: unmount on deselect.* That would drop the loads, folds and editors the requirement retains.

## Risks / Trade-offs

- **Emphasis cost.** An LCS per pair is quadratic in tokens. → The 200-token cap bounds each pair, and the result is memoised with highlighting.
- **A file revealed by a jump before it was shown.** → Revealing selects first, which mounts it, and the jump waits a frame as it does today.
- **Wrap and sticky line slots.** → Unified line slots are already pinned to the visible width (`diff-view`: *Unified Line Slots Keep the Visible Width*), so wrapping changes no slot geometry.
