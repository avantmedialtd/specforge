# Design

## Context

The review navigator draws every listed file in one directory tree. A row's review mark already says when a skip pattern matches it, and Previous/Next already pass over such files, but their rows and directories still take the tree's space. Skip patterns are a global application setting, validated and matched in Rust alone and carried to the view by the review-progress read.

## Decisions

### D1. Sections at the foot, not hidden lists

Grouped and skipped files stay reachable from the tree: each section is a tree row with `aria-expanded`, so the existing keyboard contract (arrows, Home/End, Enter) covers it with no new handling. Hiding skipped files behind the Skipped filter alone was rejected: a reader would have to change filter to open a lockfile, and the tree would no longer account for every file.

### D2. Each section is a tree of its own

`groupNavigatorTree` divides the already-built tree by a key per file and compacts the directory chains each part is left with, so no part shows a directory holding nothing but another part's files. When every file lands in one part there are no sections: a group of everything is no group.

### D3. Sections are for the unfiltered tree

The host leaves grouping out while a search query or a filter other than All is in effect. A match hidden in a closed section would make the count beside the filter disagree with the rows shown.

### D4. Groups follow the skip patterns' path end to end

A group is a name and a pattern list. Patterns are the skip patterns' own (`review_skip.rs` compiles and matches them), so there is one syntax to learn and one matcher to trust. The lists are an application setting (`reviewFileGroups`, a map from repository to its list), validated only by its setter, degraded rather than failed when a hand-edited file holds something a list would not be accepted with, and announced by a direct emit (`review-file-groups-changed`) as the skip patterns are. Matching in the frontend was rejected for the reason `review-skip-patterns` D4 gives.

### D5. The progress read names each file's group

`get_review_progress` already carries per-file rule results (`matched`). It gains `group` per file and `groups`, the names in the reader's order, so the view needs no second read and regroups on the same reload that a rule change already triggers. `progress_grouped` takes the compiled groups; the four-argument `progress` remains for the tests that predate them.

### D6. Grouping never touches review state

A group changes where a file is listed and when it is stepped to. It changes no state, no count and no mark: a reader who wants files out of the review has skip patterns. A skipped file is listed under Skipped whatever group matches it, since "not reviewing this" is the stronger statement.

### D7. First match wins, names are unique

A file belongs to the first group whose patterns match it, as a file is named by its first skip pattern. Names are unique without regard to case, at most 40 characters, and never "Skipped", which the navigator uses itself. A group may hold no patterns, which is how the Settings editor adds one before its first pattern.

### D8. Stepping follows the tree

Previous and Next traverse the ungrouped files first and then each group's, in the order the tree lists them; model order is kept within each part. Stepping in model order would jump between sections on every press.

### D9. Open state

A group is open by default and its closed state is kept per surface by name (`specforge.prFileGroupsClosed`), like the navigator's width. Skipped is closed by default, opens for the current file when that file is skipped, and its toggle lasts for the life of the view: a reader who opens it once on one pull request has not asked for it everywhere.

### D10. Viewed files are not grouped

Moving a row as it is marked would shift the tree under the reader mid-review.

### D11. Groups belong to a repository

What counts as a test or as generated output differs between codebases, so a list belongs to one repository: the one a pull request targets, named `provider/owner/repo` in lower case, as the pull-request reference already folds owner and name. Keying by the registered workspace instead was rejected: a pull request's repository need not be registered, and the join through git remotes would leave such pull requests with no groups. A fork's pull request targets the upstream repository, so it takes the upstream's groups.

The setter takes one repository and its whole list; the empty list removes the repository from the settings, so the file holds no empty entries. The event carries the repository and its list. Settings offers the repositories of the listed pull requests, which is where a repository's name comes from without typing it; a repository with stored groups stays listed whether or not a pull request of it is open.

## Risks

- The foot of a long tree is below the fold; the sections are still one scroll away and the Skipped filter remains.
- A repository can only be given groups while a pull request of it is listed, or by editing the settings file. Its groups, once stored, stay editable.
