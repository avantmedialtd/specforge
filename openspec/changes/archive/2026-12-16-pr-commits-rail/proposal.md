# Show a Pull Request's Commits in the Rail

## Why

With commit history on, opening a pull request leaves the right rail on a placeholder, "No repository", because the rail follows tree selection and a pull request isn't one. A reviewer returning to a pull request most wants its commits: what was pushed, by whom, and which commits came after their last look. Today that means opening the provider's page.

## What Changes

- **The rail shows the pull request's commits.** While the detail pane shows a pull request and commit history is on, the rail lists that pull request's commits, newest first: short id, headline, author and age.
  - Commits pushed after the reader's last viewed mark (review progress's `lastMarkedHead`) are marked "new".
  - Each commit links to its page on the provider, through the same link rules as other pull-request links.
- **One commits read, on demand.** The list is read when the rail first shows it, and kept while the pull request's commits stay the same:
  - GitHub: one constant read-only GraphQL query with the reference as variables, for the newest 100 commits.
  - BitBucket: one GET of the payload's own `links.commits`, validated as a detail read validates payload links, for one page of 50.
  
  Reads stay scoped to listed pull requests and spend the detail budget. Detail reads themselves are unchanged.
- The placeholder remains for an unavailable read, with the reason.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `commit-graph`: while a pull request is shown, the rail shows its commits instead of the placeholder.
- `pull-request-viewer`: a commits read, its outcomes, requests and caching.
- `github-pull-requests`, `bitbucket-pull-requests`: their privacy requirements name the commits read.

## Impact

- `crates/openspec-app`:
  - `github_detail.rs`: a second constant query.
  - `bitbucket_detail.rs`: `ReadLinks` keeps `links.commits`.
  - `pull_request_cache.rs`: kept commits.
  - `pull_request_read.rs`, `service.rs`, `tests/wire_shape.rs`.
- A new command `get_pull_request_commits`, in all four places plus `build.rs`, granted only in `crates/specforge/capabilities/main.json`: the pull-request window has no rail, so `pull-request.json` does not grant it.
- Frontend:
  - `src/types.ts`, `src/api.ts`.
  - A `PullRequestCommitsRail` component in the rail slot (`App.tsx` / `GraphRail.tsx`).
  - Wording in `src/pullRequestView.ts`, styles, stories.
- Unchanged:
  - the detail read's requests and counts;
  - the repository graph for tree selections;
  - the rail's absence while commit history is off;
  - the terminal frontend.
