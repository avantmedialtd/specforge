## 1. Header details

- [x] 1.1 `src/pullRequestView.ts`: a pure `readAge(readAtUnix, nowUnix)` → "read just now" / "read 4 min ago" / "read 3 h ago" / "read 2 d ago", tested (`pr-review-workspace`: *Actionable PR Status*).
- [x] 1.2 `src/components/PullRequestView.tsx`: replace the static "last read" caption with `readAge`, refreshed by a one-minute timer while mounted (a timer, never rAF), exact time kept in the tooltip.
- [x] 1.3 `src/components/icons.tsx`: add `GitHubMark` and `BitbucketMark` from simple-icons (CC0; note the source and licence in a comment), drawn in `currentColor`; `ProviderControl` shows the provider's mark (`pr-review-workspace`: *Compact Header Controls*). Update the provider-control tests.

## 2. Narrow panes

- [x] 2.1 `src/styles/base.css`: a container query on the pull-request view below 640 px folds `.pull-request-view-meta` and `.pr-workspace-status` into one sideways-scrolling line (no wrapping, scrollbar hidden but scrollable, focus scrolls items into view) (`pr-review-workspace`: *Narrow Panes Keep the Diff in View*).
- [x] 2.2 `PullRequestView.tsx` / `PullRequestFiles`: below 640 px render Previous, the files-left count, Next and the selected file's Viewed control in a bottom bar pinned to the pane (`position: sticky; bottom: 0`), not at the top; Files ends with padding equal to the bar's height. Keep names, tooltips, keys and focus order.
- [x] 2.3 `src/components/DiffView.tsx`: hide the layout control while the fallback holds under `(pointer: coarse)`; show it again when side by side can apply (`diff-view`: *Narrow Views Fall Back to Unified*, *The Layout Choice Is Per Surface*). Test the decision in `src/diffLayout.ts`.

## 3. Stories and verification

- [x] 3.1 Storybook: phone (390 × 844) Overview and Files, desktop Files; the header's read age; both provider marks.
- [x] 3.2 `bun run build`, `bun run lint`, `bun test`; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace`.
- [x] 3.3 Measure in Storybook at 390 × 844 that the first diff line starts in the upper half of the screen, and that the desktop layout at 1024 px is unchanged.
