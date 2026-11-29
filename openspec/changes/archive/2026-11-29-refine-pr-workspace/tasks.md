## 1. Header

- [x] 1.1 Pin only the tab bar: publish the pin offset and the pinned height, mark the pinned state, and show the title in the bar (`src/components/PullRequestView.tsx`, `src/styles/base.css`; `pr-review-workspace`: *Pinned Tab Bar*).
- [x] 1.2 Measure resumption from the pinned height (`src/hooks/usePullRequestWorkspace.ts`).
- [x] 1.3 Icon controls for Refresh and the provider's page, the branch chip and the linked-change chip (`src/components/icons.tsx`, `src/components/PullRequestView.tsx`; *Compact Header Controls*).
- [x] 1.4 Show Files progress in figures (*PR Working Views and Resumption*).

## 2. Files

- [x] 2.1 Remove the navigator's Next control and offer Next unresolved thread only while a thread is unresolved (`src/components/DiffView.tsx`, `src/components/PullRequestView.tsx`; *Review-Aware File Navigation*, *Discussion Index and Contextual Jumps*).
- [x] 2.2 Single-key review with `reviewShortcut` and its tests (`src/pullRequestWorkspace.ts`; *Single-Key Review*, *Single-File Review Presentation*).
- [x] 2.3 Resizable navigator with stored width, bounds and key steps, and their tests (`src/diffLayout.ts`, `src/components/DiffView.tsx`; *Resizable File Navigator*).
- [x] 2.4 Middle truncation with `nameTruncationParts` and its tests, counts under pointer or focus, and the icon key (`src/diffFiles.ts`, `src/components/DiffView.tsx`).
- [x] 2.5 A skipped file's review group on its own line (`src/styles/base.css`).

## 3. Overview

- [x] 3.1 Reviewers from the conversation with `reviewerStates` and its tests (`src/pullRequestView.ts`).
- [x] 3.2 Side column for reviews and checks on a wide pane (`src/components/PullRequestView.tsx`, `src/styles/base.css`).

## 4. Verification

- [x] 4.1 Update `src/components/DiffView.test.tsx` and `src/components/PullRequestView.test.tsx` for the moved Next control and the icon controls.
- [x] 4.2 Run `bun run lint`, `bun test`, `bun run build` and `openspec validate refine-pr-workspace`.
- [x] 4.3 Smoke-test in the browser loop.

Verification: lint clean, all Bun tests pass, typecheck and build pass. Browser smoke used this worktree's Vite server against the running backend with one real GitHub pull request: the tab bar alone stays pinned with the title at its trailing edge, `j`/`k` step through unreviewed files and are ignored in the search field, the navigator resizes from its handle and stores its width, the icon key opens, names truncate in the middle, and Overview shows reviews and checks in a side column at 1188 pixels. Not seen with real data: `v` (it writes review progress, so it was not pressed on a real pull request), the reviewer list and Next unresolved thread (that pull request has no reviews or threads), and the macOS titlebar clearance cover (desktop only).
