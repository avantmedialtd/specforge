## Context
Both pollers already store draft flags. Their raw snapshots also supply review authorisation.

## Goals / Non-Goals
Provide a persistent display choice without changing which PRs the integrations fetch or authorise.

## Decisions
### Filter service reads
Filter cloned list snapshots and derive links from those reads. Filtering during polling would lose cached drafts and delay restoration.

### Store opt-outs only
Use the existing lower-case provider/owner/repo identity. A local worktree path would miss PRs without a checkout. Offer the union of snapshot repositories and saved opt-outs.

## Risks / Trade-offs
A visibility change could leave another view stale. Reuse provider list invalidations after a successful write.
