## MODIFIED Requirements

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
