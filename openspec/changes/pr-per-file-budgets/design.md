# Design

## Context

`openspec-core`'s `diff.rs` holds the budgets as pure functions. `eager_by_lines` and `ByteBudget` drive a commit's streamed read. `eager_files` applies the same decision to sizes already in memory, and `pull_request_detail::assemble` is its only production caller. A file `assemble` withholds keeps its hunks in `CachedFile.withheld`, so its load is a cache read.

## Decisions

### A second pure function, not a flag

`diff.rs` gains `eager_alone`, which decides each file by the two per-file limits and nothing else. `assemble` calls it in place of `eager_files`.

`eager_files` stays as it is. The commit tests use it as the reference a streamed read must equal, and a boolean parameter on it would put two rules behind one name.

### The per-file limits stay

A file past 500 changed lines or 64 KiB is still withheld. Those limits protect the page from one generated or minified file, which is a different problem from the one reported, and the user chose to keep them.

### No new bound on the page

The initial page of a pull request is now bounded only by what the provider sends: BitBucket's diff is read up to 8 MiB, and GitHub lists at most 3,000 files and omits large patches itself. No replacement total is added. If first paint of a very large pull request proves slow, the fix belongs in rendering (the open performance follow-up), not in hiding small files.

### Reused details keep their verdicts

A re-read that reuses the cached files passes them through with the verdicts they were cached under. The cache is memory-only, so an old verdict cannot outlive the process that made it; no migration is needed.

## Risks

- **A large pull request paints more lines at once.** Accepted with the choice. Every row is still drawn by plain functions, and folded hunks still defer their tokens.
- **The payload over IPC and SSE grows for such a pull request.** It is bounded by the provider ceilings above.
