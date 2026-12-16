## 1. Rows (openspec-app)

- [x] 1.1 `crates/openspec-app/src/pull_requests.rs`: `PullRequestSummary` gains `head_commit: Option<String>`, `commits: Option<u32>`, `comments: Option<u32>`; extend `tests/wire_shape.rs`; mirror in `src/types.ts`.
- [x] 1.2 `github.rs`: the `Row` fragment reads `headRefOid`, `commits(last: 1) { totalCount nodes {…} }` and `totalCommentsCount` (a scalar: conversation and review comments; the per-thread `reviewThreads(first: 100) { nodes { comments { totalCount } } }` would add 10,000 connection requests, about 100 points, per refresh); parse into the row (absent stays `None`); update the query-shape tests (`github-pull-requests`: *GitHub Rows Carry Commit and Comment Signals*).
- [x] 1.3 `bitbucket.rs`: parse `source.commit.hash` and `comment_count` into the row, `commits: None` (`bitbucket-pull-requests`: *BitBucket Rows Carry Commit and Comment Signals*). Tests for present and absent values.
- [x] 1.4 Fix every `PullRequestSummary` literal in tests and in the TUI / web crates.

## 2. Badge

- [x] 2.1 `src/pullRequestUpdates.ts`: signals and baselines carry the head commit and the comment count (and commit count where present); `readBaselines` accepts the old shape; the reason names each kind of news in order (`spec-browser`: *Pull-Request Update Badges*). Tests in a new `src/pullRequestUpdates.test.ts` (if none exists) for each reason, falling counts and old baselines.

## 3. Changed since viewed

- [x] 3.1 `src/components/PullRequestView.tsx` (`PullRequestFiles`): the notice with Show them (filter Changed since review, select the first such file in `groupedFileOrder`), dismissible per commits (view state) (`pr-review-workspace`: *Files Offers What Changed Since Viewed*). Wording in `src/pullRequestView.ts`, tested.

## 4. Stories and verification

- [x] 4.1 Storybook: a tree row with "2 new commits · 3 new comments" (`.storybook/world/`), and Files with the changed-since notice.
- [x] 4.2 `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME bun run coverage`.
- [x] 4.3 `bun run build`, `bun run lint`, `bun test`.
- [x] 4.4 Mutants over this change's openspec-app diff (`-f 'crates/openspec-app/src/*.rs'`), no survivors.
