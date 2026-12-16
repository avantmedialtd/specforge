## Context

The rail (`GraphRail.tsx`) renders the commit graph of the repository the tree selection belongs to, and a placeholder otherwise, which is what a pull request gets (`commit-graph`: *Commit-Graph Rail Pane*). Pull-request reads go through `AppService`'s scoped, budgeted, single-flight machinery (`pull_request_cache.rs`, `pull_request_read.rs`). GitHub's detail query is a compile-time constant with variables. BitBucket's detail read follows only payload links that pass `followable_link`.

## Goals / Non-Goals

**Goals:** a pull request's commits in the rail; new-since-last-look marking; no change to detail reads.

**Non-Goals:** per-commit diffs (each would be a new request kind); commits past the newest 100 (GitHub) or 50 (BitBucket), which link to the provider instead; the terminal frontend.

## Decisions

### D1. A separate, on-demand read rather than a wider detail read

- *Rejected: add commits to the detail read.* On BitBucket that is a sixth GET on every read, which changes *BitBucket Detail Reads*' counts and spends budget on readers who never open the rail. On GitHub it would grow the detail query's cost for the same reason.

The commits read fires once, when the rail shows the pull request with no kept commits for its current commits, and is kept with the cached detail under `keep_fetched`'s terms.

### D2. GitHub: a second constant query

```graphql
query SpecForgePullRequestCommits($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    commits(last: 100) { totalCount nodes { commit {
      oid messageHeadline committedDate url author { name user { login } }
    } } }
  } }
}
```

Its replies are classified as the detail query's are. A `url` is kept only when it starts with `https://github.com/`.

### D3. BitBucket: the payload's `links.commits`

The detail read keeps `links.commits` in `ReadLinks` when it passes `followable_link`. The commits read sends one GET of it with `pagelen=50`, follows no redirect and reads no `next` link. A missing or unfollowable link makes the read unavailable. A commit's `links.html.href` is kept only when it starts with `https://bitbucket.org/`.

- *Rejected: build `…/pullrequests/{id}/commits` from the row.* The payload link is BitBucket's own statement of where commits live, and it is checked like the diff links.

### D4. "New" is relative to the last mark

Commits come newest first. When review progress names a `lastMarkedHead` found in the list, every commit before it in the list is new. When it is not found (rebased away), nothing is marked new and the rail says the history changed since the last mark.

## Risks / Trade-offs

- **A force-push rewrites history.** → The kept commits drop with the detail's commits, and "new" falls back as D4 says.
- **Large pull requests.** → The rail says "Showing the newest 100 of 240" with the provider link, the same notice pattern as omitted comments.
