# Bring GitHub's Viewed Marks Over on Request

## Why

A reviewer who started a review on github.com has already ticked files "Viewed" there. In SpecForge those files read as unviewed, so the reviewer has to tick them again, or lose track of where they were. GitHub reports each file's viewed state to the viewer (`viewerViewedState`), and SpecForge already reads the files' total in the same query.

## What Changes

- **The detail knows what GitHub calls viewed.** GitHub's detail query also reads, for the first 100 files, each path's `viewerViewedState`, and the detail carries the paths GitHub reports `VIEWED`. The query stays a constant, and the read sends no extra request. BitBucket has no such state and carries none.
- **One click to import.** When some of those paths are not viewed here, Files shows a notice: "12 files you marked viewed on GitHub aren't viewed here". Its "Mark them viewed" control marks each of them viewed locally through the existing mark path (`set_file_viewed`), at its current patch.
- **Nothing is written to GitHub, and nothing is imported by itself.** Local marks never change without the reader's click. Files that are skipped, already viewed or changed since viewed here are left alone.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pull-request-viewer`: the GitHub detail carries the paths GitHub reports viewed; Files offers to import them as local marks.

## Impact

- `crates/openspec-app/src/github_detail.rs`: the query's `files(first: 100)` gains `nodes { path viewerViewedState }`.
- `pull_request_detail.rs`: `providerViewed: Vec<String>`, empty on BitBucket.
- `tests/wire_shape.rs`.
- Frontend:
  - `src/types.ts`;
  - the notice in `src/components/PullRequestView.tsx` and its wording in `src/pullRequestView.ts`;
  - a story.
- No new command, request, setting or GitHub write.
