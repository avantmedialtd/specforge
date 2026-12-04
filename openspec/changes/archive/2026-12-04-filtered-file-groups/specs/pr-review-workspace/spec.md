## MODIFIED Requirements

### Requirement: Single-File Review Presentation

PR Files SHALL show one selected file at a time in both presentations and hosts. Tree activation SHALL select any file, including viewed or skipped files. Existing loads, folds and editors SHALL survive selection changes. Reopening SHALL restore the saved file, a skipped one included. With no saved file, or one no longer listed, the view SHALL open on the first file that is not skipped, in the order the navigator lists files with no query (see *File Tree Sections*), or on the first file when every file is skipped or review progress is unknown; until the reader selects a file, that opening file SHALL follow review progress as it becomes known and SHALL NOT change with the search text or the filter. Explicit discussion and draft jumps SHALL select and reveal their target without changing filters.

**Marking advances.** When the reader marks the selected file viewed in this view, through its Viewed control, its review-state icon in the tree or the shortcut of *Single-Key Review*, the view SHALL at once select the next unreviewed file, the one the toolbar's Next would select (see *Bidirectional Unreviewed File Controls*). With no such file the selection SHALL stay. A hunk's mark that completes the selected file (see *Completing a file* in the `pull-request-viewer` capability) SHALL move on the same way once the progress read that follows shows the file viewed, provided the file is still the selected one. Unmarking a file, marking a file other than the selected one, a mark arriving from another window or tab, an inclusion or exclusion, and filtering SHALL NOT change selection. Moving on SHALL add no read and no write beyond the mark.

#### Scenario: Selecting another file
- **WHEN** the reviewer selects a file in the tree
- **THEN** only that file's section is visible and exposed to keyboard and assistive-technology navigation
- **AND** the tree marks it current, and selecting the former file restores its retained loads, folds and editor content

#### Scenario: Marking does not advance
- **WHEN** the reviewer unmarks the selected file, marks another file viewed from the tree, or changes a filter that excludes the selected file
- **THEN** the selected file stays selected
- **AND** its out-of-filter context remains identifiable until navigation

#### Scenario: Resuming and jumping
- **WHEN** the reviewer reopens a PR at its saved file or jumps to a thread or draft on a different file
- **THEN** that file alone is shown, with obsolete offsets discarded after a push
- **AND** a missing saved file falls back to the first file that is not skipped, while an unlisted or missing jump retains its existing fallback

#### Scenario: The first file is skipped
- **WHEN** a pull request with no saved file lists a skipped `bun.lock` before an unviewed `src/a.ts`
- **THEN** the view opens on `src/a.ts`
- **AND** a saved place on `bun.lock` opens on `bun.lock` instead

#### Scenario: Marking the selected file moves on
- **WHEN** files in order are unviewed A, viewed B and unviewed C, A is selected, and the reviewer checks A's Viewed control or clicks A's review-state icon in the tree
- **THEN** A is marked viewed and C is selected
- **AND** A keeps its existing completion behavior and its retained loads, folds and editor content

#### Scenario: Nothing left to move to
- **WHEN** the reviewer marks the selected file viewed and no other matching unreviewed included file exists
- **THEN** the file is marked viewed and stays selected

#### Scenario: The last hunk completes the file
- **WHEN** the reviewer marks the last unviewed hunk of the selected file viewed while another unreviewed file remains
- **THEN** once the progress read after the mark shows the file viewed, the next unreviewed file is selected
- **AND** a hunk mark that leaves the file partly viewed changes no selection

### Requirement: File Tree Sections

While no search query is entered, under any filter, the Files navigator SHALL list among the files that match the filter the files of each review file group of the pull request's repository (see `pull-request-viewer`: *Review File Groups*) in a section of their own below the ungrouped files, in the order the reader listed the groups, and the files a skip pattern matches in a last section named "Skipped". A skipped file SHALL be listed under Skipped whatever group matches it. A section with no file SHALL NOT be shown, and when every listed file would fall in one part the tree SHALL show no sections.

Each section's row SHALL show its name and file count, state both in its accessible name, and be a tree item that expands and collapses by the same pointer and keyboard gestures as a directory row. Inside a section the files SHALL keep their directory structure and model order, and no part of the tree SHALL show a directory that holds only another part's files.

A group's section SHALL be open until the reader closes it, and its closed state SHALL be kept for the surface by the group's name. The Skipped section SHALL be closed by default and open while the selected file is skipped, until the reader toggles it; that choice SHALL hold for the life of the view.

While a query is entered, the navigator SHALL list every match in one tree with no sections. Under a search or a filter the tree SHALL list only the files that match: a selected file that does not match SHALL have no row, and SHALL be named by the out-of-filter explanation of *Review-Aware File Navigation* instead. When nothing matches, the tree SHALL list no file. Missing or stale progress SHALL place no file in a section. Sections SHALL NOT change selection, review progress or file inclusion, and SHALL add no provider read.

#### Scenario: Skipped files leave the tree

- **WHEN** a pull request lists reviewable files and files a skip pattern matches, with no query and the All filter
- **THEN** the tree shows the reviewable files, followed by a closed "Skipped" row with the count of skipped files
- **AND** no skipped file's row, and no directory holding only skipped files, appears above it

#### Scenario: A group's files are listed under its name

- **WHEN** the reader has a group "Tests" matching `*.test.ts` and a pull request changes `src/a.ts` and `src/a.test.ts`
- **THEN** the tree lists `src/a.ts`, then an open "Tests" row with a count of one, with `src/a.test.ts` beneath it

#### Scenario: Groups keep the reader's order

- **WHEN** the reader lists "Docs" before "Tests" and a pull request has files of both
- **THEN** the Docs section comes before the Tests section, and Skipped after both

#### Scenario: A skipped file in a group

- **WHEN** a file matches a group's pattern and is skipped
- **THEN** it is listed under Skipped and not under the group

#### Scenario: A closed group stays closed

- **WHEN** the reader closes a group's section and later opens another pull request with a group of that name on the same surface
- **THEN** that group's section is closed there too

#### Scenario: The reader opens the Skipped section

- **WHEN** the reader activates the Skipped row by pointer or keyboard
- **THEN** the skipped files appear beneath it in their directories, and activating one selects it
- **AND** activating the row again closes the section

#### Scenario: The current file is skipped

- **WHEN** the selected file is one a skip pattern matches and the reader has not toggled the section
- **THEN** the Skipped section is open and the file's row is marked current

#### Scenario: Searching or filtering

- **WHEN** a query is entered
- **THEN** every matching file is listed in one tree and no section is shown
- **AND** choosing a filter with no query keeps the sections, each holding its matching files

#### Scenario: Groups under the Unreviewed filter

- **WHEN** the reader has a group "Tests" matching `*.test.ts`, the filter is Unreviewed with no query, and the unreviewed files are `src/a.ts` and `src/a.test.ts`
- **THEN** the tree lists `src/a.ts`, then a "Tests" row with a count of one, with `src/a.test.ts` beneath it
- **AND** no viewed file is listed in either part

#### Scenario: The last match is reviewed

- **WHEN** the filter is Unreviewed and the reader marks the only unreviewed file, the selected one, viewed
- **THEN** the tree lists no file and the navigator says no file matches
- **AND** the file stays selected and shown, named as outside the filter

#### Scenario: Nothing to set apart

- **WHEN** every listed file falls in one part, or review progress is unavailable
- **THEN** the tree lists every file with no section
