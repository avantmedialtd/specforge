# Withhold a Pull Request's File Only for Its Own Size

## Why

A pull-request file that changes seven lines can open as "Diff not loaded". Nothing is wrong with the file: the files listed before it spent the cumulative budget (3,000 changed lines, or 1 MiB of patch text), so every file after them is withheld, whatever its size.

That budget earns its keep on a commit, where git is read as a stream and stopping early saves the read. A pull request's diff has already arrived whole. Its withheld hunks sit parsed in the cache, and "Load diff" shows them with no request. Withholding a small file there saves nothing and costs the reader a click per file.

## What Changes

- **A pull request's file is withheld only for its own size.** The per-file limits stay: more than 500 changed lines, or more than 64 KiB of patch text. The cumulative line and text totals no longer apply to a pull request, on GitHub and BitBucket alike.
- **Commits are unchanged.** Commit detail keeps both the per-file limits and the cumulative ones, since they bound its streamed read.
- **Nothing else moves.** A file GitHub sent without its patch still arrives withheld and loads from GitHub. The 8 MiB per-file ceiling, the "Load diff" control, automatic loading as you scroll, review progress and hunk keys are as they were.

A pull request with many mid-sized files now renders all of them on first paint, where it used to stop at 3,000 changed lines.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `diff-view`: the budgets become two rules, a commit's (per-file and cumulative) and a pull request's (per-file only).
- `pull-request-viewer`: the changed files no longer take commit detail's budgets; a file is withheld only for its own size.

## Impact

- `crates/openspec-core/src/diff.rs`: a per-file-only decision beside `eager_files`.
- `crates/openspec-app/src/pull_request_detail.rs`: `assemble` uses it.
- No wire shape, command, event or setting changes. The frontend is untouched.
