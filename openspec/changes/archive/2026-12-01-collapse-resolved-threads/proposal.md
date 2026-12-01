# Collapse Resolved Threads

## Why

Resolving a thread left its whole conversation on the page, in Files and in Overview's thread index, so resolved discussions stayed as loud as open ones. GitHub and BitBucket both fold a resolved conversation away. In the thread index the Resolve conversation control also sat in the entry's heading, between its state and Jump to thread, rather than after the conversation as in Files and on the providers.

## What Changes

- A resolved thread renders collapsed to its heading (path, location, state and comment count) with a Show conversation control; showing it reveals the comments, its replies and Unresolve conversation, and Hide conversation collapses it again.
- Resolving collapses the thread once the view reads the pull request again; unresolving shows it. A thread holding the reader's draft replies starts shown, and a jump to a resolved thread shows its conversation.
- In the thread index, Resolve conversation follows the thread's last comment, as in Files.
- The thread index no longer rules a line between the comments of one thread, or between list items inside a comment body.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pr-review-workspace`: two new requirements for threads in Files and in the thread index, *Resolved Threads Start Collapsed* and *Thread Controls Follow the Conversation*.

## Impact

- `src/components/PullRequestDiscussion.tsx`, `src/components/PullRequestView.tsx` (`ReviewThreads`), `src/components/PullRequestStateActions.tsx` (the shared fold), `src/styles/base.css`. Frontend only.
