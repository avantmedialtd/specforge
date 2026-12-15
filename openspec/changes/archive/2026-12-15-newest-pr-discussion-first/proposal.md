# Show Newest PR Discussion Items First

## Why

Reviewers returning to a long pull request have to scroll past earlier comments to find recent feedback.

## What Changes

- Show the newest comments and review summaries first in Discussion.
- List review threads by their latest posted comment, keeping each conversation readable from root to replies.

```mermaid
flowchart TD
    D[Discussion] --> C[Conversation: newest submission first]
    C --> T[Threads: most recent activity first]
    T --> R[Each thread: root then replies]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pull-request-viewer`: Display the combined conversation newest first.
- `pr-review-workspace`: Order the two Discussion lists by recency, including after filtering threads.

## Impact

Frontend only: `src/components/PullRequestConversation.tsx`, `src/components/PullRequestDiscussion.tsx` and their component tests. No Rust, IPC, dependency, provider, reviewer-state or Files navigation changes.
