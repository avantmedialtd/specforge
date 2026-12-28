# Share the Pull-Request Update Baselines Through the Service

## Why

Which pull requests carry an Updated badge depends on baselines kept in the web view's local storage, so the desktop app and each browser disagree about what has been seen, and nothing outside SpecForge can tell at all. A Stream Deck key that counts updated pull requests through the local server had to keep a memory of its own, and so stayed lit after the pull request was read in SpecForge.

## What Changes

- The baselines move from the web view's local storage to a file the service owns, `pull-request-seen.json` in the configuration directory. Every window of the desktop app and every browser tab of one SpecForge now reads and writes the same baselines, so a pull request read in one place is read everywhere.
- Two commands on both transports, `get_pull_request_seen` and `update_pull_request_seen`, and one service notice, `pull-request-seen-changed`, carrying the change as stored. What the tree writes is conditional, so it never replaces what a view showing that pull request acknowledged: a pull request listed for the first time is stored as a seed, only while the service holds no baseline for it, and a signal filled into a baseline as an adoption, only while the service still holds the baseline it was made from.
- The frontend holds the baselines the service last sent instead of reading local storage. It badges and seeds nothing until it has them, and makes every write from the list as the service holds it at that moment. Baselines an earlier version left in local storage are handed to the service once, as seeds, so they are kept for the pull requests the service has no baseline for, and then removed.
- A program that reads the pull-request lists and the baselines through the local server can now tell which pull requests SpecForge shows as Updated.

```mermaid
flowchart LR
    A[Desktop windows] -- update_pull_request_seen --> S[AppService]
    B[Browser tabs] -- update_pull_request_seen --> S
    S -- pull-request-seen.json --> F[(Configuration directory)]
    S -- pull-request-seen-changed --> A
    S -- pull-request-seen-changed --> B
    S -- get_pull_request_seen --> P[Other local readers]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `spec-browser`: the update badges' baselines are kept by the service and shared by every window and tab; a new requirement fixes where they are stored, the commands and the notice that carry them, and their shape.

## Impact

- `crates/openspec-app`: a new store, `pull_request_seen.rs`; two `AppService` methods; a `ServiceNotice` variant and its event name in `events.rs`.
- `crates/specforge`: two commands in `commands.rs`, `lib.rs` and `build.rs`, granted to the main and pull-request windows.
- `crates/specforge-web`: two arms in `dispatch.rs`.
- `src/`: `api.ts`, `types.ts`, `hooks/usePullRequestUpdates.ts` and its tests; `.storybook/` answers the two commands.
- What does not change: what counts as news and how a badge is worded (`src/pullRequestUpdates.ts`), when a view acknowledges a pull request, the Dashboard's cards, the terminal UI, which shows no badges, and every provider request. The baselines stay on this machine and are sent to no provider.
