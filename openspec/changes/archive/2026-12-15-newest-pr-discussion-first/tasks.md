## 1. Discussion

- [x] 1.1 Sort the displayed lists in `src/components/PullRequestConversation.tsx` and `src/components/PullRequestDiscussion.tsx`. Verify mixed submissions, thread activity and reply order in `PullRequestConversation.test.tsx` and `PullRequestView.test.tsx` (`pull-request-viewer`: *Pull-Request View*; `pr-review-workspace`: *Discussion Index and Contextual Jumps*).

## 2. Verification

- [x] 2.1 Run `bun run lint`, `bun test`, `bun run build` and `cargo test` in the worktree.
- [x] 2.2 Smoke-test both Discussion lists and the thread filter in `bun run wt:dev` or the shared frontend's `src/PullRequest.stories.tsx` fixtures.
