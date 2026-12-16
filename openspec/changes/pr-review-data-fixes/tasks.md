## 1. Detail model (openspec-app)

- [x] 1.1 In `crates/openspec-app/src/pull_request_detail.rs`, add to `PullRequestDetail` and `ReadParts`: `state: PullRequestState` (`open` | `closed` | `merged`, string-valued, `rename_all = "camelCase"`), `reviewers: Vec<DetailReviewer>` (`name`, `stance`: `approved` | `changesRequested` | `dismissed` | `commented`), `awaited_reviewers: Vec<String>`, `awaited_teams: u32`, `omitted_comments: u32`, `omitted_threads: u32`; carry them through the detail assembly and every literal in tests (`pull-request-viewer`: *Pull-Request State and Reviewers*, *Detail Lists Keep the Newest Entries*).
- [x] 1.2 Extend `crates/openspec-app/tests/wire_shape.rs` fixtures with the new fields and assert the exact wire values of `PullRequestState` and the reviewer stance, and mirror every new type and field by hand in `src/types.ts`.

## 2. GitHub detail read

- [x] 2.1 In `crates/openspec-app/src/github_detail.rs`, change `DETAIL_QUERY`: `state`; `reviews(last: 50, states: […]) { totalCount nodes {…} }`; `comments(last: 100) { totalCount nodes {…} }`; `reviewThreads(last: 100) { totalCount nodes { … root: comments(first: 1) { nodes {…} } latest: comments(last: 49) { totalCount nodes {…} } } }`; `reviewRequests(first: 20) { nodes { requestedReviewer { __typename … on User { login } … on Mannequin { login } … on Bot { login } } } }` — never a field of `Team` (it needs `read:org`, which the documented token lacks; design D7). Update `the_detail_query_is_a_read_only_constant` (`pull-request-viewer`: *GitHub Detail Reads*, *Detail Lists Keep the Newest Entries*).
- [x] 2.2 Keep bodyless submitted reviews as conversation entries (empty body), still never deletable (`pull-request-viewer`: *Pull-Request View*).
- [x] 2.3 Merge each thread's `first` and `latest` windows by id in order, drop `PENDING` comments after counting, and compute `omitted_comments` (conversation comments, reviews and thread comments) and `omitted_threads` as `max(0, totalCount − received)`; a missing `totalCount` counts nothing.
- [x] 2.4 Derive `state` (`OPEN`/`CLOSED`/`MERGED`, unknown → open), `reviewers` (latest approval, request for changes or dismissal per author over the reviews in submission order, else commented; the pull request's author and deleted accounts excluded) `awaited_reviewers` (users, bots and mannequins by login, de-duplicated) and `awaited_teams` (every other `__typename`, `Team` and `EnterpriseTeam` included).
- [x] 2.5 Unit-test each: a bodyless approval kept; a later bodyless approval after a request for changes; author excluded; a user named and a team counted, the query holding no `on Team` fragment; a 60-comment thread keeps the root and the newest 49 and counts 10; totals absent count nothing; state mapping.

## 3. BitBucket detail read

- [x] 3.1 In `crates/openspec-app/src/bitbucket_detail.rs`, read `state` from the pull-request payload (`OPEN` → open, `MERGED` → merged, `DECLINED` / `SUPERSEDED` → closed, unknown → open).
- [x] 3.2 Derive `reviewers` from `participants` (approved, or `state == "changes_requested"`, excluding the author by account) and `awaited_reviewers` from `reviewers` that did neither, reusing `bitbucket.rs`' `same_account` / `has_approved` / `has_requested_changes` (make them `pub(crate)`); a participant or reviewer is named by `display_name`, else `nickname`.
- [x] 3.3 `awaited_teams` is always 0 on BitBucket, whose reviewers are people. Keep the comment listing's `size` from `pages` and set `omitted_comments = max(0, size − received)`; `omitted_threads` stays 0.
- [x] 3.4 Unit-test the state mapping, the reviewer derivation (author excluded, awaited reviewer, a reviewer who approved not awaited) and the omitted count.

## 4. Frontend decisions

- [x] 4.1 `src/reviewAnchors.ts`: anchor a current ranged thread at its `line` on its `side` when that line is rendered; outdated, line-less and unrendered ones keep the preamble. Update `reviewAnchors.test.ts` (`pull-request-viewer`: *Changed Files in the Pull-Request View*; `pr-review-workspace`: *Discussion Index and Contextual Jumps*).
- [x] 4.2 `src/pullRequestView.ts`: replace `reviewerStates(conversation)` with the detail's `reviewers` and `awaitedReviewers`; add the wording for a bodyless review line, the state chip ("Merged", "Closed" / BitBucket "Declined"), and the omitted notices ("40 older comments are not shown", "3 older threads are not shown"); fix the BitBucket not-listed copy to "you authored or were asked to review". Update `pullRequestView.test.ts`.
- [x] 4.3 `src/pullRequestActions.ts`: decide which of Merge, Close and Reopen are offered from provider, listed and state, and the merged / left-the-list wording (`pull-request-actions`: *Immediate Pull-Request Actions*). Update `pullRequestActions.test.ts`.

## 5. Frontend components

- [x] 5.1 `src/components/PullRequestConversation.tsx` / `PullRequestComment.tsx`: render a review entry with an empty body as one line (reviewer, decision, time) with no card, Reply, Edit or Delete.
- [x] 5.2 `src/components/PullRequestView.tsx`: Overview Reviews lists `detail.reviewers`, then awaited reviewers by name and `awaitedTeams` as a count ("and 1 team"); the header shows the state chip when not open; Discussion and Files show the omitted notices with the provider link.
- [x] 5.3 `src/components/PullRequestStateActions.tsx`: apply 4.3's gating and wording.
- [x] 5.4 Styles for the review line, the state chip and the notices in `src/styles/base.css`, tokens only.
- [x] 5.5 Storybook: extend `.storybook/world/pullRequests.ts` fixtures and add stories in `src/PullRequest.stories.tsx` for a merged pull request, a bodyless approval with awaited reviewers, a ranged thread at its line, and omitted comments.

## 6. Verification

- [x] 6.1 `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace`, `bun run coverage`.
- [x] 6.2 `bun run build`, `bun run lint`, `bun test`.
- [x] 6.3 Mutants over this change's diff of `openspec-app` (`cargo mutants --in-diff`), with no survivor.
- [x] 6.4 Visual check of the new stories in Storybook, desktop and phone widths.
