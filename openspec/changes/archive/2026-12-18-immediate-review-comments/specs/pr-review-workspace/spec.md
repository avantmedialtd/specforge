## ADDED Requirements

### Requirement: Review Outcome Control

PR presentations, native and in the browser skin, SHALL expose a Review control while reading any working view, once the review-action state is read and while it reports no blocking reason. It SHALL sit at the trailing edge of the tab bar, which pins (see *Pinned Tab Bar*), so it stays in reach at any scroll depth, and nowhere else in the header. It SHALL open a sheet holding the two outcomes, Approve and Request changes, each with the reason it is unavailable when it is, a note where the provider takes one, and one control named after the chosen outcome that sends it (see the *The Review Decision Is Its Own Action* requirement in the `pull-request-actions` capability).

The sheet SHALL hold no comment, reply or progress: comments are posted where they are written. Opening or closing it SHALL send nothing. A sent outcome SHALL close the sheet and return focus to the Review control, which SHALL announce the outcome to assistive technology. A refusal SHALL keep the sheet open with the note as written and the refusal's words. While another action of the pull request is in flight the sheet SHALL send nothing. With neither outcome available the sheet SHALL offer no sending control. The note's byte limit SHALL be enforced, with its indicator shown from 90% of the limit.

#### Scenario: Deciding from a deep diff
- **WHEN** the reviewer has scrolled a long diff until only the tab bar is pinned
- **THEN** Review is visible at the bar's trailing edge
- **AND** opening it and sending Approve needs no scroll to Overview

#### Scenario: A sent outcome closes the sheet
- **WHEN** the reviewer sends an outcome and the provider accepts it
- **THEN** the sheet closes and focus returns to Review
- **AND** the control announces the outcome

#### Scenario: A refused outcome keeps the sheet open
- **WHEN** the provider refuses the outcome
- **THEN** the sheet stays open with the note and shows the refusal

#### Scenario: A blocked review shows no control
- **WHEN** the action state reports a blocking reason, or has not been read, or the server refuses review actions
- **THEN** the tab bar shows no Review control
- **AND** the working views remain readable

### Requirement: Resolved Threads Collapse to Their Heading

A resolved review thread SHALL render collapsed to its heading in Files and in the thread index, as GitHub and BitBucket show one, with Show conversation to reveal its comments and controls and Hide conversation to collapse it again. A jump to a resolved thread SHALL show it. An unresolved thread SHALL always show its conversation. A read that changes a thread's resolution SHALL give it its new resolution's starting state.

#### Scenario: Resolving collapses the thread
- **WHEN** the reader activates Resolve conversation on a thread and the view reads the pull request again
- **THEN** the thread shows its heading (its location, resolved state and how many comments it holds, and its path where *A Thread in Its File Names No Path* does not apply) with Show conversation, and none of its comments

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

### Requirement: The Thread Index Offers What Files Offers

Every action Files offers on a review thread SHALL be offered on that thread in the thread index, from the same comment controls and under the same conditions: Reply, then Resolve or Unresolve conversation, after its last comment. A reply sent from the index SHALL be posted at once, as one sent from Files is (see the *Review Comments Post at Once* requirement in the `pull-request-actions` capability). No provider read SHALL be added beyond the read that follows an action.

#### Scenario: Replying from Discussion
- **WHEN** the reader activates Reply on an unresolved thread in the thread index, writes a body and sends it
- **THEN** the reply is posted to that thread at once
- **AND** after the view reads the pull request again it shows under that thread's comments in the index and in Files

#### Scenario: A blocked review offers no reply in Discussion
- **WHEN** the action state names a blocking reason
- **THEN** no thread in the index offers Reply

## MODIFIED Requirements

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
- **THEN** the Files tab shows "1/5", the header "1 of 5 files viewed · 2 skipped", and the toolbar "4 left"
- **AND** the tab's accessible name and tooltip still give the total of 44 changed files and the 37 not listed

#### Scenario: Unknown progress shows the total
- **WHEN** review progress is unavailable for a PR with 44 changed files
- **THEN** the Files tab shows 44 and no figures, and the toolbar shows no count of files left

### Requirement: Accessible and Responsive Review Workspace

Tabs SHALL expose selected state, associated panels and conventional keyboard navigation. Hidden panels SHALL be excluded from keyboard and assistive-technology navigation. The review outcome sheet SHALL have an accessible name, contain focus while open, support Escape dismissal and restore focus to its invoking control.

