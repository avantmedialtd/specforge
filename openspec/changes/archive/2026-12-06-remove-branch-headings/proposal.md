# Remove Branch Headings

## Why

A branch label between a repository and its changes takes a line even when there is just one proposal. Readers can open the proposal to see its branch.

## What Changes

Show change and pull-request rows directly below their repository, including under Other repositories. Preserve row order and accessible branch names.

```mermaid
flowchart TD
  Repository --> Change
  Repository --> PR[Pull request]
```

## Capabilities

### New Capabilities
_None._

### Modified Capabilities
- `spec-browser`: Omit visible branch headings throughout the workspace tree.

- `github-pull-requests` and `bitbucket-pull-requests`: Remove references to visible head-branch labels.

## Impact

Frontend only: WorkspaceTree, pullRequestTree, base styles and their tests. No Rust, IPC or dependency changes.
