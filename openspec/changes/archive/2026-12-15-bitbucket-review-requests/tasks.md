## 1. Discovery in `openspec-app`

- [x] 1.1 Add `review_requested` to `BitbucketPullRequestsState` with a `rows()` iterator; carry it through `degrade_to_stale`, `is_news` and `next_state`
- [x] 1.2 Build the repository-listing and reviewer-query URLs (encoded `q`, uuid vs account_id field, review `fields`) and parse the repository page, keeping repos updated within 30 days
- [x] 1.3 Run the scan after authored paging: workspace order, 15-repo cap across workspaces, 403/404 skip, any other failure ends the scan; parse the author display name and stable ids; drop rows the authored list holds
- [x] 1.4 Scan cadence in the poll loop (`max(600 s, interval)`, due on credential change or a non-ok snapshot) with carry-forward of rows and private context; a 429 sets the deadline; `FailureLog` reports a changed scan failure
- [x] 1.5 Keep per-row author ids privately and return `ReviewRequested` provenance with the actor-kind author id from `authorisation_context`
- [x] 1.6 Lower `DETAIL_BUDGET` to 280 and update the budget arithmetic in the comments

## 2. Consumers

- [x] 2.1 Read both lists in `pull_request_detail.rs` (`listed_row`), `service.rs` (open check, links input with `ReviewRequested` role, update signals) and any other `.pull_requests` lookup
- [x] 2.2 Extend `tests/wire_shape.rs` fixtures with `reviewRequested`

## 3. Frontend

- [x] 3.1 Mirror `reviewRequested` in `src/types.ts`; tag BitBucket review rows `reviewRequested` in `pullRequestTree.ts`; read both lists in `routing/resolve.ts`, `changeNavigation.ts` and `IntegrationsGroup.tsx`
- [x] 3.2 Update the Integrations Settings copy about decisions
- [x] 3.3 Tests and a Storybook story for a BitBucket review-requested row

## 4. Verification

- [x] 4.1 `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `cargo test`
- [x] 4.2 `bun run coverage` at 100% and `cargo mutants --in-diff` with no survivors
- [x] 4.3 `bun run lint`, `bun test`, type check
- [x] 4.4 Visual check of a review-requested BitBucket row in the browser loop
