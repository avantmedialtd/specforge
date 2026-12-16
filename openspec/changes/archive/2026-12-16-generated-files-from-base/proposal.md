# Generated Files Follow the Base Branch

## Why

The `generated-files` change skips the files a pull request's root `.gitattributes` marks `linguist-generated`, reading that file at the pull request's **head** commit, and drops them from the files the review counts. The head is the author's to write: a pull request that adds `src/** linguist-generated`, by mistake or on purpose, would move its own source files out of the review.

Reading the base instead is not enough. The base is not always reviewed code: in a stacked pull request, or one retargeted to a branch the author owns, the author controls the base too. On BitBucket the 12-hex base may also resolve to a branch of that name, which is unverified. As long as generated files leave the count, whoever controls `.gitattributes` decides what goes unreviewed.

So SpecForge follows GitHub's convention: a generated file is labelled and starts collapsed, but it stays a file to review and counts in "n of m files viewed". A reader who wants real skipping uses their own skip patterns, which nobody else writes.

## What Changes

- **Generated files collapse, never skip.** A generated file is labelled "Generated (.gitattributes)" in its header, starts collapsed once, and carries a quiet "generated" marker in the file tree. It counts among the files to view, Previous/Next reach it, and marking it works as for any file. Only skip patterns skip.
- **The progress flags it.** Each file's progress carries `generated: bool`. `reason` names only a skip pattern, and a mark no longer includes a file for being generated.
- **The base branch's attributes decide.** The attributes read fetches `.gitattributes` at the cached detail's base commit, the base branch's, never the pull request's own, and never from the diff.
- **`.gitattributes` is never generated**, nor a file renamed out of it, in any case of its name.
- **The base must be a whole commit id.** GitHub sends nothing for a base that is not 40 hexadecimal digits, as BitBucket already checks its base with `is_payload_commit`.
- **A push keeps the read.** The attributes, and a read in flight, are kept per base and credential, whatever the head.
- **A pull request that changes `.gitattributes` says so.** Files shows a note above its file list: "This pull request changes .gitattributes; generated files follow the base branch's".

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pull-request-viewer`: *Generated Files Are Skipped* labels, collapses and counts generated files rather than skipping them, reads the base commit, never the diff, never marks `.gitattributes`, and notes a pull request that changes it; *Review Progress* returns `match(f)` to skip patterns only and describes the generated flag.
- `github-pull-requests`: the attributes read names the base commit as its `ref`, and only a 40-hex base is sent.
- `bitbucket-pull-requests`: the attributes read fetches `src/{base}/.gitattributes`.

## Impact

- `crates/openspec-app`: `review_progress.rs` (generated is a flag, not a skip reason; `SkipReason::Generated` and `ReviewWrite::including_generated` removed), `pull_request_cache.rs` (attributes and the in-flight read kept per base and credential; `attributes_in_diff` and `keep_learnt` removed; `.gitattributes` exempt by old or new path, case-insensitively), `github_detail.rs` / `bitbucket_detail.rs` (the read names the base; a base that is not a commit id sends nothing), `service.rs`, `tests/wire_shape.rs`, and their tests.
- Frontend: `src/types.ts` (`generated` on `FileReviewProgress`; `SkipReason` is `"pattern"`), the header label, collapse-once and tree marker (`src/pullRequestView.ts`, `src/pullRequestWorkspace.ts`, `PullRequestView.tsx`, `DiffView.tsx`), the note in Files, and the `GeneratedFiles` and `GitattributesChanged` stories.
- No new command, request or setting.
