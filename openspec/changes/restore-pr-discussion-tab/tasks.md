# Tasks

## 1. Restore Discussion in the Shared Workspace

- [x] 1.1 Restore the `discussion` selection and per-tab reading position in `src/pullRequestWorkspace.ts` and `src/hooks/usePullRequestWorkspace.ts`; update `src/pullRequestWorkspace.test.ts` to verify legacy Discussion selections, existing Overview selections and saved file anchors (`pr-review-workspace`: *PR Working Views and Resumption*).
- [x] 1.2 In `src/components/PullRequestView.tsx` and `src/styles/base.css`, place the existing conversation and thread index in a labelled Discussion panel between Overview and Files. Move the unresolved indicator from the status strip to the tab. Verify tab order, accessible count, hidden panels, general-only comments, multiple replies and resolution of the last thread in `src/components/PullRequestView.test.tsx` (`pr-review-workspace`: *PR Working Views and Resumption*, *Actionable PR Status*; `pull-request-viewer`: *Pull-Request View*).
- [x] 1.3 Update section jumps and missing-target notices in `src/components/PullRequestView.tsx`; verify in `src/components/PullRequestView.test.tsx` that checks and reviews open Overview, thread jumps open Files, and a vanished target reveals Discussion (`pr-review-workspace`: *Discussion Index and Contextual Jumps*).

## 2. Verification

- [x] 2.1 From the worktree root, run `bun install --frozen-lockfile`, `bun run lint`, `bun test`, `bun run build`, then `cargo test --workspace`; verify all pass.
- [x] 2.2 Verify the browser main pane and detached tab: check keyboard navigation, saved tab selection, general comments in Discussion, no discussion link in Overview and tab access at narrow widths. Use a simulated review thread to verify the jump to its inline position in Files and that resolving it clears the badge.
