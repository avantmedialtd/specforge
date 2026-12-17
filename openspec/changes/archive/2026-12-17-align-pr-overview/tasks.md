## 1. Frontend

- [x] 1.1 Align the header and Overview in `src/styles/base.css`, keeping the sticky bar full width. Check both edges across reading widths (`pr-review-workspace`: *Aligned Pull Request Overview*).
- [x] 1.2 Compact the status shortcut in `src/components/PullRequestView.tsx` and `src/pullRequestSnapshot.ts` and group the full review counts, checks and merge controls in `src/styles/base.css`. Inspect known, empty and unknown summaries and the confirmation layout (`pr-review-workspace`: *Aligned Pull Request Overview*).

## 2. Verification

- [x] 2.1 Run `bun run lint`, `bun test`, `bun run build` and `cargo test` for the workspace (isolate the Rust tests from provider credential environment variables).
- [x] 2.2 Smoke-test startup via `bun run wt:dev` and use `src/PullRequest.stories.tsx` at wide and narrow pane sizes to check tab switching, jumps, overflow and actions (`pr-review-workspace`: *Aligned Pull Request Overview*).
