## ADDED Requirements

### Requirement: Pinned Tab Bar

Scrolling a pull request SHALL keep only the tab bar pinned at the top of the pane: the title row, the description row and the status strip SHALL scroll away with the page and return when it is scrolled back to its top. The header's height SHALL NOT change as it pins, so pinning SHALL never move the content being read. While pinned, the bar SHALL show the pull request's number and title at its trailing edge, truncated to one line and hidden from assistive technology, which already has the heading; the tabs SHALL NOT move when it appears. Sticky file headings, the pinned navigator, section jumps and resumption SHALL measure from the pinned bar, and on macOS the bar SHALL keep the titlebar clearance with nothing showing through above it.

#### Scenario: Reading a long diff
- **WHEN** the reviewer scrolls down in Files
- **THEN** the title, description and status rows scroll away and the tab bar stays at the top with the number and title at its trailing edge
- **AND** the file heading pins directly below the bar, and no content jumps as the bar pins

#### Scenario: Returning to the top
- **WHEN** the reviewer scrolls back to the top of the page
- **THEN** the full header is shown again and the bar's title is hidden

### Requirement: Single-Key Review

While Files is shown, `j` and `k` SHALL step to the next and previous unreviewed file exactly as the toolbar's Next and Previous do; `v` SHALL mark the selected file viewed and then select the next unreviewed file when there is one, or unmark a viewed file and stay; and `n` SHALL go to the next unresolved thread. The shortcuts SHALL apply only without modifier keys, never while the reader types in a field or a dialog is open, and only for a key pressed within the pull-request view or with nothing focused. With review progress unknown, `v` SHALL do nothing. The toolbar controls and the Viewed control SHALL name their keys in their tooltips. The shortcuts SHALL add no provider read and no write beyond the mark `v` makes.

#### Scenario: Marking and moving on
- **WHEN** the reviewer presses `v` on an unreviewed file while another unreviewed file remains
- **THEN** the file is marked viewed and the next unreviewed file is selected
- **AND** pressing `v` on a viewed file unmarks it and leaves it selected

#### Scenario: Typing is never a shortcut
- **WHEN** the reviewer types `j` in the file search or a comment editor, or holds a modifier
- **THEN** the selection does not change and no file is marked

### Requirement: Resizable File Navigator

Where the navigator sits beside the diff, a handle between them SHALL resize it by dragging, by the arrow keys, Home and End while focused, and SHALL return it to its initial width on a double click. The width SHALL stay within fixed bounds, SHALL be remembered per surface as view state and never as a setting, and SHALL feed the same measurement that decides whether side by side has room. The handle SHALL be a focusable separator with an accessible name and value, and SHALL be absent where the navigator is a disclosure above the diff.

#### Scenario: Widening the tree
- **WHEN** the reviewer drags the handle to the right
- **THEN** the navigator widens up to its bound, filenames show more of themselves and the diff takes the remaining width
- **AND** the next diff this surface opens uses the same width

### Requirement: Compact Header Controls

Refresh and the provider's page SHALL be icon controls that keep their accessible names and tooltips, "Refresh" (or "Refreshing…" while a read is in flight) and "Open on GitHub" or "Open on BitBucket", and stay visible at rest. The head and base branches SHALL be one chip reading head, then base; activating it by pointer or keyboard SHALL copy the head branch's name and confirm the copy visibly and to assistive technology. The linked change or worktree SHALL be a chip of the same shape. Branch names SHALL keep their hidden-character escapes.

#### Scenario: Copying the branch to check out
- **WHEN** the reviewer activates the branch chip
- **THEN** the head branch's name is on the clipboard and the chip confirms the copy

## MODIFIED Requirements

### Requirement: PR Working Views and Resumption

The PR workspace SHALL provide exactly two tabs, Overview and Files, in both main and detached presentations; there SHALL be no separate Discussion tab. Overview SHALL contain, in this order, description, reviews, checks, general conversation and the thread index; Files SHALL contain the shared diff. Files SHALL show the total changed-file count including explicitly unlisted files. The Overview tab SHALL carry no count. Within Overview, the conversation heading SHALL show the number of general conversation entries and the thread-index heading SHALL show the number of thread roots, not replies, with the unresolved count labelled separately; a zero count SHALL be omitted rather than shown.

