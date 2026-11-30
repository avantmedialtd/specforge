## ADDED Requirements

### Requirement: File Tree Sections

While no search query is entered and the filter is All, the Files navigator SHALL list the files of each review file group of the pull request's repository (see `pull-request-viewer`: *Review File Groups*) in a section of their own below the ungrouped files, in the order the reader listed the groups, and the files a skip pattern matches in a last section named "Skipped". A skipped file SHALL be listed under Skipped whatever group matches it. A section with no file SHALL NOT be shown, and when every listed file would fall in one part the tree SHALL show no sections.

Each section's row SHALL show its name and file count, state both in its accessible name, and be a tree item that expands and collapses by the same pointer and keyboard gestures as a directory row. Inside a section the files SHALL keep their directory structure and model order, and no part of the tree SHALL show a directory that holds only another part's files.

A group's section SHALL be open until the reader closes it, and its closed state SHALL be kept for the surface by the group's name. The Skipped section SHALL be closed by default and open while the selected file is skipped, until the reader toggles it; that choice SHALL hold for the life of the view.

While a query or another filter is in effect, the navigator SHALL list every match in one tree with no sections. Missing or stale progress SHALL place no file in a section. Sections SHALL NOT change selection, review progress or file inclusion, and SHALL add no provider read.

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

- **WHEN** a query is entered or a filter other than All is chosen
- **THEN** every matching file is listed in one tree and no section is shown

#### Scenario: Nothing to set apart

- **WHEN** every listed file falls in one part, or review progress is unavailable
- **THEN** the tree lists every file with no section

## MODIFIED Requirements

### Requirement: Bidirectional Unreviewed File Controls

Files SHALL offer visible Previous and Next controls, outside the narrow navigator disclosure, plus the selected file's position. Both directions SHALL traverse matching unreviewed included files in the order the navigator lists them: model order, with the files of each review file group after the ungrouped files, in the groups' order, whenever the navigator shows sections (see *File Tree Sections*). Traversal SHALL wrap once and exclude the current file, viewed files and skipped files. The selected file's position SHALL be its place in that order. Unknown progress or no other eligible target SHALL disable the controls with an accessible explanation. Selection SHALL add no provider read or review write.

#### Scenario: Skipping completed files in either direction
- **WHEN** files in order are unviewed A, viewed B, skipped C and partly viewed D
- **THEN** Next from A selects D and Previous from D selects A
- **AND** Next from D wraps to A and Previous from A wraps to D

#### Scenario: Changed files remain reviewable
- **WHEN** a file's current state is changed since viewed
- **THEN** both directional controls may select it when it matches the active search and filter
- **AND** its previous viewed mark does not exclude its changed patch

#### Scenario: No eligible destination
- **WHEN** progress is unknown or no other matching unreviewed included file exists
- **THEN** both directional controls are disabled and explain why
- **AND** the current file remains shown and direct tree selection still works

#### Scenario: Narrow views retain directional controls
- **WHEN** the navigator is hidden behind its narrow-view disclosure
- **THEN** Previous, Next and the selected file's position remain visible without opening that disclosure
- **AND** the controls retain programmatic names, keyboard focus treatment and coarse-pointer targets

#### Scenario: Grouped files are stepped to last
- **WHEN** unviewed files in model order are A, T in the group "Tests", and B, with sections shown
- **THEN** Next from A selects B, Next from B selects T, and Next from T wraps to A
