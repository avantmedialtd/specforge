# Act on Threads From Discussion

## Why

The Discussion tab's thread index shows every conversation in full, but the only thing a reviewer can do there is resolve or unresolve. Replying, or editing, deleting or moving a draft reply, means jumping to Files and finding the thread again. The spec already puts Reply after a thread's last comment "in Files and in the thread index", and says a resolved thread holding the reader's draft replies starts shown in both. The thread index does neither.

## What Changes

- Each thread-index entry shows the reader's draft replies to that thread after its comments, with the same Edit, Delete and Move controls as in Files.
- Each entry offers Reply, or Place reply here while a draft reply is being placed, beside Resolve or Unresolve conversation, after its last comment.
- A resolved thread in the index starts shown when it holds a draft reply, as in Files.
- An open reply editor takes the whole row in either tab, with Resolve conversation wrapping beneath it, instead of squeezing beside it.
- Draft replies whose thread is not available are listed after the thread index, so the reader can start placing one from Discussion too.
- The draft-item components move out of `PullRequestView.tsx` into a module of their own, shared by both tabs. No command, setting or provider read is added. Published comments still cannot be edited or deleted anywhere in SpecForge; that is outside this change.

## Capabilities

### New Capabilities

### Modified Capabilities

- `pr-review-workspace`: the thread index offers the thread and draft-reply actions Files offers.

## Impact

- `src/components/PullRequestDiscussion.tsx`, `src/components/PullRequestView.tsx`, new `src/components/PullRequestDrafts.tsx`, `src/styles/base.css`.
- Tests in `src/components/PullRequestView.test.tsx`.