Beside its total count, the Files tab SHALL show local viewed-file progress as the viewed and eligible counts in figures, as in "4/7", replaced by the Tasks tab's completion mark once the review is complete. Its denominator SHALL exclude skipped files. The accessible tab name and tooltip SHALL give exact viewed/eligible counts, skipped and changed-since-viewed counts when present, and explicitly unlisted files. Unavailable progress, progress for different commits or a different listed-file count, an empty review and an all-skipped review SHALL NOT show the figures or a completion mark. A completion mark SHALL require at least one eligible file, every eligible file viewed and no explicitly unlisted files. This presentation SHALL consume the existing progress read and add no requests.

First visit SHALL open Overview. Tab choice SHALL persist per canonical PR identity and viewer surface in a bounded record of 50 recent PRs, with memory fallback if storage is unavailable. A record saved while Discussion was a tab of its own SHALL reopen at Overview and SHALL keep its saved file location. Switching tabs SHALL preserve mounted diff loading, folding, editor and per-tab reading state. Reopening SHALL restore the selected tab and file location when available, falling back to the file header or Files start when the saved anchor cannot be used. Changed head/base commits SHALL invalidate saved line-level positions. Tabs SHALL NOT create application history entries or additional provider reads. Explicit jumps SHALL override tab resumption. Window-local tab/filter/scroll changes SHALL NOT move another window.

Reviews SHALL show the review-count summary and, beneath it, each person who submitted a review with where they stand: their latest approval, request for changes or dismissal, else that they commented. The pull request's author and deleted accounts SHALL name no reviewer, and reviewers who have submitted nothing SHALL appear in the summary's pending count alone. The list SHALL derive from the displayed detail's conversation and add no provider read.

On a pane at least 1080 pixels wide, Overview SHALL place reviews and checks in a side column beside the description, conversation and thread index, pinned below the tab bar while the main column scrolls and scrolling within itself when taller than the pane. Below that width the sections SHALL keep their one-column order. The threshold SHALL follow the pane's width, never the window's, and the reading and focus order SHALL be the one-column order at every width.

#### Scenario: Returning to files within a review
- **WHEN** a reviewer switches from a loaded, folded Files view to Overview and back
- **THEN** loaded diffs, folds, draft content and reading position are retained
- **AND** hidden panels offer no focusable or accessibility-visible controls

#### Scenario: Reopening after a push
- **WHEN** a PR is reopened in its remembered Files view with different commits
- **THEN** the saved file is restored if still present, without restoring an obsolete line position
- **AND** a removed file falls back to the start of Files

#### Scenario: Storage is unavailable
- **WHEN** presentation-state storage cannot be read or written
- **THEN** navigation still works with memory-local state and no provider request is added

#### Scenario: Files tab shows review progress
- **WHEN** a PR has ten listed files, three skipped files and four viewed files
- **THEN** Files retains its total count of ten and shows "4/7"
- **AND** the tab's accessible name and tooltip state the exact counts, without counting skipped files as viewed

#### Scenario: Files tab completion stays honest
- **WHEN** every eligible file is viewed and no file is explicitly unlisted
- **THEN** the Files tab replaces its figures with the existing completion mark
- **AND** unavailable or stale progress, no eligible files, or explicitly unlisted files never produce that completion mark

#### Scenario: Conversation and threads are read in Overview
- **WHEN** a PR with a description, two general comments and three review threads, one unresolved, opens for the first time
- **THEN** the tab strip offers only Overview and Files
- **AND** Overview shows the description, reviews and checks followed by a conversation headed with the count two and a thread index headed with the count three and "1 unresolved"

#### Scenario: A remembered Discussion tab
- **WHEN** a PR whose saved tab choice is the former Discussion tab is reopened
- **THEN** it opens at Overview
- **AND** its saved file location is still restored when Files is next shown

#### Scenario: Reviewers stand at their latest decision
- **WHEN** a reviewer requested changes and later approved, and another only commented
- **THEN** Reviews lists the first as approved and the second as commented, under the count summary
- **AND** the pull request's author is not listed for a review of their own

#### Scenario: A wide pane shows reviews and checks beside the description
- **WHEN** Overview is shown in a pane 1080 pixels wide or wider
- **THEN** reviews and checks sit in a side column that stays in view while the description and conversation scroll
- **AND** narrowing the pane below that width returns them to the single column between the description and the conversation

### Requirement: Review-Aware File Navigation

The Files navigator SHALL offer case-insensitive path search intersected with one filter: All, Unreviewed, Changed since review, Has discussion or Skipped. Unreviewed SHALL mean included files not viewed at the current patch; Has discussion SHALL include files with any listed review thread. Existing review progress SHALL determine viewed, changed and skipped states. State markers SHALL use text or accessible labels as well as color.

