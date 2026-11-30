# Group Files in the Pull-Request File Tree

## Why

Files a skip pattern matches (lockfiles, snapshots, generated output) sit in the file tree among the files to review, each with its own row and directories, and so do the tests, which most readers leave until they have read the change itself. On a large pull request the files that need reading first are hard to find among the rest.

## What Changes

- In the Files navigator, skipped files leave the tree for one section at its foot, labelled "Skipped" with its count and closed until the reader opens it. It opens by itself for the file being read.
- A reader can define their own **file groups** in Settings, per repository: a name ("Tests") and a list of patterns, written as skip patterns are. Each group's files leave the tree of that repository's pull requests for a section of their own, after the ungrouped files and before Skipped, open until the reader closes it.
- Grouping is presentation only: a grouped file is reviewed, counted and marked exactly as before.
- Previous and Next follow the tree: ungrouped files first, then each group's.
- While a search or a filter narrows the list, the tree stays one flat list of matches, as today.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pr-review-workspace`: the navigator's sections, and the order Previous and Next step in.
- `pull-request-viewer`: the review file groups setting, its commands and event, and the group named on each file of the review progress.

## Impact

- Service: `crates/openspec-app/src/review_groups.rs` (new), `settings.rs` (`reviewFileGroups`, keyed by repository), `review_progress.rs` (`group` per file, `groups` on the read), `service.rs`, `events.rs` (`review-file-groups-changed`).
- Transports: two commands, `get_review_file_groups` and `set_review_file_groups`, on the desktop (`commands.rs`, `lib.rs`, `build.rs`, the main capability) and the web (`dispatch.rs`).
- Frontend: `DiffView.tsx`, `PullRequestView.tsx`, `IntegrationsGroup.tsx`, `diffFiles.ts`, `diffLayout.ts`, `fileGroups.ts` (new), `pullRequestWorkspace.ts`, `api.ts`, `types.ts`, `base.css`.
- One new per-surface view-state key, `specforge.prFileGroupsClosed`. No provider read is added.
