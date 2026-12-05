# Restore the Pull Request Discussion Tab

## Why

Reviewers currently scroll past the description to find comments. Giving discussion its own tab makes the conversation directly reachable and shows whether feedback remains unresolved before the reviewer opens it.

## What Changes

- Show Overview, Discussion and Files in that order. Put the general conversation and review thread index in Discussion.
- Count unresolved review threads on the tab, once per thread. Omit the badge at zero. Overview needs no discussion link or count.
- Keep threads in the diff and preserve navigation between the index and file context.

```mermaid
flowchart LR
    PR --> Overview[Overview: description, reviews, checks]
    PR --> Discussion[Discussion: conversation and threads]
    PR --> Files[Files: diff and inline threads]
    Discussion -->|Jump to thread| Files
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pr-review-workspace`: Restore the third tab, its count, saved selection and thread navigation.
- `pull-request-viewer`: Place the general conversation in Discussion while retaining its contents and order.

## Impact

The shared desktop and browser UI changes in `src/components/PullRequestView.tsx`, `src/pullRequestWorkspace.ts` and `src/hooks/usePullRequestWorkspace.ts`. The existing PR detail supplies thread resolution; no Rust, IPC, dependency or provider API changes are needed.
