## 1. Review queue

- [x] 1.1 Remove the approved-row filter from `src/reviewQueue.ts` and test that reviewed BitBucket rows stay listed (`dashboard`: *Reviewed Pull Requests Stay Listed*).
- [x] 1.2 Remove `viewerApproved` from `src/types.ts`, `pull_requests.rs`, `bitbucket.rs` and the `wire_shape.rs` fixture.

## 2. Verification

- [x] 2.1 Run `bun run lint`, `bun test`, `bun run build`, `cargo fmt --check`, `cargo clippy` and `cargo test --workspace`.
