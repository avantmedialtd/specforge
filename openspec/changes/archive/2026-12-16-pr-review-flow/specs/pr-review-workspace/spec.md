## MODIFIED Requirements

### Requirement: PR Working Views and Resumption

The PR workspace SHALL provide exactly three tabs in order: Overview, Discussion and Files, in both main and detached presentations. Overview SHALL contain the description, reviews and checks, with no discussion link or count in its panel. Discussion SHALL contain general conversation followed by the review thread index. Files SHALL retain the shared diff with inline review threads. The Discussion tab SHALL show the number of unresolved review threads, counting each thread once regardless of replies or active filters. General comments and resolved threads SHALL contribute nothing. Its accessible name SHALL identify a positive count as unresolved threads; at zero the tab SHALL read only “Discussion”. While it shows no progress figures, Files SHALL show the total changed-file count including explicitly unlisted files. The Overview tab SHALL carry no count. Within Discussion, the conversation heading SHALL show the number of general conversation entries and the thread-index heading SHALL show the number of thread roots, not replies, with the unresolved count labelled separately; a zero count SHALL be omitted rather than shown.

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
