# Tasks

## 1. Service

- [x] 1.1 Add `crates/openspec-app/src/pull_request_seen.rs`: `PullRequestSeenUpdate` (seed, adopt, set, remove), `PullRequestSeenChange`, the bounds, and `PullRequestSeenStore` (`read`, `update`) over `pull-request-seen.json` (`spec-browser`: *Update Baselines Are Kept by the Service*).
- [x] 1.2 Add `ServiceNotice::PullRequestSeenChanged`, `EVENT_PULL_REQUEST_SEEN_CHANGED` and its envelope to `crates/openspec-app/src/events.rs`; export them from `lib.rs`.
- [x] 1.3 Open the store in `AppService` and add `pull_request_seen` and `update_pull_request_seen`, the second raising the notice only for a change, under the store's lock (`crates/openspec-app/src/service.rs`).

## 2. Transports

- [x] 2.1 Desktop: `get_pull_request_seen` and `update_pull_request_seen` in `crates/specforge/src/commands.rs`, `lib.rs` and `build.rs`; grant both to the main and pull-request capabilities and update the pinned lists in `pull_request_window.rs`.
- [x] 2.2 Web: two arms in `crates/specforge-web/src/dispatch.rs`, with tests.

## 3. Frontend

- [x] 3.1 `src/api.ts` wrappers and listener, `src/types.ts` event name and the `PullRequestSeenUpdate` and `PullRequestSeenChange` mirrors of the Rust types.
- [x] 3.2 Rework `src/hooks/usePullRequestUpdates.ts` onto the service's list: hold it, apply notices, read again before seeding, before acknowledging and when the page becomes visible, seed first observations, adopt fill-ins conditionally, do nothing until it has arrived, hand over local storage once (`spec-browser`: *Pull-Request Update Badges*, *Update Baselines Are Kept by the Service*).
- [x] 3.3 Answer the two commands in `.storybook/` so the stories keep their badges.

## 4. Guides

- [x] 4.1 Note the store, the commands and the notice in `crates/CLAUDE.md` and `src/CLAUDE.md`.

## 5. Verification

- [x] 5.1 `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- [x] 5.2 `bun run coverage` and `cargo mutants --in-diff` over the change.
- [x] 5.3 `bun run lint`, `bun test`, `bun run build`.
- [x] 5.4 Run `specforge-serve` from the worktree and walk the scenarios through the web server: read, write, notice, a write that changes nothing, an oversized pair.
