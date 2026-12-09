## 1. Shared draft components

- [x] 1.1 Move `DraftItemCard`, `DraftItemEditor`, `ThreadReply` and their helpers from `PullRequestView.tsx` into `src/components/PullRequestDrafts.tsx`, unchanged in behaviour.

## 2. Thread index actions

- [x] 2.1 Render each thread's draft replies, then `ThreadReply` beside `ThreadResolution`, in `PullRequestDiscussion`'s entries, and seed the fold with the draft replies (`pr-review-workspace`: *The Thread Index Acts as Files Does*, *Resolved Threads Start Collapsed*).
- [x] 2.2 List draft replies without a thread after the thread index.

## 3. Verification

- [x] 3.1 Add tests for Reply, draft replies and the blocked state in the thread index.
- [x] 3.2 Run the frontend tests, lint and build, and exercise the Discussion tab in the browser skin.
