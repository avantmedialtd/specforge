## 1. Merge the views

- [x] 1.1 Reduce `WORKSPACE_TABS` to Overview and Files and map stored `discussion` records to Overview in `src/pullRequestWorkspace.ts`; cover the migration in `src/pullRequestWorkspace.test.ts` (`pr-review-workspace`: *PR Working Views and Resumption*).
- [x] 1.2 Render conversation and the thread index inside the Overview panel, retarget the section jumps and the missing-item fallback, and drop the literal tab count from keyboard traversal in `src/components/PullRequestView.tsx` (`pr-review-workspace`: *Discussion Index and Contextual Jumps*, *Actionable PR Status*).
- [x] 1.3 Show counts on the Conversation and Review threads headings (`src/components/PullRequestDiscussion.tsx`, `src/styles/base.css`).
- [x] 1.4 Update `src/components/PullRequestReviewComposer.test.tsx` for two tabs and two panels.

## 2. Verification

- [x] 2.1 Run `bun run lint`, `bun test`, `bun run build` and `openspec validate merge-pr-overview-discussion --strict`.
- [x] 2.2 Visually smoke-test Overview and the header jumps in the browser loop.

Verification: lint clean, all 1,625 Bun tests, typecheck/build passed. `openspec validate` passes; `--strict` reports only the ">500 characters" length warning on the four modified requirements, which the live specs already carry. Browser smoke used this worktree's Vite server on port 1430 against the running backend with one real GitHub pull request: two tabs, Overview holding Description, Reviews, Checks, Conversation and Review threads in that order, and the header's unresolved-threads summary returning from Files to the focused thread index with the Unresolved filter. That pull request has no comments or threads, so the heading counts are covered by markup only, not seen with data.
