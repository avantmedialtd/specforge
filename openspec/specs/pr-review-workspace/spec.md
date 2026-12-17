# pr-review-workspace Specification

## Purpose

Defines the pull-request review workspace across main and detached presentations: resumable working views and Files-tab progress, review-aware file navigation, a native finish-review sheet, actionable status and discussion jumps, and accessible responsive controls without additional provider reads.

## Requirements

### Requirement: PR Working Views and Resumption

The PR workspace SHALL provide three tabs in order: Overview, Discussion and Files, in both main and detached presentations, and, between Overview and Discussion, a Change tab whenever the pull request touches an OpenSpec change (see *The Change Tab*). A saved Change tab for a pull request that no longer touches a change SHALL reopen at Overview. Overview SHALL contain the description, reviews and checks, with no discussion link or count in its panel. Discussion SHALL contain general conversation followed by the review thread index. Files SHALL retain the shared diff with inline review threads. The Discussion tab SHALL show the number of unresolved review threads, counting each thread once regardless of replies or active filters. General comments and resolved threads SHALL contribute nothing. Its accessible name SHALL identify a positive count as unresolved threads; at zero the tab SHALL read only “Discussion”. While it shows no progress figures, Files SHALL show the total changed-file count including explicitly unlisted files. The Overview tab SHALL carry no count. Within Discussion, the conversation heading SHALL show the number of general conversation entries and the thread-index heading SHALL show the number of thread roots, not replies, with the unresolved count labelled separately; a zero count SHALL be omitted rather than shown.

In place of its total count, the Files tab SHALL show local viewed-file progress as the viewed and eligible counts in figures, as in "4/7", replaced by the Tasks tab's completion mark once the review is complete. Its denominator SHALL exclude skipped files. Every count of files to view in the workspace (the tab's figures, the header's progress, the Files toolbar's count of files left and the Finish review sheet's progress) SHALL use that one denominator, the listed files not skipped, and SHALL call a file in it viewed, never reviewed:

$$\text{to view} = \text{listed} - \text{skipped}, \qquad \text{left} = \text{to view} - \text{viewed}$$ The accessible tab name and tooltip SHALL give exact viewed/eligible counts, skipped and changed-since-viewed counts when present, and explicitly unlisted files. Unavailable progress, progress for different commits or a different listed-file count, an empty review and an all-skipped review SHALL NOT show the figures or a completion mark. A completion mark SHALL require at least one eligible file, every eligible file viewed and no explicitly unlisted files. This presentation SHALL consume the existing progress read and add no requests.

First visit SHALL open Overview. Tab choice SHALL persist per canonical PR identity and viewer surface in a bounded record of 50 recent PRs, with memory fallback if storage is unavailable. A record saved while Discussion was a tab of its own SHALL reopen at Discussion and SHALL keep its saved file location. Switching tabs SHALL preserve mounted diff loading, folding, editor and per-tab reading state. Reopening SHALL restore the selected tab and file location when available, falling back to the file header or Files start when the saved anchor cannot be used. Changed head/base commits SHALL invalidate saved line-level positions. Tabs SHALL NOT create application history entries or additional provider reads. Explicit jumps SHALL override tab resumption. Window-local tab/filter/scroll changes SHALL NOT move another window.

Reviews SHALL show the review-count summary and, beneath it, each person who submitted a review with where they stand: their latest approval, request for changes or dismissal, else that they commented; then, by name, the reviewers still awaited. The pull request's author and deleted accounts SHALL name no reviewer. The list SHALL derive from the displayed detail (see the *Pull-Request State and Reviewers* requirement in the `pull-request-viewer` capability) and add no provider request.

On a pane at least 1080 pixels wide, Overview SHALL place reviews and checks in a side column beside the description, pinned below the tab bar while the main column scrolls and scrolling within itself when taller than the pane. Below that width the sections SHALL keep their one-column order. The threshold SHALL follow the pane's width, never the window's, and the reading and focus order SHALL be the one-column order at every width.

#### Scenario: Returning to files within a review
- **WHEN** a reviewer switches from a loaded, folded Files view through Discussion and Overview and back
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
- **THEN** Files shows "4/7" in place of its total count of ten
- **AND** the tab's accessible name and tooltip state the exact counts, without counting skipped files as viewed

#### Scenario: Files tab completion stays honest
- **WHEN** every eligible file is viewed and no file is explicitly unlisted
- **THEN** the Files tab replaces its figures with the existing completion mark
- **AND** unavailable or stale progress, no eligible files, or explicitly unlisted files never produce that completion mark

#### Scenario: Conversation and threads are read in Overview
- **WHEN** the reader opens Overview looking for PR comments
- **THEN** the panel shows neither the conversation nor the thread index, discussion link or count; the Discussion tab is available in the tab strip

#### Scenario: Conversation and threads are read in Discussion
- **WHEN** a PR with a description, two general comments and three review threads, one unresolved, opens for the first time
- **THEN** Overview opens and the tab strip reads Overview, Discussion (1), Files with its file counts
- **AND** opening Discussion shows a conversation headed with the count two and a thread index headed with the count three and "1 unresolved"