Search and filters SHALL narrow navigator candidates and preserve folder ancestry, without removing rendered file sections, active editors, drafts or cached loads. A current file that stops matching SHALL remain explicitly identifiable until the reader navigates elsewhere. Progress-dependent filters SHALL be unavailable with an explanation while progress is unknown. Stepping to the next or previous unreviewed file SHALL belong to the Files toolbar alone (see *Bidirectional Unreviewed File Controls*); the navigator SHALL carry no second control for it. Filtered empty results SHALL offer a clear-filter control.

Each PR file entry SHALL occupy one visual line, containing its change-status letter, filename, a compact review-state icon and a discussion-presence icon when threads exist, and, while the pointer or keyboard focus is on the row, its added/removed counts where supplied. Review-state words and discussion counts SHALL NOT occupy additional lines below the file. Counts SHALL remain exact, retain their addition/removal signs and, when shown, remain on the filename's line; a row not under the pointer or focus SHALL give their width to the filename. Unavailable counts SHALL remain absent, not become zero. Long filenames and directory labels SHALL truncate with ellipsis instead of moving metadata onto another line; a long filename SHALL truncate in the middle, keeping its ending and extension visible. File-row height SHALL NOT vary because of filename length, review state or discussion count. When hierarchy depth and inline metadata need more width, horizontal scrolling SHALL be confined to the file tree rather than widening the sidebar or scrolling its controls.

Compact rows SHALL retain the existing text size, and the sidebar SHALL open at its existing width until the reader resizes it (see *Resizable File Navigator*). Every visible parent/child nesting level SHALL have a corresponding additional indentation step; visual depth SHALL NOT be capped while semantic levels continue increasing. Logical directory ancestry, semantic levels, compacted directory chains and keyboard parent/child navigation SHALL remain intact. The tree SHALL retain a usable filename reading width and scroll inside its own bounded viewport when needed, leaving search, filter, matching count, the icon key and exceptional notices fixed outside both scroll axes. Keyboard navigation SHALL reveal the focused filename within that viewport. Text scaling and existing coarse-pointer target sizes SHALL remain supported without clipping text or introducing a second metadata line.

Review icons SHALL distinguish unviewed, viewed, partly viewed, changed since review, skipped and unknown states by shape, not color alone. Missing or stale progress and missing per-file progress SHALL use the unknown state, never an inferred unviewed or skipped state. The complete safely displayed path, change status, available added/removed counts, review-state words and exact nonzero discussion count SHALL be available in each file row's tooltip and accessible name. Decorative icons SHALL NOT duplicate these announcements, add tab stops or act as review controls. A key naming every review icon and the discussion icon in words SHALL be available from the navigator behind a disclosure, closed by default. Activating a row or one of its icons SHALL retain file navigation behavior and SHALL NOT mark the file viewed or change its inclusion.

The normal controls area SHALL present a search field followed by one compact toolbar row containing the filter selector and exact matching-file count. Search and filter controls SHALL retain programmatic labels. Unknown-progress, empty-result and out-of-filter-current-file explanations SHALL remain discoverable. Clear filters SHALL remain available when filtering is active. Exceptional notices and existing target-size requirements SHALL be allowed additional controls-area height rather than hiding information to enforce a fixed total height.

The compact presentation SHALL apply in main and detached PR views, in desktop and browser hosts and inside the existing narrow-view disclosure. It SHALL preserve the *File Navigator* requirement in the `diff-view` capability, including the single roving Tab stop, current-file marker and scroll/activation behavior. Supplying no optional PR navigation metadata SHALL preserve non-PR diff-host presentation and behavior. The presentation SHALL consume existing detail, progress and thread data without adding provider reads, review writes, settings or persistence.

#### Scenario: Marking the current filtered file viewed
- **WHEN** the reader marks the current file viewed under Unreviewed
- **THEN** the mark follows existing completion/folding behavior without removing the file section or losing an editor
- **AND** the current-file context remains identifiable and the toolbar's Next unreviewed targets another eligible file

#### Scenario: Unknown review progress
- **WHEN** review progress is unavailable
- **THEN** no file is asserted to be unreviewed or skipped based on missing data
- **AND** All, path search and Has discussion remain usable

#### Scenario: No matching remaining file
- **WHEN** search and the selected filter have no unreviewed included candidates
- **THEN** the toolbar's Next unreviewed is disabled with an explanation and the reader can clear filtering

