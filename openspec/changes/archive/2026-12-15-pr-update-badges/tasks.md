## 1. Frontend

- [x] 1.1 Implement summary comparison and local baselines in `src/pullRequestUpdates.ts` and `src/hooks/usePullRequestUpdates.ts`; verify build, feedback, quiet refresh and visibility cases in `src/hooks/usePullRequestUpdates.test.tsx` (`spec-browser`: *Pull-Request Update Badges*).
- [x] 1.2 Connect `src/components/WorkspaceTree.tsx` and `src/components/PullRequestView.tsx`, style in `src/styles/base.css` and verify merged and ordinary signals with a rendered UI check (`spec-browser`: *Pull-Request Update Badges*).

## 2. Verification

- [x] 2.1 Run `bun run lint`, `bun test`, `bun run build` and `cargo test`; smoke the tree and PR view with `bun run wt:dev` and exercise controlled snapshot transitions in the shared UI.

Native dev startup succeeded (the optional embedded server port was occupied). The rendered tree and PR interactions were checked in the browser using Storybook snapshots. Rust tests passed with provider credential environment overrides unset.
