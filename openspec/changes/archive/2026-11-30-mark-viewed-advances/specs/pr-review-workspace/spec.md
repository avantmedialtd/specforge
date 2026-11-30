## MODIFIED Requirements

### Requirement: Review-Aware File Navigation

The Files navigator SHALL offer case-insensitive path search intersected with one filter: All, Unreviewed, Changed since review, Has discussion or Skipped. Unreviewed SHALL mean included files not viewed at the current patch; Has discussion SHALL include files with any listed review thread. Existing review progress SHALL determine viewed, changed and skipped states. State markers SHALL use text or accessible labels as well as color.

Search and filters SHALL narrow navigator candidates and preserve folder ancestry, without removing rendered file sections, active editors, drafts or cached loads. A current file that stops matching SHALL remain explicitly identifiable until the reader navigates elsewhere. Progress-dependent filters SHALL be unavailable with an explanation while progress is unknown. Stepping to the next or previous unreviewed file SHALL belong to the Files toolbar alone (see *Bidirectional Unreviewed File Controls*); the navigator SHALL carry no second control for it. Filtered empty results SHALL offer a clear-filter control.

Each PR file entry SHALL occupy one visual line, containing its change-status letter, filename, a compact review-state icon and a discussion-presence icon when threads exist, and, while the pointer or keyboard focus is on the row, its added/removed counts where supplied. Review-state words and discussion counts SHALL NOT occupy additional lines below the file. Counts SHALL remain exact, retain their addition/removal signs and, when shown, remain on the filename's line; a row not under the pointer or focus SHALL give their width to the filename. Unavailable counts SHALL remain absent, not become zero. Long filenames and directory labels SHALL truncate with ellipsis instead of moving metadata onto another line; a long filename SHALL truncate in the middle, keeping its ending and extension visible. File-row height SHALL NOT vary because of filename length, review state or discussion count. When hierarchy depth and inline metadata need more width, horizontal scrolling SHALL be confined to the file tree rather than widening the sidebar or scrolling its controls.

Compact rows SHALL retain the existing text size and SHALL set file and directory names in the interface's typeface, keeping the monospace face for the change-status letter and the counts. The sidebar SHALL open 280px wide until the reader resizes it (see *Resizable File Navigator*). File and directory rows SHALL share one height. Directory rows SHALL be quieter than file rows; the selected file's row SHALL be filled as well as marked at its edge; a viewed file's name SHALL be quieter than an unviewed one's, and the unviewed icon SHALL be fainter and smaller than the icons of the other states, so the states that report something lead. Every visible parent/child nesting level SHALL have a corresponding additional indentation step; visual depth SHALL NOT be capped while semantic levels continue increasing. Logical directory ancestry, semantic levels, compacted directory chains and keyboard parent/child navigation SHALL remain intact. The tree SHALL retain a usable filename reading width and scroll inside its own bounded viewport when needed, leaving search, filter, matching count, the icon key and exceptional notices fixed outside both scroll axes. Keyboard navigation SHALL reveal the focused filename within that viewport. Text scaling and existing coarse-pointer target sizes SHALL remain supported without clipping text or introducing a second metadata line.

Review icons SHALL distinguish unviewed, viewed, partly viewed, changed since review, skipped and unknown states by shape, not color alone. Missing or stale progress and missing per-file progress SHALL use the unknown state, never an inferred unviewed or skipped state. The complete safely displayed path, change status, available added/removed counts, review-state words and exact nonzero discussion count SHALL be available in each file row's tooltip and accessible name. The discussion icon SHALL be decorative: it SHALL NOT duplicate these announcements, add a tab stop or act as a control. The review-state icon of a file whose state is unviewed, viewed, partly viewed or changed since review SHALL be a pointer control: activating it SHALL mark the file viewed, or unmark a viewed file, exactly as that file's Viewed control does, and SHALL NOT select the file (see *Single-File Review Presentation* for when a mark moves the selection on). It SHALL carry an accessible name and tooltip saying which of the two it does and for which file, and SHALL add no tab stop. The icon of a skipped file, and of a file whose progress is unknown, SHALL stay passive. While a file's mark is in flight, its row SHALL show the state the mark asks for, as its Viewed control does. A key naming every review icon and the discussion icon in words SHALL be available from the navigator behind a disclosure, closed by default. Activating a row, by the keyboard or by a pointer anywhere but that control, SHALL retain file navigation behavior and SHALL NOT mark the file viewed or change its inclusion.

The normal controls area SHALL present one compact row holding the search field, then the filter selector and the exact matching-file count. Search and filter controls SHALL retain programmatic labels. Unknown-progress, empty-result and out-of-filter-current-file explanations SHALL remain discoverable. Clear filters SHALL remain available when filtering is active. Exceptional notices and existing target-size requirements SHALL be allowed additional controls-area height rather than hiding information to enforce a fixed total height.

The compact presentation SHALL apply in main and detached PR views, in desktop and browser hosts and inside the existing narrow-view disclosure. It SHALL preserve the *File Navigator* requirement in the `diff-view` capability, including the single roving Tab stop, current-file marker and scroll/activation behavior. Supplying no optional PR navigation metadata SHALL preserve non-PR diff-host presentation and behavior. The presentation SHALL consume existing detail, progress and thread data without adding provider reads, settings or persistence, and with no write but the viewed mark its review-state control stores.

