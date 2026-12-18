## Context

Draft visibility filters a copy of a snapshot. Detail and action checks use the original, and provider paging happens before either.

## Goals / Non-Goals

Exclude destinations at discovery and publication. Keep provider deadlines, local registration, saved drafts and unrelated rows independent.

## Decisions

### Persist provider-qualified destinations

Use the tree's destination identity rather than a clone path or branch. Hiding applies to the whole destination until restored, including pull requests from tracked forks: discovery cannot know local placement before retrieving rows.

### Scope requests and prune snapshots

Use a constant GitHub operation with conditional authored search instead of always accepting search lag. Apply Bitbucket workspace filters to paging and reviewer discovery rather than skipping a whole workspace. Prune rows and private identities under the publication lock; a display filter alone would still allow reads.

```mermaid
flowchart LR
  Settings --> Exclusions
  Exclusions --> Requests
  Requests --> Publication
  Exclusions --> Publication
  Publication --> Readers
```

## Risks / Trade-offs

- Late replies or ignored filters → check exclusions at publication and each outbound read.
- Query syntax injection → validate destination tokens, encode REST filters and keep search strings in variables.
- Restoration latency → describe the next refresh in Settings; retain provider backoff.