#### Scenario: Resolving the last thread clears the badge
- **WHEN** the displayed detail changes from one unresolved thread with two replies to none, while general comments remain
- **THEN** the Discussion badge disappears and the accessible tab name is “Discussion”
- **AND** the conversation and resolved thread remain available in Discussion

#### Scenario: A remembered Discussion tab
- **WHEN** a PR whose saved tab choice is the former Discussion tab is reopened
- **THEN** it opens at Discussion
- **AND** its saved file location is still restored when Files is next shown

#### Scenario: Reviewers stand at their latest decision
- **WHEN** a reviewer requested changes and later approved, and another only commented
- **THEN** Reviews lists the first as approved and the second as commented, under the count summary
- **AND** the pull request's author is not listed for a review of their own

#### Scenario: A wide pane shows reviews and checks beside the description
- **WHEN** Overview is shown in a pane 1080 pixels wide or wider
- **THEN** reviews and checks sit in a side column that stays in view while the description scrolls
- **AND** narrowing the pane below that width returns them to the single column after the description

#### Scenario: Awaited reviewers are named beneath
- **WHEN** a review is requested from two people and one of them has approved since
- **THEN** Reviews lists the approver as approved
- **AND** names the other as awaited

#### Scenario: Every count agrees
- **WHEN** a PR lists seven files, two of them skipped and one viewed, and 37 more files are not listed
- **THEN** the Files tab shows "1/5", the header "1 of 5 files viewed · 2 skipped", the toolbar "4 left" and the Finish review sheet "1 of 5 files viewed · 4 left · 2 skipped"
- **AND** the tab's accessible name and tooltip still give the total of 44 changed files and the 37 not listed

#### Scenario: Unknown progress shows the total
- **WHEN** review progress is unavailable for a PR with 44 changed files
- **THEN** the Files tab shows 44 and no figures, and the toolbar shows no count of files left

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

### Requirement: Persistent Finish-Review Sheet

PR presentations, native and in the browser skin, SHALL expose a Finish review control while reading any working view, labelled with the pending draft-item count. It SHALL sit at the trailing edge of the tab bar, which pins (see *Pinned Tab Bar*), so it stays in reach at any scroll depth, and nowhere else in the header. It SHALL open a sheet with pending comments/replies, local progress worded as "1 of 5 files viewed · 4 left · 2 skipped" (see *PR Working Views and Resumption*), summary, explicit decision, existing action status and Submit. Loading or unavailable action state SHALL remain inspectable through the sheet. The browser SHALL render the control and the sheet and SHALL read draft/action state through the web transport's review-action commands. Where its server refuses those commands, the sheet SHALL say that the review state could not be read, with the server's reason, and SHALL offer no draft control.

The sheet SHALL share the existing draft editor with inline controls. Opening or closing SHALL NOT create, discard or submit a draft; closing SHALL invoke the existing save path, retain unsaved editor state and leave save failures discoverable from the persistent control. Draft-item navigation SHALL reveal the corresponding Files anchor; unplaced items SHALL lead to existing placement controls without inventing a location. Remaining files SHALL be informational and SHALL NOT add a submission eligibility restriction. Submission SHALL retain the *A Submission Freezes One Exact Draft Revision* requirement in the `pull-request-actions` capability. In the browser skin the sheet SHALL show that requirement's confirmation in place of Submit, as an alert-dialog region holding the confirmation's text, a Submit review action and a Cancel action, with focus placed on Cancel and the draft form locked until the reviewer answers. The byte limit SHALL remain enforced, with its indicator shown at 90% of the limit or on validation failure.

#### Scenario: Finishing from a deep diff
- **WHEN** a native reviewer opens Finish review while reading a diff far below its beginning
- **THEN** the sheet shows the same draft as inline editors without requiring a scroll to Overview
- **AND** submitting freezes and submits that draft's stored revision without a further prompt

#### Scenario: Closing while a save fails
- **WHEN** the sheet is dismissed and saving the edited summary fails
- **THEN** the unsaved editor content survives reopening and the failure remains discoverable outside the closed sheet

#### Scenario: An unplaced draft item
- **WHEN** the reviewer activates an unplaced draft item in the sheet
- **THEN** the sheet closes and Files reveals its existing placement controls
- **AND** no line is automatically assigned

#### Scenario: Browser presentation
- **WHEN** the PR is opened in the browser skin
- **THEN** the working views are available with the Finish review control and its sheet, showing the draft the desktop app shows
- **AND** Submit asks for confirmation in the sheet, with focus on Cancel, before anything is posted

#### Scenario: A server that refuses review actions
- **WHEN** the PR is opened in the browser skin of a server bound to a non-loopback address
- **THEN** the sheet says the review state could not be read, with the server's reason, and offers no draft control
- **AND** the working views remain readable

#### Scenario: Finish review stays in reach
- **WHEN** the reviewer has scrolled a long diff until only the tab bar is pinned
- **THEN** Finish review, with its pending count, is visible at the bar's trailing edge

### Requirement: Actionable PR Status

