## 1. Service (openspec-app)

- [x] 1.1 A `PullRequestCommit` (`id`, `headline`, `author`, `committedAtUnix`, `url: Option<String>`) and `PullRequestCommitsOutcome` (`commits { commits, total }`, `changed`, `failed { reason }`), tagged as the other outcomes; extend `tests/wire_shape.rs`; mirror in `src/types.ts`.
- [x] 1.2 `github_detail.rs`: the constant `SpecForgePullRequestCommits` query (design D2), its parsing (URL prefix check) and reply classification as the detail query's; tests for the query constant, parsing and each failure (`pull-request-viewer`: *Pull-Request Commit Reads*; `github-pull-requests`: *GitHub Privacy and Safety*).
- [x] 1.3 `bitbucket_detail.rs`: keep `links.commits` in `ReadLinks` when `followable_link` accepts it; the commits GET with `pagelen=50`, no `next`, no redirect; parsing (`hash`, `message` first line, `author.user.display_name` or `author.raw`, `date`, `links.html.href` prefix check); tests (`bitbucket-pull-requests`: *Privacy and Safety*).
- [x] 1.4 `pull_request_cache.rs` / `pull_request_read.rs` / `service.rs`: `AppService::pull_request_commits` with scoping, budget, deadlines and single flight; keep commits under `keep_fetched`'s terms; `changed` when commits differ.

## 2. Command

- [x] 2.1 `get_pull_request_commits` in `src/api.ts`, `crates/specforge/src/commands.rs`, `lib.rs`, `build.rs` `APP_COMMANDS`, granted only in `crates/specforge/capabilities/main.json` (never `pull-request.json`), `crates/specforge-web/src/dispatch.rs`.

## 3. Rail

- [x] 3.1 `src/pullRequestView.ts`: pure `commitMarks(commits, lastMarkedHead)` (new set, or "history changed"), age wording reused from the header, the "Showing the newest N of M" notice; tests.
- [x] 3.2 A `PullRequestCommitsRail` component: rendered in the rail slot while the detail pane shows a pull request (`App.tsx` passes it in place of `GraphRail`'s placeholder), reading commits once per commits, escaped headlines, provider links through the existing link rules, the placeholder with the reason on failure (`commit-graph`: *Commit-Graph Rail Pane*). The detached pull-request window has no rail and reads nothing.
- [x] 3.3 Stories: the rail with new commits, a rewritten history, and a failure (`.storybook/world/` answers the command).

## 4. Verification

- [x] 4.1 `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME bun run coverage`.
- [x] 4.2 `bun run build`, `bun run lint`, `bun test`.
- [x] 4.3 Mutants over this change's openspec-app diff (`-f 'crates/openspec-app/src/*.rs'`), no survivors.
- [x] 4.4 Visual check of the rail in Storybook (`App` story with a pull request open and commit history on).