#### Scenario: Long nested filenames remain one row
- **WHEN** a PR file with a long nested path, 1,234 added lines, 5,678 removed lines and three discussion threads appears at the existing sidebar width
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
- **THEN** search occupies one controls row and the filter and exact matching-file count share the next row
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

### Requirement: Single-File Review Presentation

PR Files SHALL show one selected file at a time in both presentations and hosts. Tree activation SHALL select any file, including viewed or skipped files. Marking through a file's Viewed control, or filtering, SHALL NOT change selection; the mark-and-advance shortcut of *Single-Key Review* is the one mark that moves on. Existing loads, folds and editors SHALL survive selection changes. Reopening SHALL restore the saved file, falling back to the first listed file if absent. Explicit discussion and draft jumps SHALL select and reveal their target without changing filters.

#### Scenario: Selecting another file
- **WHEN** the reviewer selects a file in the tree
- **THEN** only that file's section is visible and exposed to keyboard and assistive-technology navigation
- **AND** the tree marks it current, and selecting the former file restores its retained loads, folds and editor content

#### Scenario: Marking does not advance
- **WHEN** the reviewer marks the selected file viewed with its Viewed control or changes a filter that excludes it
- **THEN** that file stays selected with its existing completion behavior
- **AND** its out-of-filter context remains identifiable until navigation

#### Scenario: Resuming and jumping
- **WHEN** the reviewer reopens a PR at its saved file or jumps to a thread or draft on a different file
- **THEN** that file alone is shown, with obsolete offsets discarded after a push
- **AND** a missing saved file falls back to the first file, while an unlisted or missing jump retains its existing fallback

### Requirement: Discussion Index and Contextual Jumps

Overview SHALL preserve general conversation submission order and provide, below the conversation, a separate thread index filtered by All, Unresolved or Outdated. Each entry SHALL identify path, available location, author, excerpt, reply count and resolved/outdated state. Minimized and deleted comment content SHALL retain existing hiding/deletion behavior in excerpts. Thread filtering SHALL NOT filter general conversation.

Thread jumps SHALL switch to Files and reveal the existing side-qualified anchor, expanding the necessary file/hunk. Outdated, ranged or unavailable line locations SHALL use the existing file preamble; unlisted paths SHALL use the unlisted-thread section. Jumps SHALL reveal out-of-filter targets without changing filter settings. If a refresh removes the target, the UI SHALL explain its absence and reveal the thread index in Overview. Next unresolved SHALL follow file order then unlisted-thread order and wrap once. Its control SHALL sit at the trailing edge of the Files toolbar and SHALL be offered only while at least one thread is unresolved.

#### Scenario: Jump to a folded thread
- **WHEN** an unresolved thread belongs to a folded file/hunk outside the current navigator filter
- **THEN** its jump reveals the thread in Files with the needed folds opened
- **AND** navigator filter settings remain unchanged

#### Scenario: Outdated or unlisted location
- **WHEN** the selected thread has an outdated line or an unlisted path
- **THEN** navigation reveals its preamble or unlisted-thread presentation rather than a guessed line

#### Scenario: Minimized content in the index
- **WHEN** a thread's initial comment is minimized by the provider
- **THEN** its index entry retains the minimized reason without exposing the hidden body as an excerpt

### Requirement: Accessible and Responsive Review Workspace

Tabs SHALL expose selected state, associated panels and conventional keyboard navigation. Hidden panels SHALL be excluded from keyboard and assistive-technology navigation. The review sheet SHALL have an accessible name, contain focus while open, support Escape dismissal and restore focus to its invoking control or the explicit navigation destination.

At narrow widths the navigator SHALL remain reachable through a disclosure containing search, filters and jump controls. All essential controls SHALL be reachable without hover, preserve existing coarse-pointer targets and macOS titlebar clearance, and keep sticky file headings below the pinned part of the workspace header (see *Pinned Tab Bar*). Non-PR diff hosts SHALL retain their existing behavior when optional PR navigation metadata is absent.

#### Scenario: Keyboard-only review
- **WHEN** a reviewer changes tabs and opens then dismisses Finish review using the keyboard
- **THEN** selection and focus are announced correctly, hidden panels are skipped, and dismissal restores focus

#### Scenario: Narrow detached view
- **WHEN** a detached PR window is too narrow for the file navigator beside the diff
- **THEN** file search, filters and navigation remain available through the disclosure
- **AND** the diff retains its existing responsive layout fallback