The detail header SHALL show readable review and check summaries with explicit unknown states and no inferred merge-readiness claim. Loaded check counts SHALL derive from the displayed detail and identify their last-read nature by how long ago that detail was read ("read just now" under a minute, then "read 4 min ago", "read 3 h ago", "read 2 d ago"), kept current at least once a minute while shown, with the exact read time in the tooltip; before detail loads, row signals SHALL remain the fallback. Clicking checks SHALL reveal Overview checks; clicking reviews SHALL reveal the Overview review-count summary. The Discussion tab SHALL carry the unresolved count instead of a duplicate header link.

Checks SHALL retain all states and safe provider links, order failure and pending groups before other non-passing states and passing checks, preserve original order within groups, and collapse the passing group by default. Existing stale/deferred notices SHALL remain visible independently of the selected tab.

#### Scenario: Inspecting a failed check
- **WHEN** the reviewer activates the failing-check summary from Files
- **THEN** Overview opens at checks with failed checks visible and passing checks collapsed
- **AND** each safe Details link retains the existing provider-link behavior

#### Scenario: Unknown review counts
- **WHEN** the provider row has no review summary
- **THEN** the header and Overview state that review status is unknown rather than showing zero approvals

#### Scenario: The status says how old it is
- **WHEN** the view shows a detail read four minutes ago
- **THEN** the checks status reads "read 4 min ago", and its tooltip gives the exact time
- **AND** a minute later it reads "read 5 min ago" without a new read

### Requirement: Discussion Index and Contextual Jumps

Discussion SHALL show general conversation newest submission first and provide, below the conversation, a separate thread index filtered by All, Unresolved or Outdated. Under each filter, threads SHALL be ordered by the time of their latest posted comment, including replies, newest first. Each entry SHALL identify path, available location, reply count and resolved/outdated state, and SHALL show the thread's whole conversation (see *The Thread Index Shows Whole Conversations*). Thread filtering SHALL NOT filter general conversation.

Thread jumps SHALL switch to Files and reveal the existing side-qualified anchor, expanding the necessary file/hunk. Outdated or unavailable line locations, and ranges whose last line is not rendered, SHALL use the existing file preamble, and a current range SHALL reveal its last line; unlisted paths SHALL use the unlisted-thread section. Jumps SHALL reveal out-of-filter targets without changing filter settings. If a refresh removes the target, the UI SHALL explain its absence and reveal the thread index in Discussion. Next unresolved SHALL follow file order then unlisted-thread order and wrap once. Its control SHALL sit at the trailing edge of the Files toolbar and SHALL be offered only while at least one thread is unresolved.

#### Scenario: A reply brings an older thread to the top
- **WHEN** two unresolved threads start at 10:00 and 10:05 and the first gets a reply at 10:10
- **THEN** both All and Unresolved show the 10:00 thread first, with its root followed by the 10:10 reply

#### Scenario: Jump to a folded thread
- **WHEN** an unresolved thread belongs to a folded file/hunk outside the current navigator filter
- **THEN** its jump reveals the thread in Files with the needed folds opened
- **AND** navigator filter settings remain unchanged

#### Scenario: Outdated or unlisted location
- **WHEN** the selected thread has an outdated line or an unlisted path
- **THEN** navigation reveals its preamble or unlisted-thread presentation rather than a guessed line

#### Scenario: Minimized content in the index
- **WHEN** a thread's initial comment is minimized by the provider
- **THEN** its index entry shows the minimized reason with the body collapsed behind it, as Files does
- **AND** the thread's other comments show in full

#### Scenario: Jump to a ranged thread
- **WHEN** the selected thread is current and spans new lines 10–12
- **THEN** its jump reveals the thread at new line 12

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

### Requirement: Single-File Review Presentation

PR Files SHALL show one selected file at a time in both presentations and hosts. Tree activation SHALL select any file, including viewed or skipped files. Existing loads, folds and editors SHALL survive selection changes. Reopening SHALL restore the saved file, a skipped one included. With no saved file, or one no longer listed, the view SHALL open on the first file that is not skipped, in the order the navigator lists files with no query (see *File Tree Sections*), or on the first file when every file is skipped or review progress is unknown; until the reader selects a file, that opening file SHALL follow review progress as it becomes known and SHALL NOT change with the search text or the filter. Explicit discussion and draft jumps SHALL select and reveal their target without changing filters.

**Marking advances.** When the reader marks the selected file viewed in this view, through its Viewed control, its review-state icon in the tree or the shortcut of *Single-Key Review*, the view SHALL at once select the next unreviewed file, the one the toolbar's Next would select (see *Bidirectional Unreviewed File Controls*). With no such file the selection SHALL stay. A hunk's mark that completes the selected file (see *Completing a file* in the `pull-request-viewer` capability) SHALL move on the same way once the progress read that follows shows the file viewed, provided the file is still the selected one. Unmarking a file, marking a file other than the selected one, a mark arriving from another window or tab, an inclusion or exclusion, and filtering SHALL NOT change selection. Moving on SHALL add no read and no write beyond the mark.

