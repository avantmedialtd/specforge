# Tasks

## 1. Frontend

- [x] 1.1 Select unseen updates in `src/reviewQueue.ts` before action filters; test ordering, eligibility and acknowledgement in `src/reviewQueue.test.ts` (`dashboard`: *Recently Updated Pull Requests*).
- [x] 1.2 Share baselines and queue through `src/App.tsx`, `src/components/WorkspaceTree.tsx` and its test; render updates in `src/components/DashboardView.tsx` and the collapsed badge in `src/App.tsx` using `src/styles/base.css`. Verify with the PullRequestsUpdated story in `src/App.stories.tsx` (`dashboard`: *Dashboard Section Order*, `spec-browser`: *Collapsed Sidebar PR Update Badge*).

## 2. Verification

- [x] 2.1 Run `bun run lint`, `bun test`, `bun run build` and `cargo test --workspace` for integration coverage.
- [x] 2.2 Smoke the shared UI with `bun run wt:dev` and the Storybook fixture: check new activity, collapsed badge, navigation and clearing.

  Verified native startup and exercised the shared UI with Playwright in Storybook at desktop and phone widths; native window inspection was unavailable.
