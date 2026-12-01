# Comment on a Range of Lines and Suggest Changes

## Why

A review comment could anchor to one line only, so a remark about a block of code had to pick one of its lines, and a concrete replacement had to be typed out by hand. GitHub and BitBucket both accept comments over a range of lines, and GitHub turns a `suggestion` block into a change the author can apply.

## What Changes

- The new-comment editor offers "From line … to N": any earlier line of the same hunk and side, which makes the comment span that range.
- On GitHub's new side, Suggest change appends a `suggestion` block quoting the chosen lines to the body, for the reviewer to edit.
- Draft items carry an optional start line, validated to lie within one hunk; drafts stored before this read as single-line. Recovery keeps it, moving an item onto a new line drops it.
- Submission sends the range: GitHub's `startLine`/`startSide`, BitBucket's `start_to`/`start_from`.
- Also recorded: a BitBucket merge reads the live commits first and merges only on the commits last read (shipped with the previous change's follow-up).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pull-request-actions`: ranged inline items; suggestions are body Markdown; the BitBucket merge pin.
- `github-pull-requests`, `bitbucket-pull-requests`: review writes include ranged comments.
- `pull-request-viewer`: a ranged draft renders at its last line and names its range.

## Impact

- `openspec-app`: `review_actions.rs` (item shape, range validation, recovery), `github_review.rs`, `bitbucket_review.rs`, the two submission runners in `service.rs`.
- Frontend: `src/reviewAnchors.ts` (`rangeLines`, `suggestionBlock`), the line composer and draft cards in `PullRequestView.tsx`, the draft editor and types.