**Focus follows the selection.** When the selection changes while keyboard focus is inside the section being hidden, or on no element, focus SHALL move to the newly selected file's heading, named by its path, without scrolling the view further than the selection does. Focus elsewhere (in the tree, the toolbar or a dialog) SHALL stay where it is.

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

#### Scenario: Ticking Viewed keeps the keyboard in place
- **WHEN** a keyboard reviewer checks the selected file's Viewed box and the next unreviewed file is selected
- **THEN** focus moves to the new file's heading
- **AND** the next Tab reaches the new file's first control rather than the top of the window

#### Scenario: Walking the tree keeps focus in the tree
- **WHEN** the reviewer activates file rows in the tree with the keyboard
- **THEN** the selection changes and focus stays on the tree's row

### Requirement: Bidirectional Unreviewed File Controls

Files SHALL offer visible Previous and Next controls, outside the narrow navigator disclosure, plus the number of files left to view: "4 left", or "All viewed" when none is, named "4 files left to view" for assistive technology and shown only while review progress is known. Both directions SHALL traverse matching unreviewed included files in the order the navigator lists them: model order, with the files of each review file group after the ungrouped files, in the groups' order, whenever the navigator shows sections (see *File Tree Sections*). Traversal SHALL wrap once and exclude the current file, viewed files and skipped files. Unknown progress or no other eligible target SHALL disable the controls with an accessible explanation. Selection SHALL add no provider read or review write.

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
- **THEN** Previous, Next and the number of files left to view remain visible without opening that disclosure
- **AND** the controls retain programmatic names, keyboard focus treatment and coarse-pointer targets

#### Scenario: Grouped files are stepped to last
- **WHEN** unviewed files in model order are A, T in the group "Tests", and B, with sections shown
- **THEN** Next from A selects B, Next from B selects T, and Next from T wraps to A

### Requirement: Pinned Tab Bar

Scrolling a pull request SHALL keep only the tab bar pinned at the top of the pane: the title row, the description row and the status strip SHALL scroll away with the page and return when it is scrolled back to its top. The header's height SHALL NOT change as it pins, so pinning SHALL never move the content being read. The bar SHALL end with the Finish review control wherever the review is offered (see *Persistent Finish-Review Sheet*). While pinned, the bar SHALL show the pull request's number and title between the tabs and that control, truncated to one line and hidden from assistive technology, which already has the heading; the title SHALL give way first when the bar is narrow, and neither the tabs nor the control SHALL move when it appears. Sticky file headings, the pinned navigator, section jumps and resumption SHALL measure from the pinned bar, and on macOS the bar SHALL keep the titlebar clearance with nothing showing through above it.

#### Scenario: Reading a long diff
- **WHEN** the reviewer scrolls down in Files
- **THEN** the title, description and status rows scroll away and the tab bar stays at the top with the number and title before Finish review
- **AND** the file heading pins directly below the bar, and no content jumps as the bar pins

#### Scenario: Returning to the top
- **WHEN** the reviewer scrolls back to the top of the page
- **THEN** the full header is shown again and the bar's title is hidden

### Requirement: Single-Key Review

While Files is shown, `j` and `k` SHALL step to the next and previous unreviewed file exactly as the toolbar's Next and Previous do; `v` SHALL mark the selected file viewed and then select the next unreviewed file when there is one, or unmark a viewed file and stay; `n` SHALL go to the next unresolved thread and `p` to the previous one, wrapping once in the order *Discussion Index and Contextual Jumps* gives; and `?` SHALL open a dialog listing every key of the view, the diff's line keys included (see the *Line Actions Are One Tab Stop per File* requirement in the `diff-view` capability), which Escape closes, returning focus to where it was. The shortcuts SHALL apply only without modifier keys, except the Shift that types `?`, never while the reader types in a field or a dialog is open, and only for a key pressed within the pull-request view or with nothing focused. With review progress unknown, `v` SHALL do nothing. The toolbar controls and the Viewed control SHALL name their keys in their tooltips. The shortcuts SHALL add no provider read and no write beyond the mark `v` makes.

#### Scenario: Marking and moving on
- **WHEN** the reviewer presses `v` on an unreviewed file while another unreviewed file remains
- **THEN** the file is marked viewed and the next unreviewed file is selected
- **AND** pressing `v` on a viewed file unmarks it and leaves it selected

#### Scenario: Typing is never a shortcut
- **WHEN** the reviewer types `j` in the file search or a comment editor, or holds a modifier
- **THEN** the selection does not change and no file is marked

#### Scenario: Going back a thread
- **WHEN** the reviewer presses `p` while two unresolved threads exist and the second was last reached
- **THEN** the view goes to the first
- **AND** pressing `p` again wraps to the second

#### Scenario: The key sheet
- **WHEN** the reviewer presses `?` in Files
- **THEN** a dialog lists `j`, `k`, `v`, `n`, `p`, `?` and the diff's line keys with what each does
- **AND** Escape closes it and focus returns to where it was

### Requirement: Resizable File Navigator

