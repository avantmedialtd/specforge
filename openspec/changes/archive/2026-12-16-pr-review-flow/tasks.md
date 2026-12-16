## 1. Count model

- [x] 1.1 Add a pure `fileCounts(detail, progress)` to `src/pullRequestView.ts` (listed, unlisted, toView, viewed, skipped, left, changedSinceViewed; `null` progress → counts without progress) and word every surface from it: the Files tab figures and its accessible name and tooltip (`fileTab`), `progressWords`, the toolbar's "4 left" / "All viewed" and the sheet's "1 of 5 files viewed · 4 left · 2 skipped" (`pr-review-workspace`: *PR Working Views and Resumption*, *Bidirectional Unreviewed File Controls*, *Persistent Finish-Review Sheet*). Test in `pullRequestView.test.ts`, including the "Every count agrees" fixture.
- [x] 1.2 In `src/components/PullRequestView.tsx`, show the tab's total only while no figures show; replace the toolbar's "File n of m" with the left count (`role="status"`, accessible "4 files left to view"); in `PullRequestReviewSheet.tsx` use the shared wording.

## 2. Finish review in the tab bar

- [x] 2.1 Render `PullRequestReviewSheet`'s control at the trailing edge of `.pr-workspace-bar`, after `.pr-workspace-bar-title`, and remove it from the identity row (`pr-review-workspace`: *Pinned Tab Bar*, *Persistent Finish-Review Sheet*). Keep its focus return and live announcement.
- [x] 2.2 `src/styles/base.css`: the title flexes and truncates first; the control never shrinks; check the bar at 390 px and in the detached window. Update `PullRequestView.test.tsx` / `PullRequestReviewSheet.test.tsx` for the new placement.

## 3. Focus follows the selection

- [x] 3.1 In `PullRequestFiles` (`PullRequestView.tsx`), after a selection change, move focus to the new file's heading when focus was inside the hidden section or on the body; leave it elsewhere (`pr-review-workspace`: *Single-File Review Presentation*). Give the file heading in `DiffView.tsx` `tabIndex={-1}` and an accessible name from its path when the host selects files; focus with `preventScroll`.

## 4. Keyboard

- [x] 4.1 `DiffView.tsx`: a roving Tab stop over each file section's line-action controls: after render exactly one has `tabIndex=0` (last focused, else first), Arrow Up/Down/Home/End move in reading order, Left/Right cross halves side by side, the focused line scrolls into view (`diff-view`: *Line Actions Are One Tab Stop per File*). Keep the decision of which control comes next in a pure, tested helper (e.g. `src/diffLayout.ts` or a new `src/lineActionFocus.ts`).
- [x] 4.2 `src/pullRequestWorkspace.ts`: add `p` (previous unresolved thread) and `?` (key sheet) to `reviewShortcut`, keeping its guards (Shift allowed only for `?`). Add the previous-thread order beside the next-thread one in `src/pullRequestView.ts`. Test both.
- [x] 4.3 A key sheet dialog component (e.g. `src/components/ReviewKeysSheet.tsx`) listing `j`, `k`, `v`, `n`, `p`, `?` and the diff's line keys; Escape closes and restores focus; wired from `PullRequestView.tsx` (`pr-review-workspace`: *Single-Key Review*).
- [x] 4.4 Name the new keys in the relevant tooltips (Next unresolved thread names `N`; the key sheet is named in the Files toolbar's tooltip or a small "Keys" control).

## 5. Stories

- [x] 5.1 Storybook: a Files story where every count agrees (7 listed, 2 skipped, 1 viewed, 37 unlisted), the pinned bar with Finish review on desktop and phone, and the key sheet open (`src/PullRequest.stories.tsx`).

## 6. Verification

- [x] 6.1 `bun run build`, `bun run lint`, `bun test`.
- [x] 6.2 `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace` (no Rust change expected; confirms nothing else broke).
- [x] 6.3 Keyboard walk in Storybook: tab into a file (one stop), arrows, Enter opens the composer, `v` keeps focus on the new heading, `p`/`n`, `?` and Escape.
