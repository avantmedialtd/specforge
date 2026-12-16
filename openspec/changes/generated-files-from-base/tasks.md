## 1. Service (openspec-app)

- [x] 1.1 `github_detail.rs` / `bitbucket_detail.rs`: the attributes read names the cached detail's base commit (`ref=<base>`; BitBucket `src/{base}/.gitattributes`, the base checked by `is_payload_commit`); update the request tests (`github-pull-requests`: *GitHub Privacy and Safety*; `bitbucket-pull-requests`: *Privacy and Safety*).
- [x] 1.2 `pull_request_cache.rs`: attributes kept per base commit (with head, base and credential as now); remove `attributes_in_diff`, `keep_learnt` and the diff path; tests that a pull request adding or modifying `.gitattributes` still reads the base's (`pull-request-viewer`: *Generated Files Are Skipped*).
- [x] 1.3 `service.rs` / `gitattributes.rs` callers: `.gitattributes` itself is never in the generated set; test with `* linguist-generated`.

## 2. Frontend

- [x] 2.1 `src/pullRequestView.ts`: pure `changesGitattributes(detail)` (a listed file whose old or new path is `.gitattributes`) and the note's wording; tests.
- [x] 2.2 `src/components/PullRequestView.tsx`: the note above Files' file list while it holds; a story where a pull request adds `.gitattributes` marking `src/**` and nothing under `src/` is skipped.

## 3. Collapse, never skip (security review)

- [x] 3.1 `review_progress.rs`: generated is no longer a skip reason; `match(f)` is skip patterns only, each file's progress carries `generated: bool`, `SkipReason::Generated` and `ReviewWrite::including_generated` removed; `wire_shape.rs` and `src/types.ts` updated.
- [x] 3.2 `pull_request_cache.rs` / `gitattributes.rs`: `.gitattributes` exempt by old or new path, ASCII case-insensitively; `keep_attributes` and the in-flight read keyed on base plus credential, not head, the generation check kept; tests.
- [x] 3.3 `github_detail.rs`: a base that is not 40-hex sends nothing; tests.
- [x] 3.4 `service.rs`: marks no longer include generated files; tests that a generated file is flagged, counted and marked as any file.
- [x] 3.5 Frontend: "Generated (.gitattributes)" in the header, collapse once through `DiffViewHandle.collapse` (pure `newlyGenerated`), the tree's "generated" marker and tooltip; the generated skip wording removed, the Skipped tooltip back to patterns only; `changesGitattributes` case-insensitive; tests.
- [x] 3.6 Stories: `GeneratedFiles` shows the collapsed, counted files; `GitattributesChanged` kept.

## 4. Verification

- [x] 4.1 `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME -u GH_TOKEN -u GITHUB_TOKEN cargo test --workspace`, the same prefix for `bun run coverage`.
- [x] 4.2 `bun run build`, `bun run lint`, `bun test`, `bun run storybook:build`.
- [x] 4.3 Mutants over this change's openspec-app diff (`-f 'crates/openspec-app/src/*.rs' -j 2`), no survivors.
