# Diff Reading Aids

## Why

Three things make a changed line harder to read than it needs to be, in both diff hosts (the pull-request view and commit detail), plus one cost in the pull-request view:

- A one-word edit in a long line shows as a whole removed line and a whole added line, and the reader has to find the difference by eye. GitHub and BitBucket highlight the changed words.
- Code renders with `white-space: pre`. A long line, such as a Markdown paragraph, a minified asset or a long string, scrolls sideways out of view, with no way to wrap it.
- The pull-request view shows one file at a time but mounts every file's section at once, hidden. A 300-file pull request builds 300 sections (and their highlighting) before the reader has looked at one.

## What Changes

- **Changed words are emphasised.** Within a run of removed lines followed by added lines, lines are paired as side by side pairs them, and the words that differ between a pair get a stronger tint, on top of syntax highlighting, in both layouts. Pairs too different or too long are left alone.
- **A wrap toggle.** "Wrap lines" sits beside the layout choice in the diff toolbar. It is per-surface view state, like the layout (`specforge.diffWrap`), off by default. Wrapped lines keep their numbers and markers on the first visual line.
- **Files mount when first shown.** With host-selected visibility, a file's section mounts the first time it is selected or revealed, and then stays mounted so its loads, folds and editors survive, as today. Files never shown are not built.

```mermaid
flowchart LR
    S[Select file] --> M{Mounted before?}
    M -->|no| B[Build section once]
    M -->|yes| K[Show kept section]
    B --> K
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `diff-view`: word-level emphasis within paired changed lines; a per-surface line-wrap choice; under host-selected visibility, sections mount on first selection and are retained.

## Impact

- Frontend only:
  - New `src/wordDiff.ts` (tested), `src/diffLayout.ts` (wrap storage, beside the layout's), `src/diffHighlight.ts` (overlay of emphasis on highlighted tokens), `src/components/DiffView.tsx`, `src/styles/base.css`, and the theme files for one emphasis token pair per scheme.
  - `src/CLAUDE.md`'s note on hidden sections.
  - Stories.
- No Rust, IPC, provider read or setting.
- Unchanged: copy text (emphasis and wrapping never change what is copied), hunk folding, line slots and actions, and the layout fallback.