Where the navigator sits beside the diff, a handle between them SHALL resize it by dragging, by the arrow keys, Home and End while focused, and SHALL return it to its initial width on a double click. The width SHALL stay within fixed bounds, SHALL be remembered per surface as view state and never as a setting, and SHALL feed the same measurement that decides whether side by side has room. The handle SHALL be a focusable separator with an accessible name and value, and SHALL be absent where the navigator is a disclosure above the diff.

#### Scenario: Widening the tree
- **WHEN** the reviewer drags the handle to the right
- **THEN** the navigator widens up to its bound, filenames show more of themselves and the diff takes the remaining width
- **AND** the next diff this surface opens uses the same width

### Requirement: Compact Header Controls

Refresh and the provider's page SHALL be icon controls that keep their accessible names and tooltips, "Refresh" (or "Refreshing…" while a read is in flight) and "Open on GitHub" or "Open on BitBucket", and stay visible at rest. The provider's page control SHALL show that provider's mark, drawn in the control's text colour, so it is never mistaken for the pop-out control beside it. The head and base branches SHALL be one chip reading head, then base; activating it by pointer or keyboard SHALL copy the head branch's name and confirm the copy visibly and to assistive technology. The linked change or worktree SHALL be a chip of the same shape. Branch names SHALL keep their hidden-character escapes.

#### Scenario: Copying the branch to check out
- **WHEN** the reviewer activates the branch chip
- **THEN** the head branch's name is on the clipboard and the chip confirms the copy

#### Scenario: The provider control shows its mark
- **WHEN** a GitHub pull request's header shows its provider control beside the pop-out control
- **THEN** the provider control shows the GitHub mark, and its accessible name is "Open on GitHub"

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

### Requirement: The Thread Index Shows Whole Conversations

Each thread index entry SHALL show every comment the thread holds, in order, each with its author, time and body rendered as untrusted pull-request content, as a thread renders in Files. A minimized comment SHALL stay collapsed behind its reason, and a deleted comment SHALL be named as deleted without its body.

#### Scenario: A whole conversation in the index
- **WHEN** a thread holds a comment and two replies
- **THEN** its index entry shows all three comments in order, with their authors
- **AND** it names two replies and offers Jump to thread

### Requirement: Resolved Threads Start Collapsed

A resolved review thread SHALL render collapsed to its heading in Files and in the thread index, as GitHub and BitBucket show one, with Show conversation to reveal its comments and controls and Hide conversation to collapse it again. A resolved thread holding the reader's draft replies SHALL start shown, and a jump to one SHALL show it. An unresolved thread SHALL always show its conversation. A read that changes a thread's resolution SHALL give it its new resolution's starting state.

#### Scenario: Resolving collapses the thread
- **WHEN** the reader activates Resolve conversation on a thread and the view reads the pull request again
- **THEN** the thread shows its heading (its location, resolved state and how many comments it holds, and its path where *A Thread in Its File Names No Path* does not apply) with Show conversation, and none of its comments

#### Scenario: A draft reply keeps its thread shown
- **WHEN** a resolved thread holds one of the reader's draft replies
- **THEN** it starts shown, with the reply and Hide conversation

#### Scenario: Showing a resolved conversation
- **WHEN** the reader activates Show conversation on a resolved thread
- **THEN** every comment shows, followed by Unresolve conversation
- **AND** Hide conversation collapses the thread again

#### Scenario: Unresolving shows the thread
- **WHEN** a read answers that a collapsed thread is unresolved
- **THEN** the thread shows its whole conversation, with no control that hides it

#### Scenario: A jump shows a resolved thread
- **WHEN** the reader jumps from the thread index to a resolved thread
- **THEN** Files shows that thread's conversation

### Requirement: Thread Controls Follow the Conversation

In Files and in the thread index, a thread's Reply and Resolve or Unresolve conversation controls SHALL follow its last comment, never sit in its heading. The thread index SHALL separate one entry from the next, and SHALL draw no separator between the comments of one thread or inside a comment's body.

#### Scenario: Resolve follows the conversation
- **WHEN** the thread index shows an unresolved thread
- **THEN** Resolve conversation follows the thread's last comment, after its heading's Jump to thread

### Requirement: A Submitted Review Closes Its Sheet

When a submission started from the Finish review sheet ends with the review submitted, the sheet SHALL close, saving nothing further, and focus SHALL return to the Finish review control, which SHALL announce the submitted review to assistive technology. A submission that stops paused, is refused or cancelled, or whose result cannot be read SHALL leave the sheet open with its status.

#### Scenario: Submitting closes the sheet
- **WHEN** a native reviewer submits from the sheet and the provider confirms the review
- **THEN** the sheet closes and focus returns to Finish review
- **AND** the submitted review and its decision are announced, and Overview reads the pull request again

#### Scenario: Confirming in the browser closes the sheet
- **WHEN** a reviewer in the browser skin answers Submit review in the sheet's confirmation and the review is submitted
- **THEN** the sheet closes and focus returns to Finish review

#### Scenario: A paused submission keeps the sheet open
- **WHEN** a submission stops paused before the provider confirmed every write
- **THEN** the sheet stays open, showing the partial result with Resume and Abandon

