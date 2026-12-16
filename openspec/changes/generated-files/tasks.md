## 1. Attributes (openspec-app)

- [x] 1.1 New `crates/openspec-app/src/gitattributes.rs` (pure): parse lines (comments, blank, quoted patterns, `\` escapes as git does), git attribute pattern matching for a path (no slash → basename at any depth; with slash → anchored; `**`), and the last-match-wins `linguist-generated` state (set or any value but `false`, as linguist reads it; unset forms). Exhaustive tests (`pull-request-viewer`: *Generated Files Are Skipped*).
- [x] 1.2 `review_progress.rs`: `match(f)` falls back to the generated attribute; a file's progress names reason `generated` (wire value) when only the attribute applies; extend `tests/wire_shape.rs`; mirror in `src/types.ts` (`pull-request-viewer`: *Review Progress*).
- [x] 1.3 The attributes read: `github_detail.rs` / `bitbucket_detail.rs` request builders (fixed path `.gitattributes` at the cached head), `pull_request_read.rs` over the injected I/O, classification as file text reads (404 → none), `pull_request_cache.rs` keeps it per head commit, `service.rs` fires it when progress is first asked for at a head and raises `review-progress-changed` when learnt; the diff's whole new version used instead when the pull request changes `.gitattributes`. Hermetic tests for each path (`github-pull-requests`: *GitHub Privacy and Safety*; `bitbucket-pull-requests`: *Privacy and Safety*).

## 2. Frontend

- [x] 2.1 Word the reason "Generated (.gitattributes)" wherever a skip pattern's reason shows (`src/pullRequestView.ts`, navigator tooltip, Viewed control's Review menu), tested.
- [x] 2.2 Story: a pull request with generated `dist/` files in the Skipped section.

## 3. Verification

- [x] 3.1 `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME bun run coverage`.
- [x] 3.2 `bun run build`, `bun run lint`, `bun test`.
- [x] 3.3 Mutants over this change's openspec-app diff (`-f 'crates/openspec-app/src/*.rs'`), no survivors.
