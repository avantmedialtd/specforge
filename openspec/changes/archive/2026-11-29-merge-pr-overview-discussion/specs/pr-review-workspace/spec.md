## MODIFIED Requirements

### Requirement: PR Working Views and Resumption

The PR workspace SHALL provide exactly two tabs, Overview and Files, in both main and detached presentations; there SHALL be no separate Discussion tab. Overview SHALL contain, in this order, description, review-count summary, checks, general conversation and the thread index; Files SHALL contain the shared diff. Files SHALL show the total changed-file count including explicitly unlisted files. The Overview tab SHALL carry no count. Within Overview, the conversation heading SHALL show the number of general conversation entries and the thread-index heading SHALL show the number of thread roots, not replies, with the unresolved count labelled separately; a zero count SHALL be omitted rather than shown.

Beside its total count, the Files tab SHALL show local viewed-file progress using the same themed meter and completion mark as the Tasks tab. Its denominator SHALL exclude skipped files. The accessible tab name and tooltip SHALL give exact viewed/eligible counts, skipped and changed-since-viewed counts when present, and explicitly unlisted files. Unavailable progress, progress for different commits or a different listed-file count, an empty review and an all-skipped review SHALL NOT show a progress meter or completion mark. A completion mark SHALL require at least one eligible file, every eligible file viewed and no explicitly unlisted files. This presentation SHALL consume the existing progress read and add no requests.

First visit SHALL open Overview. Tab choice SHALL persist per canonical PR identity and viewer surface in a bounded record of 50 recent PRs, with memory fallback if storage is unavailable. A record saved while Discussion was a tab of its own SHALL reopen at Overview and SHALL keep its saved file location. Switching tabs SHALL preserve mounted diff loading, folding, editor and per-tab reading state. Reopening SHALL restore the selected tab and file location when available, falling back to the file header or Files start when the saved anchor cannot be used. Changed head/base commits SHALL invalidate saved line-level positions. Tabs SHALL NOT create application history entries or additional provider reads. Explicit jumps SHALL override tab resumption. Window-local tab/filter/scroll changes SHALL NOT move another window.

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
- **THEN** Files retains its total count of ten and shows a four-of-seven progress meter
- **AND** the tab's accessible name and tooltip state the exact counts, without counting skipped files as viewed

#### Scenario: Files tab completion stays honest
- **WHEN** every eligible file is viewed and no file is explicitly unlisted
- **THEN** the Files tab replaces its progress meter with the existing completion mark
- **AND** unavailable or stale progress, no eligible files, or explicitly unlisted files never produce that completion mark

#### Scenario: Conversation and threads are read in Overview
- **WHEN** a PR with a description, two general comments and three review threads, one unresolved, opens for the first time
- **THEN** the tab strip offers only Overview and Files
- **AND** Overview shows the description, reviews and checks followed by a conversation headed with the count two and a thread index headed with the count three and "1 unresolved"

#### Scenario: A remembered Discussion tab
- **WHEN** a PR whose saved tab choice is the former Discussion tab is reopened
- **THEN** it opens at Overview
- **AND** its saved file location is still restored when Files is next shown

### Requirement: Discussion Index and Contextual Jumps

Overview SHALL preserve general conversation submission order and provide, below the conversation, a separate thread index filtered by All, Unresolved or Outdated. Each entry SHALL identify path, available location, author, excerpt, reply count and resolved/outdated state. Minimized and deleted comment content SHALL retain existing hiding/deletion behavior in excerpts. Thread filtering SHALL NOT filter general conversation.

Thread jumps SHALL switch to Files and reveal the existing side-qualified anchor, expanding the necessary file/hunk. Outdated, ranged or unavailable line locations SHALL use the existing file preamble; unlisted paths SHALL use the unlisted-thread section. Jumps SHALL reveal out-of-filter targets without changing filter settings. If a refresh removes the target, the UI SHALL explain its absence and reveal the thread index in Overview. Next unresolved SHALL follow file order then unlisted-thread order, wrap once, and disable when none exist.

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

### Requirement: Actionable PR Status

The detail header SHALL show readable review, check and unresolved-discussion summaries with explicit unknown states and no inferred merge-readiness claim. Loaded check counts SHALL derive from the displayed detail and identify their last-read nature; before detail loads, row signals SHALL remain the fallback. Clicking checks SHALL reveal Overview checks; clicking reviews SHALL reveal the Overview review-count summary; clicking unresolved discussions SHALL reveal the thread index in Overview, filtered to Unresolved.

Checks SHALL retain all states and safe provider links, order failure and pending groups before other non-passing states and passing checks, preserve original order within groups, and collapse the passing group by default. Existing stale/deferred notices SHALL remain visible independently of the selected tab.

#### Scenario: Inspecting a failed check
- **WHEN** the reviewer activates the failing-check summary from Files
- **THEN** Overview opens at checks with failed checks visible and passing checks collapsed
- **AND** each safe Details link retains the existing provider-link behavior

#### Scenario: Unknown review counts
- **WHEN** the provider row has no review summary
- **THEN** the header and Overview state that review status is unknown rather than showing zero approvals
