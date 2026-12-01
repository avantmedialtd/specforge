## ADDED Requirements

### Requirement: A Default File Filter

The application SHALL store one **default file filter** in the shared application settings, read alike by the desktop application and the browser skin: All, Unreviewed, Changed since review, Has discussion or Skipped. It SHALL default to All. A stored value the application does not recognise SHALL read as All without disturbing any other setting.

#### Scenario: Nothing changes until a default is chosen

- **WHEN** no default file filter has been stored
- **THEN** every Files navigator starts on All, as before the setting existed

#### Scenario: An unrecognised stored value

- **WHEN** the stored default file filter is a value the application does not recognise
- **THEN** it reads as All and every other setting loads unchanged

### Requirement: Files Start on the Default Filter

Every pull-request Files navigator, in the main view, a pull-request window or a browser tab, SHALL start on the default file filter and follow it, including a change made elsewhere while the view is open, until the reader picks a filter in that view. That pick, including All through Clear filters, SHALL then hold for the view. Opening another pull request SHALL start on the default again. Until the default is read, or if it cannot be read, the navigator SHALL use All.

#### Scenario: A pull request opens on the chosen default

- **WHEN** the reader has chosen Unreviewed as the default file filter and opens a pull request whose review progress is known
- **THEN** the Files navigator's filter shows Unreviewed and lists only its unreviewed included files

#### Scenario: The reader's own pick holds

- **WHEN** the reader picks Has discussion in an open pull request and then changes the default to Skipped in Settings
- **THEN** that pull request keeps Has discussion
- **AND** a pull request opened afterwards starts on Skipped

#### Scenario: An untouched view follows a new default

- **WHEN** a pull request is open with its filter never picked and the reader changes the default from All to Unreviewed in another window
- **THEN** that pull request's Files navigator lists its unreviewed files without the selected file changing

#### Scenario: Clear filters picks All

- **WHEN** the default is Unreviewed and the reader activates Clear filters
- **THEN** the navigator lists every file under All and keeps All for that view

### Requirement: The Default Filter Moves Nothing

A progress-dependent default SHALL follow the rule a reader's own pick follows: the navigator SHALL list as All while review progress is unknown and apply the default once it is known. Applying the default, or a change to it, SHALL NOT change the selected file, the saved place or any review mark, and SHALL NOT read from a provider. Neither the search text nor a view's pick SHALL be persisted.

#### Scenario: Unknown progress falls back

- **WHEN** the default is Changed since review and the pull request's review progress is unavailable
- **THEN** the navigator lists as All with the progress-dependent filters unavailable
- **AND** it lists the files changed since review once progress is known, unless the reader picked a filter meanwhile

#### Scenario: The selected file stays

- **WHEN** a pull request opens on the Unreviewed default with its saved place on a viewed file
- **THEN** that viewed file stays selected and is identified as outside the filter
- **AND** no review mark is written

## MODIFIED Requirements

### Requirement: Review-Aware File Navigation

The Files navigator SHALL offer case-insensitive path search intersected with one filter: All, Unreviewed, Changed since review, Has discussion or Skipped. The filter SHALL start on the stored default (see *A Default File Filter*). Unreviewed SHALL mean included files not viewed at the current patch; Has discussion SHALL include files with any listed review thread. Existing review progress SHALL determine viewed, changed and skipped states. State markers SHALL use text or accessible labels as well as color.

Search and filters SHALL narrow navigator candidates and preserve folder ancestry, without removing rendered file sections, active editors, drafts or cached loads. A current file that stops matching SHALL remain explicitly identifiable until the reader navigates elsewhere. Progress-dependent filters SHALL be unavailable with an explanation while progress is unknown. Stepping to the next or previous unreviewed file SHALL belong to the Files toolbar alone (see *Bidirectional Unreviewed File Controls*); the navigator SHALL carry no second control for it. Filtered empty results SHALL offer a clear-filter control.

