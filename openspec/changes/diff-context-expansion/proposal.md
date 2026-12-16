# Expand Context Around Hunks

## Why

A diff shows three lines of context around each change. A reviewer who needs the function a change sits in, or the lines between two nearby hunks, has to leave SpecForge for the provider's page or the editor. GitHub and BitBucket both let the reader expand the hidden lines above and below each hunk.

## What Changes

- **Expand controls on every hunk, in both diff hosts.** Each hunk heading offers to show up to 20 more lines above it. A gap of 20 lines or fewer between two hunks shows whole; a longer one shows 20 lines from either edge. The last hunk offers lines below it, up to the end of the file. Expanded lines render as context lines with both line numbers, highlighted like their neighbours.
- **One text read per file, on request.** The first expand reads the file's new version once and keeps it while the file's commits are the same:
  - commit detail reads it from local git;
  - the pull-request view reads it from the provider, a GitHub contents GET or a BitBucket `src` GET of the file's new path at the head commit, under the detail read's deadlines and budget, only for a listed pull request and only for a path among the cached detail's files.
- **Expanded lines are for reading only.** They take no line action, thread or draft, and copying includes them as shown.

```mermaid
sequenceDiagram
    participant R as Reader
    participant V as DiffView
    participant S as Service
    participant P as Provider / git
    R->>V: Expand above hunk 2
    V->>S: file text (first time)
    S->>P: one GET / one git read
    P-->>S: new version
    S-->>V: lines (kept)
    V-->>R: 20 more context lines
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `diff-view`: hosts that can read a file's text offer expand controls above, between and below hunks.
- `pull-request-viewer`: a new file text read, its outcomes, requests and caching.
- `commit-graph`: commit detail reads a changed file's text from local git for expansion.
- `github-pull-requests`, `bitbucket-pull-requests`: their privacy requirements name the file text read among the authenticated reads, with no new endpoint.

## Impact

- `crates/openspec-core/src/git.rs`:
  - one version's text of a commit's file, on the `commit_file_blobs` recipe.
- `crates/openspec-app`:
  - `pull_request_read.rs`, `github_detail.rs`, `bitbucket_detail.rs`, `pull_request_cache.rs` (a kept text per file);
  - `service.rs`;
  - `tests/wire_shape.rs`.
- Two new commands, registered in all four places plus `build.rs`'s `APP_COMMANDS` and the pull-request window's capability:
  - `get_commit_file_text` and `get_pull_request_file_text`;
  - `src/api.ts`, `crates/specforge/src/commands.rs`, `lib.rs`, `crates/specforge-web/src/dispatch.rs`.
- Frontend:
  - `src/types.ts`, `src/components/DiffView.tsx`, a pure `src/diffContext.ts`, both hosts, styles and stories.
- Unchanged: the detail read's own requests, review drafts (no anchor on an expanded line), the terminal frontend.
