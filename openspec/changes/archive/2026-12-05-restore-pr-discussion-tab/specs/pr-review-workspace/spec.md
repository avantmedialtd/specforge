## MODIFIED Requirements

### Requirement: PR Working Views and Resumption

The PR workspace SHALL provide exactly three tabs in order: Overview, Discussion and Files, in both main and detached presentations. Overview SHALL contain the description, reviews and checks, with no discussion link or count in its panel. Discussion SHALL contain general conversation followed by the review thread index. Files SHALL retain the shared diff with inline review threads. The Discussion tab SHALL show the number of unresolved review threads, counting each thread once regardless of replies or active filters. General comments and resolved threads SHALL contribute nothing. Its accessible name SHALL identify a positive count as unresolved threads; at zero the tab SHALL read only “Discussion”. Files SHALL show the total changed-file count including explicitly unlisted files. The Overview tab SHALL carry no count. Within Discussion, the conversation heading SHALL show the number of general conversation entries and the thread-index heading SHALL show the number of thread roots, not replies, with the unresolved count labelled separately; a zero count SHALL be omitted rather than shown.

Beside its total count, the Files tab SHALL show local viewed-file progress as the viewed and eligible counts in figures, as in "4/7", replaced by the Tasks tab's completion mark once the review is complete. Its denominator SHALL exclude skipped files. The accessible tab name and tooltip SHALL give exact viewed/eligible counts, skipped and changed-since-viewed counts when present, and explicitly unlisted files. Unavailable progress, progress for different commits or a different listed-file count, an empty review and an all-skipped review SHALL NOT show the figures or a completion mark. A completion mark SHALL require at least one eligible file, every eligible file viewed and no explicitly unlisted files. This presentation SHALL consume the existing progress read and add no requests.

First visit SHALL open Overview. Tab choice SHALL persist per canonical PR identity and viewer surface in a bounded record of 50 recent PRs, with memory fallback if storage is unavailable. A record saved while Discussion was a tab of its own SHALL reopen at Discussion and SHALL keep its saved file location. Switching tabs SHALL preserve mounted diff loading, folding, editor and per-tab reading state. Reopening SHALL restore the selected tab and file location when available, falling back to the file header or Files start when the saved anchor cannot be used. Changed head/base commits SHALL invalidate saved line-level positions. Tabs SHALL NOT create application history entries or additional provider reads. Explicit jumps SHALL override tab resumption. Window-local tab/filter/scroll changes SHALL NOT move another window.

Reviews SHALL show the review-count summary and, beneath it, each person who submitted a review with where they stand: their latest approval, request for changes or dismissal, else that they commented. The pull request's author and deleted accounts SHALL name no reviewer, and reviewers who have submitted nothing SHALL appear in the summary's pending count alone. The list SHALL derive from the displayed detail's conversation and add no provider read.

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
- **THEN** Files retains its total count of ten and shows "4/7"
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

### Requirement: Actionable PR Status

The detail header SHALL show readable review and check summaries with explicit unknown states and no inferred merge-readiness claim. Loaded check counts SHALL derive from the displayed detail and identify their last-read nature; before detail loads, row signals SHALL remain the fallback. Clicking checks SHALL reveal Overview checks; clicking reviews SHALL reveal the Overview review-count summary. The Discussion tab SHALL carry the unresolved count instead of a duplicate header link.

Checks SHALL retain all states and safe provider links, order failure and pending groups before other non-passing states and passing checks, preserve original order within groups, and collapse the passing group by default. Existing stale/deferred notices SHALL remain visible independently of the selected tab.

#### Scenario: Inspecting a failed check
- **WHEN** the reviewer activates the failing-check summary from Files
- **THEN** Overview opens at checks with failed checks visible and passing checks collapsed
- **AND** each safe Details link retains the existing provider-link behavior

#### Scenario: Unknown review counts
- **WHEN** the provider row has no review summary
- **THEN** the header and Overview state that review status is unknown rather than showing zero approvals

### Requirement: Discussion Index and Contextual Jumps

Discussion SHALL preserve general conversation submission order and provide, below the conversation, a separate thread index filtered by All, Unresolved or Outdated. Each entry SHALL identify path, available location, reply count and resolved/outdated state, and SHALL show the thread's whole conversation (see *The Thread Index Shows Whole Conversations*). Thread filtering SHALL NOT filter general conversation.

Thread jumps SHALL switch to Files and reveal the existing side-qualified anchor, expanding the necessary file/hunk. Outdated, ranged or unavailable line locations SHALL use the existing file preamble; unlisted paths SHALL use the unlisted-thread section. Jumps SHALL reveal out-of-filter targets without changing filter settings. If a refresh removes the target, the UI SHALL explain its absence and reveal the thread index in Discussion. Next unresolved SHALL follow file order then unlisted-thread order and wrap once. Its control SHALL sit at the trailing edge of the Files toolbar and SHALL be offered only while at least one thread is unresolved.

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
