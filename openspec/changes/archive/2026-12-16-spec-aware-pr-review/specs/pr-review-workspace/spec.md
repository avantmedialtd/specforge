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
- **THEN** the Files tab shows "1/5", the header "1 of 5 files viewed · 2 skipped", the toolbar "4 left" and the Finish review sheet "1 of 5 files viewed · 4 left · 2 skipped"
- **AND** the tab's accessible name and tooltip still give the total of 44 changed files and the 37 not listed

#### Scenario: Unknown progress shows the total
- **WHEN** review progress is unavailable for a PR with 44 changed files
- **THEN** the Files tab shows 44 and no figures, and the toolbar shows no count of files left

## ADDED Requirements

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