#### Scenario: Marking the current filtered file viewed
- **WHEN** the reader marks the current file viewed under Unreviewed
- **THEN** the mark follows existing completion/folding behavior without removing the file section or losing an editor
- **AND** the next matching unreviewed file is selected, or, when none remains, the file stays selected and identified as outside the filter

#### Scenario: Unknown review progress
- **WHEN** review progress is unavailable
- **THEN** no file is asserted to be unreviewed or skipped based on missing data
- **AND** All, path search and Has discussion remain usable

#### Scenario: No matching remaining file
- **WHEN** search and the selected filter have no unreviewed included candidates
- **THEN** the toolbar's Next unreviewed is disabled with an explanation and the reader can clear filtering

#### Scenario: Long nested filenames remain one row
- **WHEN** a PR file with a long nested path, 1,234 added lines, 5,678 removed lines and three discussion threads appears at the sidebar's opening width
- **THEN** its filename truncates in the middle while its change-status letter, review icon and discussion icon, and under the pointer or focus its exact signed counts, remain on the same line
- **AND** its height matches an otherwise equivalent short-name file row, no second metadata line appears and any necessary horizontal scrolling stays inside the tree while the sidebar and controls retain their width

#### Scenario: Deep folders remain visibly nested
- **WHEN** a tree contains parent/child directories and files nested beyond three levels
- **THEN** every deeper level has a visibly greater indentation rather than aligning with its parent
- **AND** the same full depth remains available through semantic levels and keyboard parent/child navigation

#### Scenario: Scrolling the tree leaves controls fixed
- **WHEN** a deep tree requires horizontal or vertical scrolling
- **THEN** the file rows scroll inside the tree viewport without moving search, filters, matching count or exceptional notices
- **AND** filenames retain a usable reading width, file rows stay single-line and keyboard navigation brings the focused filename into view

#### Scenario: Review states remain visually distinct
- **WHEN** file rows represent unviewed, viewed, partly viewed, changed-since-review, skipped and unknown progress
- **THEN** each state has a distinct icon shape and complete accessible wording without a separate visible text badge
- **AND** stale or missing per-file progress uses the unknown icon, not the unviewed or skipped icon

#### Scenario: Source counts are unavailable
- **WHEN** a file has an unavailable addition or removal count
- **THEN** that unavailable count remains absent while any known count retains its exact signed value
- **AND** the file and its review metadata still occupy one line

#### Scenario: Complete metadata survives truncation
- **WHEN** two files with the same basename in different folders have truncated navigator labels and one has three discussion threads
- **THEN** each row's tooltip and accessible name identify its complete safely displayed path, change status, available counts and review state
- **AND** the file with discussions has a passive discussion icon and an exact three-thread description without an extra row or tab stop

#### Scenario: Compact controls retain their meaning
- **WHEN** the PR file navigator is shown with normal pointer input and no exceptional notices
- **THEN** search, the filter and the exact matching-file count share one controls row
- **AND** search and filter retain programmatic labels and the navigator carries no Next control of its own

#### Scenario: Exceptional notices remain visible
- **WHEN** filtering has no matches, the current file falls outside a filter or progress is unavailable
- **THEN** the relevant explanation and applicable clear-filter action remain readable without being hidden in file icons or truncated into the compact toolbar
- **AND** extra notice height does not cause individual file entries to gain metadata lines

#### Scenario: Keyboard activation does not change review state
- **WHEN** a reviewer enters the tree, moves through folders with arrow keys and activates a file with Enter or Space
- **THEN** the existing roving focus and semantic directory levels are preserved and the file section is revealed
- **AND** review/discussion icons add no focus targets and activation makes no viewed-mark, inclusion or provider-review write

#### Scenario: Compact rows follow responsive presentation
- **WHEN** a main or detached PR view is narrowed until the navigator is available through its disclosure
- **THEN** search, filters and jump controls remain reachable and file entries retain the same one-line metadata layout
- **AND** existing text size, theme legibility, text scaling, coarse-pointer targets and diff-layout fallback remain intact

#### Scenario: Non-PR diff presentation is unchanged
- **WHEN** commit detail renders the shared diff view without optional PR navigation metadata
- **THEN** its existing navigator rows, folder behavior, counts and layout remain unchanged
- **AND** no PR controls, review icons or discussion indicators are introduced

#### Scenario: Marking from the tree
- **WHEN** the reviewer clicks the review-state icon of an unviewed file that is not the file being read
- **THEN** that file is marked viewed and its row shows the viewed icon at once
- **AND** the selected file does not change, and clicking the same icon again unmarks it

#### Scenario: Icons that mark nothing
- **WHEN** a row is for a skipped file, or review progress is unknown
- **THEN** its review-state icon is passive and carries no control
- **AND** clicking it selects the file as the rest of the row does

### Requirement: Single-File Review Presentation

PR Files SHALL show one selected file at a time in both presentations and hosts. Tree activation SHALL select any file, including viewed or skipped files. Existing loads, folds and editors SHALL survive selection changes. Reopening SHALL restore the saved file, falling back to the first listed file if absent. Explicit discussion and draft jumps SHALL select and reveal their target without changing filters.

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
- **AND** a missing saved file falls back to the first file, while an unlisted or missing jump retains its existing fallback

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
