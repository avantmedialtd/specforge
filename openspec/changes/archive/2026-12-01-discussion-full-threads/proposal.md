# Show Whole Conversations in the Thread Index

## Why

Overview's thread index showed each review thread as one excerpt of its first comment and a reply count. Reading what was said meant jumping to Files thread by thread, so the Overview tab could not be used to follow a discussion.

## What Changes

- Each thread in the index shows every comment it holds, in order, rendered like a thread in Files: author, time, Markdown body, a minimised comment collapsed behind its reason, a deleted comment named as deleted.
- The thread's path, location, resolved/outdated state and reply count head the entry, with its Jump to thread control.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pr-review-workspace`: *Discussion Index and Contextual Jumps* lists whole conversations instead of excerpts.

## Impact

- `src/components/PullRequestDiscussion.tsx`, a new `src/components/PullRequestComment.tsx` holding the comment block both lists share, `src/styles/base.css`. Frontend only.