Each PR file entry SHALL occupy one visual line, containing its change-status letter, filename, a compact review-state icon and a discussion-presence icon when threads exist, and, while the pointer or keyboard focus is on the row, its added/removed counts where supplied. Review-state words and discussion counts SHALL NOT occupy additional lines below the file. Counts SHALL remain exact, retain their addition/removal signs and, when shown, remain on the filename's line; a row not under the pointer or focus SHALL give their width to the filename. Unavailable counts SHALL remain absent, not become zero. Long filenames and directory labels SHALL truncate with ellipsis instead of moving metadata onto another line; a long filename SHALL truncate in the middle, keeping its ending and extension visible. File-row height SHALL NOT vary because of filename length, review state or discussion count. When hierarchy depth and inline metadata need more width, horizontal scrolling SHALL be confined to the file tree rather than widening the sidebar or scrolling its controls.

Compact rows SHALL retain the existing text size and SHALL set file and directory names in the interface's typeface, keeping the monospace face for the change-status letter and the counts. The sidebar SHALL open 280px wide until the reader resizes it (see *Resizable File Navigator*). File and directory rows SHALL share one height. Directory rows SHALL be quieter than file rows; the selected file's row SHALL be filled as well as marked at its edge; a viewed file's name SHALL be quieter than an unviewed one's, and the unviewed icon SHALL be fainter and smaller than the icons of the other states, so the states that report something lead. Every visible parent/child nesting level SHALL have a corresponding additional indentation step; visual depth SHALL NOT be capped while semantic levels continue increasing. Logical directory ancestry, semantic levels, compacted directory chains and keyboard parent/child navigation SHALL remain intact. The tree SHALL retain a usable filename reading width and scroll inside its own bounded viewport when needed, leaving search, filter, matching count, the icon key and exceptional notices fixed outside both scroll axes. Keyboard navigation SHALL reveal the focused filename within that viewport. Text scaling and existing coarse-pointer target sizes SHALL remain supported without clipping text or introducing a second metadata line.

Review icons SHALL distinguish unviewed, viewed, partly viewed, changed since review, skipped and unknown states by shape, not color alone. Missing or stale progress and missing per-file progress SHALL use the unknown state, never an inferred unviewed or skipped state. The complete safely displayed path, change status, available added/removed counts, review-state words and exact nonzero discussion count SHALL be available in each file row's tooltip and accessible name. The discussion icon SHALL be decorative: it SHALL NOT duplicate these announcements, add a tab stop or act as a control. The review-state icon of a file whose state is unviewed, viewed, partly viewed or changed since review SHALL be a pointer control: activating it SHALL mark the file viewed, or unmark a viewed file, exactly as that file's Viewed control does, and SHALL NOT select the file (see *Single-File Review Presentation* for when a mark moves the selection on). It SHALL carry an accessible name and tooltip saying which of the two it does and for which file, and SHALL add no tab stop. The icon of a skipped file, and of a file whose progress is unknown, SHALL stay passive. While a file's mark is in flight, its row SHALL show the state the mark asks for, as its Viewed control does. A key naming every review icon and the discussion icon in words SHALL be available from the navigator behind a disclosure, closed by default. Activating a row, by the keyboard or by a pointer anywhere but that control, SHALL retain file navigation behavior and SHALL NOT mark the file viewed or change its inclusion.

The normal controls area SHALL present one compact row holding the search field, then the filter selector and the exact matching-file count. Search and filter controls SHALL retain programmatic labels. Unknown-progress, empty-result and out-of-filter-current-file explanations SHALL remain discoverable. Clear filters SHALL remain available when filtering is active. Exceptional notices and existing target-size requirements SHALL be allowed additional controls-area height rather than hiding information to enforce a fixed total height.

The compact presentation SHALL apply in main and detached PR views, in desktop and browser hosts and inside the existing narrow-view disclosure. It SHALL preserve the *File Navigator* requirement in the `diff-view` capability, including the single roving Tab stop, current-file marker and scroll/activation behavior. Supplying no optional PR navigation metadata SHALL preserve non-PR diff-host presentation and behavior. The presentation SHALL consume existing detail, progress and thread data without adding provider reads, settings or persistence beyond the default filter (see *A Default File Filter*), and with no write but the viewed mark its review-state control stores.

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
