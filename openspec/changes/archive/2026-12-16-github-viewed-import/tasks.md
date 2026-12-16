## 1. Service (openspec-app)

- [x] 1.1 `github_detail.rs`: `files(first: 100) { totalCount nodes { path viewerViewedState } }` in `DETAIL_QUERY` (update the query-shape test); parse the `VIEWED` paths into `provider_viewed` (`pull-request-viewer`: *GitHub Viewed Marks Can Be Imported*). Tests.
- [x] 1.2 `pull_request_detail.rs`: `provider_viewed: Vec<String>` on the detail and `ReadParts` (empty on BitBucket); fix every literal; extend `tests/wire_shape.rs`; mirror in `src/types.ts`.

## 2. Frontend

- [x] 2.1 `src/pullRequestView.ts`: pure `importableViewed(detail, progress)` (listed, unviewed or partly viewed, not skipped) and the notice wording; tests.
- [x] 2.2 `src/components/PullRequestView.tsx`: the notice in Files with Mark them viewed (one `set_file_viewed` per file through the existing mark path, no advance of selection), dismissible per commits.
- [x] 2.3 Story: Files with the import notice.

## 3. Verification

- [x] 3.1 `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME bun run coverage`.
- [x] 3.2 `bun run build`, `bun run lint`, `bun test`.
- [x] 3.3 Mutants over this change's openspec-app diff (`-f 'crates/openspec-app/src/*.rs'`), no survivors.