#### Scenario: Cancelling keeps the sheet open
- **WHEN** a reviewer in the browser skin answers Cancel in the sheet's confirmation
- **THEN** the sheet stays open with Submit, and nothing is posted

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

### Requirement: A Thread in Its File Names No Path

In Files, a thread placed in its own file's section, beside its line or in the file's preamble, SHALL NOT repeat the file's path in its visible heading, which the file's header already names; its accessible name SHALL still name the path. A thread rendered after the files, on a file the detail does not list, and every entry of the thread index SHALL show its path.

#### Scenario: A thread in its file's diff does not repeat the path

- **WHEN** a resolved thread on new line 1 of `packages/entities/util/fieldChanges.ts` renders beneath that line in Files
- **THEN** its heading reads its location, its resolved state, its comment count and Show conversation, without the path
- **AND** its accessible name still names `packages/entities/util/fieldChanges.ts`
- **AND** the same thread's entry in the thread index shows the path

### Requirement: Nothing Shows Beneath the Pinned Bar

Nothing of the scrolling content SHALL show between the pinned tab bar and a file heading or the navigator below it, including when a short file leaves the page too short for them to reach their pinned place. What covers it SHALL be the pane's own ground, SHALL take no space at rest and SHALL never cover a pinned heading or the pinned navigator.

#### Scenario: Reading a short file
- **WHEN** the reviewer scrolls Files to its end on a file too short for its heading to pin
- **THEN** none of the toolbar shows between the tab bar and the file heading or the navigator

### Requirement: Start Over Is Offered When It Changes Something

The review status SHALL offer Start over only when the draft holds something (at least one item, a summary that is not blank, or a decision other than Comment) or when the action state blocks the draft, where Start over is the way out of a fenced draft. The existing conditions under which Start over is unavailable SHALL still apply.

#### Scenario: An empty draft offers no Start over
- **WHEN** the reviewer opens Finish review over a draft with no item, a blank summary and the Comment decision, and nothing blocks it
- **THEN** the sheet shows no Start over

#### Scenario: A fenced empty draft still starts over
- **WHEN** the credential changed since an empty draft was created, so the action state blocks it
- **THEN** Start over is offered and runs without asking

### Requirement: Start Over Asks Before Discarding

Over a draft that holds something, activating Start over SHALL ask in place before anything is discarded: a note that the draft's summary, decision and pending comments are deleted and nothing is sent to the provider, a Discard draft action and a Keep draft action, with focus on Keep draft. Keep draft SHALL leave the draft as it was and return focus to Start over. Discard draft SHALL run Start over as the `pull-request-actions` capability defines it.

#### Scenario: Start over asks first
- **WHEN** the reviewer activates Start over on a draft holding two pending comments
- **THEN** the draft is unchanged and the status asks whether to discard it, with focus on Keep draft
- **AND** Keep draft leaves the two comments in place and returns focus to Start over
- **AND** Discard draft replaces the draft with an empty Comment draft

### Requirement: Review Marks Take the Theme's Colours

A file's Viewed box and each hunk's Viewed box SHALL take the colour of the tree's viewed mark as their checked colour and SHALL follow the resolved scheme. Every review state the tree marks SHALL take a colour from the theme, partly viewed included, never an engine default. A file row not yet viewed SHALL name its file in the text's full ink, and a viewed or skipped file's name SHALL recede below it.

#### Scenario: Marks in a dark theme
- **WHEN** a pull request with viewed, partly viewed and unviewed files is shown in a dark scheme
- **THEN** every tree mark is drawn in a theme colour and the partly-viewed mark is as legible as the viewed one
- **AND** a checked Viewed box is filled with the colour of the tree's viewed mark

#### Scenario: Unviewed files lead
- **WHEN** the tree lists an unviewed file above a viewed one
- **THEN** the unviewed file's name is drawn in the text's full ink and the viewed file's in a fainter one

### Requirement: The Thread Index Acts as Files Does

Every action Files offers on a review thread SHALL be offered on that thread in the thread index, from the same draft editor and under the same conditions: the reader's draft replies with Edit, Delete and Move, then Reply or Place reply here, then Resolve or Unresolve conversation, after its last comment. Draft replies without an available thread SHALL be listed after the index. No provider read SHALL be added.

#### Scenario: Replying from Discussion
- **WHEN** the reader activates Reply on an unresolved thread in the thread index, writes a body and activates Add reply
- **THEN** the reply joins the draft and shows under that thread's comments in the index, with Edit, Delete and Move
- **AND** the same draft reply shows under the thread in Files

#### Scenario: Placing a reply from Discussion
- **WHEN** a draft reply is being placed
- **THEN** each replyable thread in the index offers Place reply here in place of Reply
- **AND** activating it moves the reply onto that thread

#### Scenario: A blocked review offers no reply in Discussion
- **WHEN** the action state names a blocking reason
- **THEN** no thread in the index offers Reply, while Resolve and Unresolve conversation stay as the thread allows

#### Scenario: A thread-less draft reply in Discussion
- **WHEN** the draft holds a reply whose thread is gone or not in the displayed detail
- **THEN** it is listed after the thread index with Choose a replyable thread