At narrow widths the navigator SHALL remain reachable through a disclosure containing search, filters and jump controls. All essential controls SHALL be reachable without hover, preserve existing coarse-pointer targets and macOS titlebar clearance, and keep sticky file headings below the pinned part of the workspace header (see *Pinned Tab Bar*). Non-PR diff hosts SHALL retain their existing behavior when optional PR navigation metadata is absent.

#### Scenario: Keyboard-only review
- **WHEN** a reviewer changes tabs and opens then dismisses the review outcome sheet using the keyboard
- **THEN** selection and focus are announced correctly, hidden panels are skipped, and dismissal restores focus

#### Scenario: Narrow detached view
- **WHEN** a detached PR window is too narrow for the file navigator beside the diff
- **THEN** file search, filters and navigation remain available through the disclosure
- **AND** the diff retains its existing responsive layout fallback

### Requirement: Single-File Review Presentation

PR Files SHALL show one selected file at a time in both presentations and hosts. Tree activation SHALL select any file, including viewed or skipped files. Existing loads, folds and editors SHALL survive selection changes. Reopening SHALL restore the saved file, a skipped one included. With no saved file, or one no longer listed, the view SHALL open on the first file that is not skipped, in the order the navigator lists files with no query (see *File Tree Sections*), or on the first file when every file is skipped or review progress is unknown; until the reader selects a file, that opening file SHALL follow review progress as it becomes known and SHALL NOT change with the search text or the filter. Explicit discussion jumps SHALL select and reveal their target without changing filters.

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

### Requirement: Pinned Tab Bar

Scrolling a pull request SHALL keep only the tab bar pinned at the top of the pane: the title row, the description row and the status strip SHALL scroll away with the page and return when it is scrolled back to its top. The header's height SHALL NOT change as it pins, so pinning SHALL never move the content being read. The bar SHALL end with the Review control wherever a review outcome is offered (see *Review Outcome Control*). While pinned, the bar SHALL show the pull request's number and title between the tabs and that control, truncated to one line and hidden from assistive technology, which already has the heading; the title SHALL give way first when the bar is narrow, and neither the tabs nor the control SHALL move when it appears. Sticky file headings, the pinned navigator, section jumps and resumption SHALL measure from the pinned bar, and on macOS the bar SHALL keep the titlebar clearance with nothing showing through above it.

#### Scenario: Reading a long diff
- **WHEN** the reviewer scrolls down in Files
- **THEN** the title, description and status rows scroll away and the tab bar stays at the top with the number and title before Review
- **AND** the file heading pins directly below the bar, and no content jumps as the bar pins

#### Scenario: Returning to the top
- **WHEN** the reviewer scrolls back to the top of the page
- **THEN** the full header is shown again and the bar's title is hidden

### Requirement: Aligned Pull Request Overview

The title, metadata, status, tab strip and Overview SHALL share a horizontal frame that follows the reading width and includes the side column when present. The header SHALL omit zero review categories, distinguish no decisions from unknown status and link to the full counts. Overview SHALL visually separate Reviews, Checks and Merge and group the merge method with Merge apart from Close or Decline.

#### Scenario: A wide review
- **WHEN** a pull request opens in a pane wide enough for the side column
- **THEN** the description starts under the title and tabs, and the side column ends in line with the header controls and Review
- **AND** switching tabs keeps the header controls in place

#### Scenario: No review decisions
- **WHEN** approvals, change requests and pending reviews are all zero
- **THEN** the header indicates no decisions and Reviews shows all three counts
- **AND** a missing summary instead reports unknown status

#### Scenario: A narrow review
- **WHEN** the pane narrows to a single column
- **THEN** the sections follow the description, with counts and actions readable without scrolling the page sideways
- **AND** the folded header line and tabs can still scroll independently

## REMOVED Requirements

### Requirement: Persistent Finish-Review Sheet

**Reason**: There is no draft to finish: comments post at once and the outcome has its own control.

**Migration**: See *Review Outcome Control*.

### Requirement: A Submitted Review Closes Its Sheet

**Reason**: No review is submitted from a sheet.

**Migration**: A sent outcome closes the outcome sheet (see *Review Outcome Control*).

### Requirement: Start Over Is Offered When It Changes Something

**Reason**: No draft exists to start over.

**Migration**: None.

### Requirement: Start Over Asks Before Discarding

**Reason**: No draft exists to discard.

**Migration**: None.

### Requirement: Resolved Threads Start Collapsed

**Reason**: Restated without the draft workflow, under a new name because its scenarios about drafts are dropped.

**Migration**: See *Resolved Threads Collapse to Their Heading*.

### Requirement: The Thread Index Acts as Files Does

**Reason**: Restated without the draft workflow, under a new name because its scenarios about drafts are dropped.

**Migration**: See *The Thread Index Offers What Files Offers*.
