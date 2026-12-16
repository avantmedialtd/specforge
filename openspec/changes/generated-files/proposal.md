# Treat Generated Files as GitHub Does

## Why

Repositories mark generated output in `.gitattributes` (`linguist-generated`): lockfiles, compiled bundles, snapshots, generated clients. GitHub collapses those files in a pull request and leaves them out of the diff stats a reviewer reads. SpecForge shows them as ordinary files to review, so they take a place in "files to view", in Next/Previous and in the reviewer's attention. The only way out today is to write skip patterns by hand, duplicating what the repository already says.

## What Changes

- **Generated files are skipped by default.** A file that the head commit's root `.gitattributes` marks `linguist-generated` (set, or any value but `false`, as linguist reads it) gets the skipped state, exactly as a skip pattern's match does:
  - it is left out of the files to view and of Next/Previous;
  - it is listed in the closed "Skipped" section;
  - the reader can still include it, or mark it viewed;
  - a stored mark still wins.
  
  Its reason reads "Generated (.gitattributes)" where a skip pattern's reason shows.
- **One attributes read per head commit, on demand.** When a pull request's review progress is first asked for at a head commit, the service reads that commit's root `.gitattributes`. It uses the diff when the pull request changes the file; otherwise it sends one GET:
  - GitHub: a contents GET at the head;
  - BitBucket: a `src` GET at the head.
  
  It keeps the result with the cached detail. A missing file means nothing is generated, and a failed read changes nothing and is retried once after each detail read, the same commits' included. When the attributes land, a `review-progress-changed` notice re-reads progress.
- **Only `linguist-generated`, only the root file.** No other attribute and no nested `.gitattributes` is honoured.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pull-request-viewer`: a file's skipped state also follows `linguist-generated` from the head's root `.gitattributes`; a new attributes read.
- `github-pull-requests`, `bitbucket-pull-requests`: their privacy requirements name the attributes read, the one read of a fixed path outside the listed files.

## Impact

- `crates/openspec-app`:
  - `review_progress.rs`: the state rule.
  - A pure `gitattributes.rs`, tested: the gitattributes pattern subset and the `linguist-generated` macro forms.
  - `pull_request_cache.rs`, `pull_request_read.rs`, `github_detail.rs`, `bitbucket_detail.rs`, `service.rs`.
  - `tests/wire_shape.rs`, since a file's progress names its generated reason.
- Frontend: `src/types.ts`, the reason wording, stories.
- No new command or setting. Unchanged:
  - skip patterns and inclusions;
  - the detail read's requests;
  - commit detail, which has no review progress.