### Requirement: The Conversation Takes Comments

While the immediate actions are available, Discussion's conversation SHALL end with a comment box that posts a new conversation comment, and each comment SHALL offer Reply, and Edit and Delete where it allows them. Reply SHALL open a box under the comment on BitBucket, and on GitHub fill the comment box with the comment quoted. Delete SHALL ask in place first. A refusal SHALL show beside its control.

#### Scenario: Commenting from Discussion
- **WHEN** the reader writes in the conversation's comment box and activates Comment
- **THEN** the comment is posted, the box empties, and the conversation shows it once the pull request is read again
- **AND** a post that fails keeps the box's text and shows the refusal beside it

#### Scenario: Quoting a reply on GitHub
- **WHEN** the reader activates Reply on a GitHub conversation comment by ada
- **THEN** the comment box holds that comment's body as a Markdown quote attributed to ada, and focus moves to it

#### Scenario: Editing in place
- **WHEN** the reader activates Edit on their own comment
- **THEN** its body is replaced by an editor holding it, with Save and Cancel, and the byte count shows from 90% of the limit

#### Scenario: Deleting asks first
- **WHEN** the reader activates Delete on their own comment
- **THEN** the comment asks Delete this comment? with Delete and Cancel, focus on Cancel, and nothing is sent until Delete

#### Scenario: Unavailable actions offer nothing
- **WHEN** the review gate refuses, or the provider is disabled
- **THEN** the conversation shows no comment box, Reply, Edit or Delete

### Requirement: The Conversation Resolves General Comments

While the immediate actions are available, a conversation comment that carries a resolution SHALL offer Resolve while unresolved and Unresolve while resolved, beside Reply. A resolved comment SHALL start folded to its heading, which says Resolved and offers Show comment; a read that changes its resolution SHALL start the fold over, so resolving folds it and unresolving opens it.

#### Scenario: Resolving from Discussion
- **WHEN** the reader activates Resolve on an unresolved top-level BitBucket comment
- **THEN** the comment is resolved and, once the pull request is read again, shows folded with Resolved and Show comment

#### Scenario: Showing a resolved comment
- **WHEN** the reader activates Show comment on a resolved comment
- **THEN** its body and Unresolve are shown

#### Scenario: Comments that cannot be resolved offer nothing
- **WHEN** a conversation comment carries no resolution, as a reply or any GitHub comment does
- **THEN** it offers no Resolve or Unresolve

### Requirement: A Folded Comment Keeps Its First Line

A conversation comment folded to its heading SHALL show, in that heading, the first line of prose of its body as plain text: Markdown's marks removed, a link or image read as its text, cut at a word when long, and rendered as untrusted text, never as markup. A deleted or minimized comment SHALL show no such line, and a shown comment SHALL NOT repeat it.

#### Scenario: A resolved comment says how it begins
- **WHEN** a resolved comment whose body starts "**Settled** in `4b357ef`." is folded
- **THEN** its heading reads the author, Resolved, "Settled in 4b357ef.", its time and Show comment
- **AND** nothing else of its body is on the page

#### Scenario: Showing the comment drops the line
- **WHEN** the reader activates Show comment on it
- **THEN** its body shows and its heading no longer carries the first line

### Requirement: Discussion Offers a Way to Its Threads

While the pull request has at least one review thread, Discussion SHALL open, before the conversation, with one control that scrolls to the thread index and moves focus there. It SHALL name the number of unresolved threads while any is unresolved, and otherwise the number of threads. With no review thread it SHALL be absent. Activating it SHALL change no filter and no tab.

#### Scenario: Unresolved threads below a long conversation
- **WHEN** Discussion shows thirty conversation entries and three threads, one unresolved
- **THEN** a control before the conversation reads "1 unresolved review thread"
- **AND** activating it brings the thread index into view with focus on it

#### Scenario: Every thread resolved
- **WHEN** both of a pull request's threads are resolved
- **THEN** the control reads "Review threads (2)"

#### Scenario: No threads
- **WHEN** the pull request has no review thread
- **THEN** Discussion shows no such control

### Requirement: Narrow Panes Keep the Diff in View

Below a pane width of 640 pixels, in both presentations and both hosts:

- the header's meta line and status strip SHALL render as one line that scrolls sideways within itself, never wrapping, keeping every item, its name and its control;
- in Files, Previous, the count of files left, Next and the selected file's Viewed control (see *Bidirectional Unreviewed File Controls*) SHALL sit in a bar pinned to the bottom of the pane, above the device's safe-area inset, with the coarse-pointer target sizes they already have, and SHALL NOT also show at the top of Files;
- the bar SHALL not cover the diff's last line: Files SHALL end with room for it.

The width SHALL be the pane's, never the window's. At 640 pixels and wider the layout SHALL be unchanged. The controls SHALL keep their names, tooltips, keys and focus order (the bar after the diff in reading order).

#### Scenario: Reading a diff on a phone
- **WHEN** a reviewer opens Files on a 390 × 844 phone
- **THEN** the header's meta and status take one line, and Previous, Next and Viewed sit in a bar at the bottom
- **AND** the first diff line starts in the upper half of the screen

