# Hide Individual Other Repositories

## Why

An unrelated repository can keep filling the workspace tree and consuming limited provider results. Readers need to exclude just that destination while still discovering new repositories.

## What Changes

- Offer Hide on each Other repositories row and restore choices in Settings → Integrations.
- Persist each provider and destination separately, remove its rows immediately and exclude it from subsequent discovery requests.

```mermaid
flowchart LR
  Hide --> Settings
  Settings --> Snapshot
  Settings --> GitHub
  Settings --> Bitbucket
  Restore --> Settings
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `spec-browser`: Hide an individual other repository without activating it.
- `settings-view`: Keep a restorable list of excluded pull-request destinations.
- `github-pull-requests`: Exclude hidden repositories from both feeds using search variables.
- `bitbucket-pull-requests`: Filter authored pages and repository discovery and skip excluded reviewer requests.

## Impact

Changes `openspec-app` settings, service, provider pollers and read guards, desktop and web commands, `src/api.ts`, `WorkspaceTree` and Integrations. No dependency, local workspace, git, credential, terminal UI or draft preference changes.
