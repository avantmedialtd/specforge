# Choose Ranges on the Lines and Show Suggestions as Changes

## Why

Commenting on more than one line takes a detour: open a comment on the last line, then choose its first line from a "From line" list of numbers, with nothing on the diff showing which lines the comment covers. GitHub and BitBucket let a reviewer drag across line numbers or shift-click a second line, and they highlight the range.

Suggested changes are worse. SpecForge writes a ```` ```suggestion ```` block when the reviewer asks, and reads them in other people's comments, but shows the block as a plain code block. The reader has to compare it with the diff above by eye to see what would change.

## What Changes

- **Drag or shift-click to choose a range.** Dragging from one line's comment control to another's on the same side opens a comment over those lines. With a comment open, shift-clicking another line's control on the same side widens or narrows its range. A range keeps today's limits: new-side lines of one hunk, or a run of removed lines. The lines a composer covers are highlighted in the diff while it is open. The "From line" list stays as the keyboard path.
- **Suggestions read as changes.** In a review thread, a draft comment and the Finish review sheet, a `suggestion` block in a comment on current lines renders as a small diff: the lines it would replace as removed, its own lines as added, under "Suggested change". When the replaced lines are not available (outdated, not loaded, or a general comment), the block shows its lines under the same heading. This is rendering only: the body stays Markdown, and nothing is applied.

```mermaid
flowchart LR
    D[Drag 24 → 27] --> C[Composer on 27, from 24]
    S[Shift-click 30 while open] --> C2[Composer on 30, from 24]
    C --> H[Lines 24–27 highlighted]
    B["```suggestion block"] --> R{Lines it replaces known?}
    R -->|yes| X[Removed + added lines]
    R -->|no| P[Added lines only]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pull-request-actions`: a range can be chosen by dragging or shift-clicking line controls, and the diff highlights the lines a composer covers.
- `pull-request-viewer`: a `suggestion` fence in pull-request content renders as a change against the lines it comments on.
- `diff-view`: hosts can ask the diff to highlight a range of one side's lines.

## Impact

- Frontend only:
  - `src/reviewAnchors.ts` (range clamping), `src/pullRequestMarkdown.tsx` (the `suggestion` fence), a suggestion renderer component, `src/components/PullRequestView.tsx` (composer and gestures), `src/components/DiffView.tsx` (range highlight slot), `src/pullRequestView.ts` (`fileSlotSignature`), `src/styles/base.css`.
  - Tests and stories.
- No Rust, IPC or provider change. Draft items, bodies and submission are unchanged: a suggestion is still Markdown, and nothing applies it.