#### Scenario: A wide pane is unchanged
- **WHEN** the pane is 1024 pixels wide
- **THEN** the meta and status rows and the Files toolbar show as before, with no bottom bar

### Requirement: Files Offers What Changed Since Viewed

When the displayed review progress, for the displayed commits, counts files changed since they were viewed, Files SHALL show a notice above the diff naming how many ("3 files changed since you viewed them") with a Show them control. Show them SHALL apply the Changed since review filter and select the first such file in the navigator's order. The notice SHALL be dismissible for the displayed commits and SHALL not return for them in that view. Opening the pull request SHALL NOT itself change the tab, the filter or the selection (see *PR Working Views and Resumption* and *A Default File Filter*). The notice SHALL add no request.

#### Scenario: Returning after a push
- **WHEN** the reviewer opens Files on a PR where three viewed files changed in a push
- **THEN** a notice says 3 files changed since you viewed them
- **AND** Show them filters to those files and selects the first

#### Scenario: Opening moves nothing
- **WHEN** a PR with changed-since-viewed files opens at its saved Overview tab
- **THEN** it opens at Overview with its saved filter and file

### Requirement: The Change Tab

A pull request **touches** an OpenSpec change when one of its listed files has a path under `openspec/changes/<id>/` with `<id>` not `archive`, or under `openspec/changes/archive/<date>-<id>/`; the change is named `<id>`. When it touches one or more, the Change tab SHALL show one at a time, chosen by a selector when there are several, ordered by name.

For the shown change, the tab SHALL list the change's artifacts the pull request adds or modifies (`proposal.md`, `design.md`, `tasks.md` and each `specs/<capability>/spec.md`, in that order) and render each as of the head commit:

- through the pull-request Markdown mode, under every rule of the *Pull-Request Content Is Untrusted* requirement in the `pull-request-viewer` capability;
- `tasks.md` with its checkboxes read-only and its completion count ("12 of 20 tasks done");
- each with a Diff control that selects that file in Files.

An added artifact whose every line arrived in the diff SHALL be rendered from those lines, sending nothing. Any other SHALL be read through the file text read (see the *Pull-Request File Text Reads* requirement in the `pull-request-viewer` capability) when the tab first shows it, once per commits, and a failed read SHALL say why beside a link to the file's diff. An added artifact arrived whole only when every hunk adds lines alone and carries as many lines as its header counts; an empty or binary-reported one is read. A failed read that may pass (no answer, a deferral, a transport failure) SHALL offer Try again, which the reader alone starts. A deleted artifact SHALL be listed as deleted, unrendered; an artifact renamed within its change lists its old path as deleted, and one renamed without a changed line is listed as moved. A saved Change choice SHALL fall back to Overview once a detail without the tab lands, so a later push never switches tabs by itself. Nothing in the tab SHALL write, and no artifact outside the pull request's listed files SHALL be read.

#### Scenario: A pull request that adds a change
- **WHEN** a pull request adds `openspec/changes/add-rate-limits/proposal.md`, `tasks.md` and `specs/api/spec.md`
- **THEN** a Change tab sits between Overview and Discussion and renders the three artifacts from the diff, sending nothing
- **AND** tasks.md shows its completion count

#### Scenario: A modified artifact is read once
- **WHEN** a pull request modifies `openspec/changes/add-rate-limits/tasks.md` and the reviewer opens the Change tab twice
- **THEN** one file text read is sent for it

#### Scenario: A failed read is retried only on request
- **WHEN** the file text read for a modified artifact fails because the provider did not answer
- **THEN** the artifact says why beside a link to its diff and offers Try again
- **AND** nothing is sent again until the reader activates it

#### Scenario: No change, no tab
- **WHEN** a pull request touches no path under `openspec/changes/`
- **THEN** the workspace shows Overview, Discussion and Files only

#### Scenario: Untrusted content stays inert
- **WHEN** an artifact in the Change tab holds raw HTML and a `mermaid` fence
- **THEN** the HTML stays unrendered and the fence shows its source

### Requirement: Aligned Pull Request Overview

The title, metadata, status, tab strip and Overview SHALL share a horizontal frame that follows the reading width and includes the side column when present. The header SHALL omit zero review categories, distinguish no decisions from unknown status and link to the full counts. Overview SHALL visually separate Reviews, Checks and Merge and group the merge method with Merge apart from Close or Decline.

#### Scenario: A wide review
- **WHEN** a pull request opens in a pane wide enough for the side column
- **THEN** the description starts under the title and tabs, and the side column ends in line with the header controls and Finish review
- **AND** switching tabs keeps the header controls in place

#### Scenario: No review decisions
- **WHEN** approvals, change requests and pending reviews are all zero
- **THEN** the header indicates no decisions and Reviews shows all three counts
- **AND** a missing summary instead reports unknown status

#### Scenario: A narrow review
- **WHEN** the pane narrows to a single column
- **THEN** the sections follow the description, with counts and actions readable without scrolling the page sideways
- **AND** the folded header line and tabs can still scroll independently
