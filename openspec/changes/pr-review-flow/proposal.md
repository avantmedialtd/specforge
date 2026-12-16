# Smooth the Review Flow in Files

## Why

Reviewing a pull request file by file works, but the flow still costs attention in four places:

- **Counts disagree.** With 7 listed files, 2 of them skipped, and 37 more not listed, the Files tab reads "44 · 1/5", the header "1 of 5 files viewed · 2 skipped", the toolbar "File 1 of 7" and the Finish review sheet "1 reviewed · 4 remaining". Each is right about something different, and together they read as contradictions. "Reviewed" and "viewed" also name the same thing.
- **Finish review scrolls away.** The control sits in the title row, which scrolls off once the reader is in a diff. The requirement calls the control persistent, but in Files it isn't.
- **Focus is lost after ticking Viewed.** Marking the selected file moves on to the next file, and the Viewed box the reader just used disappears with the old file. Keyboard focus falls to the page body, so the next Tab starts from the top of the window.
- **The diff is a long Tab walk.** Every line's comment control is a Tab stop. A 14-line file has 17 stops, and a 400-line file has over 400. The single-key shortcuts appear only in tooltips, and there is no key for the previous thread.

## What Changes

- **One counting model.** Every count of files to view uses one denominator, the listed files not skipped, and one verb, "viewed":
  - The Files tab shows "1/5" in place of the total while progress is known.
  - The toolbar's "File 1 of 7" becomes "4 left".
  - The sheet reads "1 of 5 files viewed · 4 left · 2 skipped".
  - The total, unlisted files included, stays in the tab when there are no figures, and in the tab's accessible name and tooltip.
- **Finish review lives in the tab bar.** The control moves to the trailing edge of the tab bar, which pins, so it is in reach from any depth. The bar's pinned title sits between the tabs and the control and truncates first.
- **Focus follows the selection.** When the selection moves while focus is inside the file being left, or nowhere, focus moves to the new file's heading. This covers marking, `j`/`k` and Previous/Next.
- **The diff's line actions are one Tab stop per file.**
  - Arrow keys move between lines, Home and End go to the first and last, and Enter comments.
  - Side by side, Left and Right cross to the other half of the row.
  - `p` goes to the previous unresolved thread.
  - `?` opens a sheet listing every key.

```mermaid
flowchart LR
    T[Tab into a file] --> L[First line action]
    L -->|↑ ↓ Home End| L
    L -->|Enter| C[Comment composer]
    L -->|Tab| N[Next control after the file]
    V[v / Viewed] -->|selection moves| H[New file's heading focused]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pr-review-workspace`: one denominator and verb for every count of files to view; the Files tab shows progress figures in place of the total; Finish review sits in the pinned tab bar; the toolbar shows files left instead of a position; focus moves to the new file's heading when the selection leaves the focused file; `p` and `?` join the single-key shortcuts.
- `diff-view`: a file's line actions form one Tab stop with arrow-key movement.

## Impact

- Frontend only:
  - `src/pullRequestView.ts` (file counts and wording) and `src/pullRequestWorkspace.ts` (`reviewShortcut`), with their tests.
  - `src/components/PullRequestView.tsx`, `PullRequestReviewSheet.tsx`, `DiffView.tsx`, a new keyboard help sheet component, and `src/styles/base.css`.
  - Storybook stories.
- No Rust, IPC, provider read or setting changes.
- Unchanged: the file navigator's matching count, the thread jump order, the review draft and submission, and the commit-detail diff host (it supplies no line actions, so the roving Tab stop never applies there).
