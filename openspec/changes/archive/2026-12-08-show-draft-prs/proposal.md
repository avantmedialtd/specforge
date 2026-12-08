# Draft Pull Request Visibility

## Why
Some repositories use drafts to share early work; others have enough drafts to obscure ready work.

## What Changes
Show drafts by default and offer a persistent switch per destination repository in Settings → Integrations.

```mermaid
flowchart LR
  Snapshot --> Visibility --> Listings
  Settings --> Visibility --> Links
```

## Capabilities
### New Capabilities
_None._

### Modified Capabilities
- `pull-request-worktree-links`: apply repository draft visibility to listed rows and their links.

## Impact
The shared app service, settings store, desktop and web commands, and React Integrations group change. Provider queries and review authorisation stay unchanged.
