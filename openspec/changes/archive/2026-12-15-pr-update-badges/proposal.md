# Pull Request Update Badges

## Why

The tree shows the current build and review status, but readers have to remember the previous values to spot news. The relative time also changes for edits unrelated to checks or feedback.

## What Changes

- Mark a PR with a compact “Updated” badge when its reported build or feedback differs from what the reader last saw. Explain which changed on hover and to assistive technology.
- Start quietly on first observation. Remember the signals locally and acknowledge them when the PR is shown, including in a detached view.

```mermaid
flowchart LR
    A[First snapshot] --> B[Quiet]
    B -->|Build or feedback differs| C[Updated]
    C -->|View PR| B
    B -->|Metadata edit| B
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `spec-browser`: Show unseen build and feedback changes on every placement of a pull request in the workspace tree.

## Impact

Frontend only: `src/pullRequestUpdates.ts`, the tree and PR view in `src/components/`, associated hooks and tests, and `src/styles/base.css`. Use existing provider snapshots, without additional fetches, Rust, IPC, dependency or terminal changes. Comments that leave all summary signals unchanged are outside this scope.
