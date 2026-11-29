# Refine the Pull-Request Review Workspace

## Why

Reviewing a pull request spends the pane on chrome: a four-row header stays pinned over the diff, three different Next controls compete, filenames truncate to their first letters while line counts keep a fixed column, and Overview stacks checks far above the threads in one long column. The icons in the file tree have no key, and review cannot be driven from the keyboard.

## What Changes

- Only the tab bar stays pinned while scrolling; the rest of the header scrolls away and the bar shows the number and title while pinned.
- The file tree loses its own Next control: stepping lives in the Files toolbar. Next unresolved thread is offered only while a thread is unresolved.
- Single-key review in Files: `j`/`k` step through unreviewed files, `v` marks viewed and moves on, `n` goes to the next unresolved thread. The Viewed control itself still never moves the selection.
- A skipped file's review group always takes its own line in the file heading.
- The file tree is resizable, truncates long names in the middle, shows line counts for the row under the pointer or focus, and gains an icon key.
- The Files tab shows review progress in figures ("4/26") in place of the meter.
- Refresh and the provider's page become icon controls; the branches become one chip that copies the head branch; the linked change becomes a chip.
- Overview gains a side column for reviews and checks on a wide pane, and Reviews lists reviewers with where they stand.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pr-review-workspace`: pinned tab bar, single-key review, resizable navigator and compact header controls are added; working views, file navigation, single-file presentation, the discussion index and the responsive rules are restated for them.

## Impact

- `src/components/PullRequestView.tsx`, `src/components/DiffView.tsx`, `src/components/icons.tsx`, `src/hooks/usePullRequestWorkspace.ts`, `src/styles/base.css`.
- Pure decisions and their tests: `src/diffLayout.ts`, `src/diffFiles.ts`, `src/pullRequestWorkspace.ts`, `src/pullRequestView.ts`.
- No command, event, provider read, setting or Rust change. One new per-surface view-state key, `specforge.diffNavigatorWidth`.
